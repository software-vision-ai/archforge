use egui_kittest::Harness;

use crate::testing::{a_while_later, click, ids};
use crate::theme::ThemeKind;
use crate::{Picked, Services, Shell, UiState};
pub(crate) static SCREENS: archforge_shell_api::screens::ScreensRegistry =
    archforge_shell_api::screens::ScreensRegistry::new(&[archforge_shell_api::screens::ScreensPart {
        ui: &SketchUi("sketch"),
        kinds: &[&SketchKind(SKETCH)],
    }]);

pub(crate) static NOTATIONS: &archforge_notations::Notations = &archforge_notations::fake::NOTATIONS;

mod branches;
mod card_title;
mod default_delete_focus;
mod default_delete_keys;
mod default_delete_stale;
mod diagram_types;
mod edit_menu;
mod effective_flow;
mod effective_guard;
mod effective_open;
mod effective_reads;
mod effective_release;
mod field_keys;
mod kept_grid;
mod kept_problems;
mod model_menu;
mod names_in_place;
mod new_diagram;
mod outside;
mod read_only;
mod skill_chords;
mod spoken;
mod switch_ask;
mod tab_recency;
mod tool_keys;
mod version_chip;
mod version_details;
mod versions_keys;
mod versions_menu;
mod view_menu;
mod whole_words;

fn harness(theme: ThemeKind) -> Harness<'static, Shell> {
    crate::testing::harness(NOTATIONS, &SCREENS, theme)
}

#[test]
fn home_draws_in_both_appearances_with_every_control_registered() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let h = harness(theme);
        let ids = ids(&h);
        for id in ["strip.home", "strip.theme", "home.header.search", "home.start.open-project", "home.pin-folder", "home.banner.close"] {
            assert!(ids.iter().any(|i| i == id), "{theme:?}: {id} in {ids:?}");
        }
        assert_eq!(ids.iter().filter(|i| i.starts_with("home.start.")).count(), 2, "the two start cards that lead somewhere");
        assert!(!ids.iter().any(|i| i == "home.start.import"), "{theme:?}: Import a model is hidden until importing exists");
        assert!(!ids.iter().any(|i| i == "home.start.example"), "{theme:?}: Explore an example is hidden until there is one");
        assert!(!ids.iter().any(|i| i == "home.open-project"), "{theme:?}: no Open project button in the welcome");
        assert_eq!(h.ctx.theme(), if theme.is_dark() { egui::Theme::Dark } else { egui::Theme::Light });
    }
}

#[test]
fn home_lists_its_pinned_folders_and_recent_projects_in_both_appearances() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        crate::i18n::set_language("en");
        let mut shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
        shell.state.theme = theme;
        shell.state.pin(std::path::Path::new("/Users/robin/Documents/Models"));
        shell.state.remember("Library system", std::path::Path::new("/Users/robin/Documents/Archforge/Library system.archforge"), 1_761_670_800);
        let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1400.0)).build_ui_state(
            |ui, shell: &mut Shell| {
                shell.logic(ui.ctx());
                shell.ui(ui);
            },
            shell,
        );
        h.run();
        let ids = ids(&h);
        for id in ["home.pinned.0", "home.recent.0", "home.pin-folder"] {
            assert!(ids.iter().any(|i| i == id), "{theme:?}: {id} in {ids:?}");
        }
        assert!(!ids.iter().any(|i| i == "home.pinned.1" || i == "home.recent.1"), "{theme:?}: one of each in {ids:?}");
    }
}

#[test]
fn the_theme_switch_flips_the_appearance_and_the_banner_stays_closed() {
    let mut h = harness(ThemeKind::Light);
    let centre = |h: &Harness<'static, Shell>, id: &str| {
        h.state().widgets().iter().find(|w| w.id == id).map(|w| egui::pos2((w.rect[0] + w.rect[2]) / 2.0, (w.rect[1] + w.rect[3]) / 2.0)).unwrap()
    };
    let at = centre(&h, "strip.theme");
    click(&mut h, at);
    assert_eq!(h.state().state.theme, ThemeKind::Dark);
    let at = centre(&h, "home.banner.close");
    click(&mut h, at);
    assert!(h.state().state.home_banner_closed);
    assert!(!ids(&h).iter().any(|i| i == "home.banner.close"), "a closed banner is not drawn");
}

fn centre_of(h: &Harness<'static, Shell>, id: &str) -> egui::Pos2 {
    let w = h.state().widgets().iter().find(|w| w.id == id).unwrap_or_else(|| panic!("{id} is not drawn"));
    egui::pos2((w.rect[0] + w.rect[2]) / 2.0, (w.rect[1] + w.rect[3]) / 2.0)
}

fn open_new_project(h: &mut Harness<'static, Shell>) {
    let at = centre_of(h, "home.start.new-project");
    click(h, at);
    h.run();
    assert!(h.state().new_project.is_some(), "the New project card opens the dialog");
}

#[test]
fn the_new_project_dialog_opens_from_home_in_both_appearances_with_its_controls() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = harness(theme);
        open_new_project(&mut h);
        let ids = ids(&h);
        for id in ["new-project.name", "new-project.location.change", "new-project.close", "new-project.cancel", "new-project.create"] {
            assert!(ids.iter().any(|i| i == id), "{theme:?}: {id} in {ids:?}");
        }
    }
}

static SKETCH_ALONE: &[&dyn crate::kinds::DiagramKind] = &[&SketchKind(SKETCH)];
static SKETCH_PAIR: &[&dyn crate::kinds::DiagramKind] = &[&SketchKind(SKETCH), &SketchKind("test.second")];
static SKETCH_BETWEEN: &[&dyn crate::kinds::DiagramKind] = &[&SketchKind("test.second"), &SketchKind(SKETCH), &SketchKind("test.third")];

#[test]
fn the_new_project_line_lists_the_kinds_the_shell_was_given() {
    let line = |kinds: &'static [&'static dyn crate::kinds::DiagramKind], theme| {
        let mut h = harness(theme);
        h.state_mut().kinds = kinds;
        open_new_project(&mut h);
        painted(&h).into_iter().filter(|t| t.ends_with("Every diagram shows the same model.")).collect::<Vec<_>>()
    };
    in_both_appearances(|theme| {
        let alone = line(SKETCH_ALONE, theme);
        assert_eq!(line(SCREENS.kinds(), theme), alone, "{theme:?}");
        assert_eq!(alone, ["Add Sketches as you go. Every diagram shows the same model."], "{theme:?}");
        assert!(!alone.iter().any(|t| t.contains("Second sketches") || t.contains("Third sketches")), "{theme:?}: {alone:?}");
        let two = "Add Sketches and Second sketches as you go. Every diagram shows the same model.";
        assert_eq!(line(SKETCH_PAIR, theme), [two], "{theme:?}");
        let three = "Add Second sketches, Sketches and Third sketches as you go. Every diagram shows the same model.";
        assert_eq!(line(SKETCH_BETWEEN, theme), [three], "{theme:?}");
    });
}

static SKETCH_DOZEN: [&dyn crate::kinds::DiagramKind; 12] = [&SketchKind(SKETCH); 12];

#[test]
fn a_long_new_project_line_is_drawn_whole_and_moves_the_strip_below_it() {
    in_both_appearances(|theme| {
        crate::i18n::set_language("en");
        let mut shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
        shell.state.theme = theme;
        shell.kinds = &SKETCH_DOZEN;
        let mut h = Harness::builder().with_size(egui::vec2(640.0, 1100.0)).build_ui_state(
            |ui, shell: &mut Shell| {
                shell.logic(ui.ctx());
                shell.ui(ui);
            },
            shell,
        );
        h.run();
        crate::new_project::open(h.state_mut());
        h.run();
        h.run();
        fn walk(s: &egui::Shape, out: &mut Vec<(String, egui::Rect, usize, bool)>) {
            match s {
                egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.visual_bounding_rect(), t.galley.rows.len(), t.galley.elided)),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut texts = Vec::new();
        h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        let line = texts.iter().find(|(t, ..)| t.ends_with("Every diagram shows the same model.")).expect("the line");
        assert!(line.0.starts_with("Add Sketches, Sketches,"), "{theme:?}: {}", line.0);
        assert!(line.2 > 2 && !line.3, "{theme:?}: whole, in {} rows, cut: {}", line.2, line.3);
        let strip = texts.iter().find(|(t, ..)| t == "In every project").expect("the strip's heading");
        assert!(strip.1.top() >= line.1.bottom() + 8.0, "{theme:?}: the strip at {:?} starts below the line at {:?}", strip.1, line.1);
    });
}

#[test]
fn the_name_field_has_the_keyboard_and_takes_a_name() {
    let mut h = harness(ThemeKind::Light);
    open_new_project(&mut h);
    h.event(egui::Event::Text("Commerce platform".into()));
    h.run();
    assert_eq!(h.state().new_project.as_ref().map(|d| d.name.as_str()), Some("Commerce platform"));
}

#[test]
fn cancel_the_close_button_and_escape_close_the_dialog() {
    let mut h = harness(ThemeKind::Light);
    for way in ["new-project.cancel", "new-project.close", "escape"] {
        open_new_project(&mut h);
        if way == "escape" {
            for more in NOT_ALONE {
                key(&mut h, egui::Key::Escape, more);
                assert!(h.state().new_project.is_some(), "Escape with {more:?} closes nothing");
            }
            h.key_press(egui::Key::Escape);
        } else {
            let at = centre_of(&h, way);
            click(&mut h, at);
        }
        h.run();
        assert!(h.state().new_project.is_none(), "{way} closes the dialog");
    }
}

#[test]
fn create_project_waits_for_creating_projects_and_home_takes_no_click_behind_the_dialog() {
    let mut h = harness(ThemeKind::Light);
    open_new_project(&mut h);
    h.event(egui::Event::Text("Commerce platform".into()));
    h.run();
    let at = centre_of(&h, "new-project.create");
    click(&mut h, at);
    assert!(h.state().new_project.is_some(), "Create project is not available yet and leaves the dialog open");
    let at = centre_of(&h, "strip.theme");
    click(&mut h, at);
    assert_eq!(h.state().state.theme, ThemeKind::Light, "the theme switch behind the veil took the click");
}

#[test]
fn in_the_smallest_window_the_dialog_keeps_its_buttons_and_field_inside_it() {
    crate::i18n::set_language("en");
    let shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
    let mut h = Harness::builder().with_size(egui::vec2(640.0, 400.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        shell,
    );
    h.run();
    crate::new_project::open(h.state_mut());
    h.run();
    h.run();
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 400.0));
    for id in ["new-project.name", "new-project.cancel", "new-project.create", "new-project.close"] {
        let w = h.state().widgets().iter().find(|w| w.id == id).unwrap_or_else(|| panic!("{id} is not drawn"));
        let r = egui::Rect::from_min_max(egui::pos2(w.rect[0], w.rect[1]), egui::pos2(w.rect[2], w.rect[3]));
        assert!(window.contains_rect(r), "{id} at {r:?} leaves the window");
    }
}

#[derive(Default)]
struct FakeHost {
    pending: std::sync::Mutex<Vec<std::sync::mpsc::Sender<Result<crate::Opened, crate::CreateError>>>>,
    asked: std::sync::Mutex<Vec<(std::path::PathBuf, String)>>,
}

impl crate::ProjectHost for FakeHost {
    fn create(&self, folder: &std::path::Path, name: &str) -> std::sync::mpsc::Receiver<Result<crate::Opened, crate::CreateError>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.pending.lock().unwrap().push(tx);
        self.asked.lock().unwrap().push((folder.to_path_buf(), name.to_string()));
        rx
    }
}

#[test]
fn a_host_without_branches_refuses_a_branch_version_by_its_reason() {
    let read = crate::ProjectHost::read_branch_version(&FakeHost::default(), std::path::Path::new("/p"), "side", "c1".into());
    assert!(matches!(read.recv(), Ok(Err(crate::VersionReadError::Unavailable))));
}

fn creating_harness() -> (Harness<'static, Shell>, std::sync::Arc<FakeHost>) {
    crate::i18n::set_language("en");
    let host = std::sync::Arc::new(FakeHost::default());
    let folder = crate::Folder { path: "/Users/robin/Documents/Archforge".into(), names: ["Documents", "Archforge"].map(String::from).into() };
    let services = Services { projects: Some(host.clone()), projects_folder: Some(folder), ..Services::default() };
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1000.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        Shell::new(services, NOTATIONS, &SCREENS),
    );
    h.run();
    open_new_project(&mut h);
    h.event(egui::Event::Text("Commerce platform".into()));
    h.run();
    (h, host)
}

fn press(h: &mut Harness<'static, Shell>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.run_steps(4);
}

fn answer(h: &mut Harness<'static, Shell>, host: &FakeHost, result: Result<crate::Opened, crate::CreateError>) {
    let tx = host.pending.lock().unwrap().pop().expect("a creation was asked for");
    tx.send(result).unwrap();
    h.run_steps(4);
}

#[test]
fn change_picks_the_folder_the_project_is_made_in_and_a_cancel_keeps_the_last_one() {
    let (mut h, host) = creating_harness();
    let answers = std::sync::Arc::new(std::sync::Mutex::new(vec![None, Some(std::path::PathBuf::from("/Volumes/Work/Clients/Acme"))]));
    let unavailable = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let titles = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let (next, probe, asked) = (answers.clone(), unavailable.clone(), titles.clone());
    h.state_mut().services.pick_folder = Some(std::sync::Arc::new(move |title: &str| {
        asked.lock().unwrap().push(title.to_string());
        Picked::at_once(next.lock().unwrap().pop().flatten())
    }));
    h.state_mut().services.picker_unavailable =
        Some(std::sync::Arc::new(move || probe.load(std::sync::atomic::Ordering::SeqCst).then(|| "this system has no desktop portal".to_string())));
    h.run();
    assert!(painted(&h).iter().any(|t| t == "Documents / Archforge"), "{:?}", painted(&h));
    let change = centre_of(&h, "new-project.location.change");
    press(&mut h, change);
    assert!(painted(&h).iter().any(|t| t == "Clients / Acme"), "{:?}", painted(&h));
    assert_eq!(titles.lock().unwrap().as_slice(), ["Choose project location"]);
    press(&mut h, change);
    assert!(painted(&h).iter().any(|t| t == "Clients / Acme"), "{:?}", painted(&h));
    assert!(!painted(&h).iter().any(|t| t == "The folder picker could not open."));
    unavailable.store(true, std::sync::atomic::Ordering::SeqCst);
    press(&mut h, change);
    assert!(painted(&h).iter().any(|t| t == "The folder picker could not open."), "{:?}", painted(&h));
    assert!(painted(&h).iter().any(|t| t == "this system has no desktop portal"), "{:?}", painted(&h));
    let at = centre_of(&h, "new-project.create");
    press(&mut h, at);
    assert_eq!(host.asked.lock().unwrap().as_slice(), [("/Volumes/Work/Clients/Acme".into(), "Commerce platform".to_string())]);
    answer(&mut h, &host, Err(crate::CreateError::FolderUnusable { detail: "read-only volume".into() }));
    assert!(painted(&h).iter().any(|t| t == "The folder cannot hold projects."), "{:?}", painted(&h));
    assert!(!painted(&h).iter().any(|t| t == "The folder picker could not open."), "{:?}", painted(&h));
}

#[test]
fn a_change_pick_belongs_to_its_dialog_and_holds_create_until_it_is_answered() {
    let acme = || std::path::PathBuf::from("/Volumes/Work/Clients/Acme");
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host) = creating_harness();
        h.state_mut().state.theme = theme;
        let waiting = std::sync::Arc::new(std::sync::Mutex::new(Vec::<std::sync::mpsc::Sender<Picked>>::new()));
        let asked = waiting.clone();
        h.state_mut().services.pick_folder = Some(std::sync::Arc::new(move |_: &str| {
            let (tx, rx) = std::sync::mpsc::channel();
            asked.lock().unwrap().push(tx);
            rx
        }));
        let withdrawn = count_withdrawals(&mut h);
        h.run();
        let (change, create) = (centre_of(&h, "new-project.location.change"), centre_of(&h, "new-project.create"));
        press(&mut h, change);
        assert!(crate::new_project::can_change(h.state(), false), "{theme:?}: Change… stays on while its pick waits (AR-760)");
        press(&mut h, create);
        assert!(host.asked.lock().unwrap().is_empty(), "{theme:?}: Create project waits for the pick");
        waiting.lock().unwrap().pop().expect("a pick was asked for").send(Picked::Folder(acme())).unwrap();
        h.run_steps(4);
        press(&mut h, create);
        assert_eq!(host.asked.lock().unwrap().as_slice(), [(acme(), "Commerce platform".to_string())], "{theme:?}");
        let (late, rx) = std::sync::mpsc::channel();
        h.state_mut().ask_pick(crate::Pick::Location, || rx);
        late.send(Picked::Folder("/Users/robin/Elsewhere".into())).unwrap();
        h.run_steps(4);
        assert_eq!(h.state().new_project.as_ref().and_then(|d| d.folder.clone()), Some(acme()), "{theme:?}: the creation keeps its folder");
        answer(&mut h, &host, Err(crate::CreateError::FolderUnusable { detail: "read-only volume".into() }));
        assert_eq!(withdrawn.load(std::sync::atomic::Ordering::SeqCst), 0, "{theme:?}: picks answered are not withdrawn");
        press(&mut h, change);
        let cancel = centre_of(&h, "new-project.cancel");
        press(&mut h, cancel);
        assert!(crate::actions::available(h.state(), "file.new"), "{theme:?}: New project is back at once");
        assert_eq!(withdrawn.load(std::sync::atomic::Ordering::SeqCst), 1, "{theme:?}: the pick is withdrawn from the host");
        open_new_project(&mut h);
        let _ = waiting.lock().unwrap().pop().expect("a pick was asked for").send(Picked::Folder("/Users/robin/Old".into()));
        h.run_steps(4);
        assert_eq!(h.state().new_project.as_ref().map(|d| d.folder.clone()), Some(None), "{theme:?}: the old answer is not taken");
        assert!(painted(&h).iter().any(|t| t == "Documents / Archforge"), "{theme:?}: {:?}", painted(&h));
    }
}

#[test]
fn create_project_asks_the_host_and_opens_the_project_it_made() {
    let (mut h, host) = creating_harness();
    let at = centre_of(&h, "new-project.create");
    press(&mut h, at);
    assert_eq!(host.asked.lock().unwrap().as_slice(), [("/Users/robin/Documents/Archforge".into(), "Commerce platform".to_string())]);
    assert!(h.state().new_project.as_ref().is_some_and(|d| d.creating()), "the dialog waits");
    for way in ["new-project.cancel", "new-project.close", "new-project.create"] {
        let at = centre_of(&h, way);
        press(&mut h, at);
    }
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    assert!(h.state().new_project.is_some());
    assert_eq!(host.asked.lock().unwrap().len(), 1);
    let path = std::path::PathBuf::from("/Users/robin/Documents/Archforge/Commerce platform.archforge");
    answer(&mut h, &host, Ok(crate::Opened { name: "Commerce platform".into(), path: path.clone(), ..Default::default() }));
    assert!(h.state().new_project.is_none(), "success closes the dialog");
    assert_eq!(h.state().project.as_ref().map(|p| p.path.clone()), Some(path));
    assert_eq!(h.state().title(), "Commerce platform — Archforge");
    assert_eq!(h.state().state.recent.first().map(|r| r.name.as_str()), Some("Commerce platform"));
}

#[test]
fn enter_in_the_name_field_creates_too() {
    let (mut h, host) = creating_harness();
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(host.asked.lock().unwrap().len(), 1);
}

#[test]
fn a_failed_creation_keeps_the_dialog_and_the_name_and_says_why() {
    let (mut h, host) = creating_harness();
    for failure in [
        crate::CreateError::NameTaken,
        crate::CreateError::Unfinished,
        crate::CreateError::DoltMissing { detail: "no dolt on the PATH".into() },
        crate::CreateError::Failed { detail: "the server did not start".into() },
    ] {
        let at = centre_of(&h, "new-project.create");
        press(&mut h, at);
        answer(&mut h, &host, Err(failure.clone()));
        let dialog = h.state().new_project.as_ref().expect("the dialog stays");
        assert!(!dialog.creating(), "{failure:?}: it no longer waits");
        assert_eq!(dialog.name, "Commerce platform");
        assert!(h.state().project.is_none());
    }
    let at = centre_of(&h, "new-project.create");
    press(&mut h, at);
    host.pending.lock().unwrap().clear();
    h.run_steps(4);
    assert!(h.state().new_project.as_ref().is_some_and(|d| !d.creating()));
}

struct SaveAnswer(std::sync::mpsc::Sender<Result<crate::Saved, crate::SaveError>>);

impl SaveAnswer {
    fn send(&self, answer: Result<bool, crate::SaveError>) -> Result<(), std::sync::mpsc::SendError<Result<crate::Saved, crate::SaveError>>> {
        self.0.send(answer.map(|made| if made { crate::Saved::Version { hash: Some("abc".into()) } } else { crate::Saved::NothingNew }))
    }
}

#[derive(Default)]
struct SavingHost {
    version_limits: std::sync::Mutex<Vec<usize>>,
    written: std::sync::Mutex<Vec<(std::path::PathBuf, archforge_mof::rows::Rows)>>,
    saves: std::sync::Mutex<Vec<SaveAnswer>>,
    write_error: std::sync::Mutex<Option<String>>,
    outside: std::sync::atomic::AtomicBool,
    waits: std::sync::atomic::AtomicBool,
    descriptions: std::sync::Mutex<Vec<Option<String>>>,
    saved_by: std::sync::Mutex<Vec<crate::SavedBy>>,
    opens: std::sync::Mutex<Vec<(std::path::PathBuf, std::sync::mpsc::Sender<Result<crate::Opened, crate::CreateError>>)>>,
    opened_on: std::sync::Mutex<Vec<Option<String>>>,
    closed: std::sync::Mutex<Vec<std::path::PathBuf>>,
    closings: std::sync::Mutex<Vec<std::sync::mpsc::Sender<Result<(), String>>>>,
    discarded: std::sync::Mutex<Vec<std::path::PathBuf>>,
    unwritten: std::sync::Mutex<Vec<std::path::PathBuf>>,
    branch_deletes: std::sync::Mutex<Vec<std::sync::mpsc::Sender<Result<Vec<archforge_mof::Uuid>, crate::BranchNotDeleted>>>>,
    branch_makes: std::sync::Mutex<Vec<(String, std::sync::mpsc::Sender<Result<(), crate::BranchRefused>>)>>,
    branch_starts: std::sync::Mutex<Vec<Option<String>>>,
    branch_saved: std::sync::Mutex<Vec<archforge_mof::rows::Rows>>,
    branch_renames: std::sync::Mutex<Vec<(String, String, std::sync::mpsc::Sender<Result<(), crate::BranchRefused>>)>>,
    branch_counts: std::sync::Mutex<Vec<(String, std::sync::mpsc::Sender<Result<crate::BranchCounts, String>>)>>,
    reads: std::sync::Mutex<Vec<(String, ReadAnswer)>>,
    branch_version_reads: std::sync::Mutex<Vec<(String, String)>>,
    version_reads: std::sync::Mutex<Vec<std::sync::mpsc::Sender<Result<crate::VersionsPage, String>>>>,
    version_asks: std::sync::Mutex<Vec<Option<String>>>,
    branch_now: std::sync::Mutex<Option<String>>,
    branch_list: std::sync::Mutex<Option<Result<Vec<crate::BranchEntry>, String>>>,
    branch_cut: std::sync::Mutex<bool>,
    branch_held: std::sync::Mutex<Option<Vec<std::sync::mpsc::Sender<Result<(Vec<crate::BranchEntry>, bool), String>>>>>,
    branch_reads: std::sync::Mutex<usize>,
    restores: std::sync::Mutex<Vec<RestoreEnds>>,
    restore_dates: std::sync::Mutex<Vec<(String, String)>>,
    switches: std::sync::Mutex<Vec<SwitchEnds>>,
    switch_refused: std::sync::Mutex<Option<String>>,
}

struct SwitchEnds {
    branch: String,
    check: ReadAnswer,
    unsaved: std::sync::Arc<std::sync::atomic::AtomicBool>,
    moved: RestoreEnds,
}

type RestoreEnds = (std::sync::mpsc::Sender<Result<(), crate::replace::JobFailure>>, std::sync::mpsc::Sender<Result<bool, String>>);

type ReadAnswer = std::sync::mpsc::Sender<crate::VersionRead>;

impl crate::ProjectHost for SavingHost {
    fn restore_job(
        &self,
        _project: &std::path::Path,
        _commit: String,
        (saved_at, before_at): (String, String),
        _by: crate::SavedBy,
        _repair: crate::Repair,
    ) -> crate::replace::Job {
        let (answer, answers) = std::sync::mpsc::channel();
        let (reading, readings) = std::sync::mpsc::channel();
        self.restore_dates.lock().unwrap().push((saved_at, before_at));
        self.restores.lock().unwrap().push((answer, reading));
        crate::replace::Job { run: Box::new(move || answers), read_back: Box::new(move || readings) }
    }

    fn current_branch(&self, _project: &std::path::Path) -> Option<String> {
        self.branch_now.lock().unwrap().clone()
    }

    fn branches(&self, _project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(Vec<crate::BranchEntry>, bool), String>> {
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

    fn begin_branch_switch(&self, _project: &std::path::Path, branch: String) -> Result<crate::BranchSwitch, String> {
        if let Some(why) = self.switch_refused.lock().unwrap().take() {
            return Err(why);
        }
        let (check, read) = std::sync::mpsc::channel();
        let unsaved = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (answer, answers) = std::sync::mpsc::channel();
        let (reading, readings) = std::sync::mpsc::channel();
        self.switches.lock().unwrap().push(SwitchEnds { branch, check, unsaved: unsaved.clone(), moved: (answer, reading) });
        Ok(crate::BranchSwitch { read, unsaved, job: crate::replace::Job { run: Box::new(move || answers), read_back: Box::new(move || readings) } })
    }

    fn read_version(&self, _project: &std::path::Path, commit: String) -> std::sync::mpsc::Receiver<crate::VersionRead> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.reads.lock().unwrap().push((commit, tx));
        rx
    }

    fn read_branch_version(&self, project: &std::path::Path, branch: &str, commit: String) -> std::sync::mpsc::Receiver<crate::VersionRead> {
        self.branch_version_reads.lock().unwrap().push((branch.to_string(), commit.clone()));
        self.read_version(project, commit)
    }

    fn create(&self, _folder: &std::path::Path, _name: &str) -> std::sync::mpsc::Receiver<Result<crate::Opened, crate::CreateError>> {
        std::sync::mpsc::channel().1
    }

    fn versions(
        &self,
        _project: &std::path::Path,
        after: Option<String>,
        limit: usize,
    ) -> std::sync::mpsc::Receiver<Result<crate::VersionsPage, String>> {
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
    ) -> std::sync::mpsc::Receiver<Result<Vec<archforge_mof::Uuid>, crate::BranchNotDeleted>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.branch_deletes.lock().unwrap().push(tx);
        rx
    }

    fn branch_name(&self, typed: &str) -> Result<String, String> {
        Some(typed.trim().to_lowercase().replace(' ', "-")).filter(|s| !s.is_empty()).ok_or_else(|| crate::i18n::tr("Enter a name."))
    }

    fn create_branch(&self, _path: &std::path::Path, name: &str, start: Option<&str>) -> std::sync::mpsc::Receiver<Result<(), crate::BranchRefused>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.branch_starts.lock().unwrap().push(start.map(str::to_string));
        self.branch_makes.lock().unwrap().push((name.to_string(), tx));
        rx
    }

    fn create_branch_from_saved(
        &self,
        path: &std::path::Path,
        name: &str,
        model: archforge_mof::Frozen,
        notations: &'static archforge_notations::Notations,
    ) -> std::sync::mpsc::Receiver<Result<(), crate::BranchRefused>> {
        let (tables, junctions) = notations.storage();
        self.branch_saved.lock().unwrap().push(model.rows(&tables, &junctions).unwrap());
        self.create_branch(path, name, None)
    }

    fn branch_counts(&self, _path: &std::path::Path, branch: &str) -> std::sync::mpsc::Receiver<Result<crate::BranchCounts, String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.branch_counts.lock().unwrap().push((branch.to_string(), tx));
        rx
    }

    fn rename_branch(&self, _path: &std::path::Path, from: &str, to: &str) -> std::sync::mpsc::Receiver<Result<(), crate::BranchRefused>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.branch_renames.lock().unwrap().push((from.to_string(), to.to_string(), tx));
        rx
    }

    fn open(&self, path: &std::path::Path) -> std::sync::mpsc::Receiver<Result<crate::Opened, crate::CreateError>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.opens.lock().unwrap().push((path.to_path_buf(), tx));
        rx
    }

    fn open_on(&self, path: &std::path::Path, branch: Option<&str>) -> std::sync::mpsc::Receiver<Result<crate::Opened, crate::CreateError>> {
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

    fn writing(&self, _project: &std::path::Path) -> crate::Writing {
        let outside = self.outside.load(std::sync::atomic::Ordering::SeqCst).then_some(crate::WriteError::ChangedOutside);
        let pending = self.waits.load(std::sync::atomic::Ordering::SeqCst);
        crate::Writing { pending, error: outside.or_else(|| self.write_error.lock().unwrap().clone().map(crate::WriteError::Failed)) }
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
        by: crate::SavedBy,
    ) -> std::sync::mpsc::Receiver<Result<crate::Saved, crate::SaveError>> {
        assert_eq!(project, std::path::Path::new("/tmp/Commerce platform.archforge"), "the save names the open project");
        self.descriptions.lock().unwrap().push(description);
        self.saved_by.lock().unwrap().push(by);
        let (tx, rx) = std::sync::mpsc::channel();
        self.saves.lock().unwrap().push(SaveAnswer(tx));
        rx
    }
}

fn saving_harness(opened: Option<crate::Opened>, picked: Option<&str>) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>) {
    crate::i18n::set_language("en");
    let host = std::sync::Arc::new(SavingHost::default());
    let picked = picked.map(std::path::PathBuf::from);
    let services = Services {
        projects: Some(host.clone()),
        ids: Some(test_ids()),
        pick_project: Some(std::sync::Arc::new(move |_| Picked::at_once(picked.clone()))),
        ..Services::default()
    };
    let mut shell = Shell::new(services, NOTATIONS, &SCREENS);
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

fn commerce() -> crate::Opened {
    crate::Opened { name: "Commerce platform".into(), path: "/tmp/Commerce platform.archforge".into(), ..Default::default() }
}

fn add_schema(h: &mut Harness<'static, Shell>, name: &str) {
    h.state_mut().session.as_mut().unwrap().execute("sketch.package.add", &serde_json::json!({ "name": name })).unwrap();
    h.run_steps(2);
}

fn dirty(h: &Harness<'static, Shell>) -> bool {
    h.state().session.as_ref().unwrap().is_dirty()
}

#[test]
fn every_edit_is_handed_to_the_host_and_save_marks_only_what_it_wrote_saved() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    assert_eq!(host.written.lock().unwrap().len(), 1);
    assert_eq!(host.written.lock().unwrap()[0].0, std::path::PathBuf::from("/tmp/Commerce platform.archforge"), "rows name their project");
    add_schema(&mut h, "shop");
    assert_eq!(host.written.lock().unwrap().len(), 2);
    h.run_steps(4);
    assert_eq!(host.written.lock().unwrap().len(), 2, "an unchanged model is not handed over again");
    assert!(dirty(&h));
    h.event(egui::Event::Key { key: egui::Key::S, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.run_steps(2);
    assert!(h.state().is_saving());
    assert_eq!(host.saves.lock().unwrap().len(), 1);
    add_schema(&mut h, "crm");
    host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
    h.run_steps(2);
    assert!(!h.state().is_saving());
    assert!(dirty(&h), "the edit made during the save is not saved");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run_steps(2);
    assert!(!dirty(&h));
    h.state_mut().session.as_mut().unwrap().redo().unwrap();
    h.run_steps(2);
    h.state_mut().save();
    host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
    h.run_steps(2);
    assert!(!dirty(&h));
    add_schema(&mut h, "billing");
    h.state_mut().save();
    host.saves.lock().unwrap().pop().unwrap().send(Err(crate::SaveError::Failed("the disk is full".into()))).unwrap();
    h.run_steps(2);
    assert_eq!(h.state().save_error.as_deref(), Some("the disk is full"));
    assert!(dirty(&h));
}

fn described_project(theme: ThemeKind) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>, archforge_mof::Uuid, archforge_mof::Uuid) {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    h.state_mut().state.theme = theme;
    let (class, table) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
        let pkg = id(s.execute("sketch.package.add", &serde_json::json!({ "name": "sales" })).unwrap().value);
        let class = id(s.execute("sketch.class.add", &serde_json::json!({ "package": pkg.to_string(), "name": "Order" })).unwrap().value);
        let schema = id(s.execute("sketch.package.add", &serde_json::json!({ "name": "shop" })).unwrap().value);
        let table = id(s.execute("sketch.class.add", &serde_json::json!({ "package": schema.to_string(), "name": "customer" })).unwrap().value);
        (class, table)
    };
    h.run_steps(2);
    h.state_mut().save();
    host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
    h.run_steps(2);
    assert!(!dirty(&h), "saved before the description is typed");
    h.state_mut().state.show_panel(crate::state::Panel::Properties);
    (h, host, class, table)
}

fn description_on(h: &Harness<'static, Shell>, id: archforge_mof::Uuid) -> String {
    let s = h.state().session.as_ref().unwrap();
    let o = s.doc().by_uuid(id).unwrap();
    s.view().of_element(s.doc(), o).map(|n| n.description(s.doc(), o)).unwrap_or_default()
}

fn type_description(h: &mut Harness<'static, Shell>, id: archforge_mof::Uuid, text: &str) {
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id.to_string()] })).unwrap();
    h.run();
    let at = rect_of(h, "workspace.properties.description").center();
    click(h, at);
    h.event(egui::Event::Text(text.into()));
    h.run();
    assert!(h.state().panels.description.as_ref().is_some_and(|d| d.text.ends_with(text)), "typed, not yet written");
}

#[test]
fn an_element_that_takes_no_description_has_no_field_and_never_keeps_a_save_back() {
    const FIELD: &str = "workspace.properties.description";
    let (mut h, host, class, table) = described_project(ThemeKind::Light);
    let made = h.state_mut().session.as_mut().unwrap();
    let made = made.execute("sketch.association.add", &serde_json::json!({ "from": class.to_string(), "to": table.to_string() })).unwrap().value;
    let line = archforge_mof::Uuid::parse(made["id"].as_str().unwrap()).unwrap();
    for (id, takes) in [(class, true), (line, false), (table, true)] {
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id.to_string()] })).unwrap();
        h.run();
        assert_eq!(ids(&h).iter().any(|i| i == FIELD), takes, "{id}");
    }
    let refused =
        h.state_mut().session.as_mut().unwrap().execute("element.describe", &serde_json::json!({ "element": line.to_string(), "text": "x" }));
    assert!(refused.is_err(), "its notation takes none");
    for (refused, selected) in [(false, line), (true, line), (true, class)] {
        h.state_mut()
            .session
            .as_mut()
            .unwrap()
            .execute("sketch.package.add", &serde_json::json!({ "name": format!("p{refused}{selected}") }))
            .unwrap();
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [selected.to_string()] })).unwrap();
        h.state_mut().panels.description = Some(crate::panels::DescriptionDraft { target: line, text: "Never kept.".into(), refused });
        h.event(egui::Event::Key { key: egui::Key::S, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
        h.run_steps(2);
        assert!(h.state().panels.description.is_none() && h.state().is_saving(), "refused {refused}: the save started");
        host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
        h.run_steps(2);
        assert!(!dirty(&h), "refused {refused}: saved");
    }
}

#[test]
fn a_description_being_typed_is_saved_by_cmd_s() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host, class, table) = described_project(theme);
        let unsaved_shown = |h: &mut Harness<'static, Shell>| {
            let inspected = crate::control::answer(h.state_mut(), "document.inspect", &serde_json::json!({})).unwrap();
            painted(h).iter().any(|t| t.starts_with("Unsaved changes")) && !painted(h).iter().any(|t| t == "Saved") && inspected["unsaved"] == true
        };
        for (id, text) in [(class, "One purchase."), (table, "People who buy.")] {
            type_description(&mut h, id, text);
            assert!(!dirty(&h) && unsaved_shown(&mut h) && h.state().tab_unsaved(0), "a draft being typed is unsaved");
            h.event(egui::Event::Key { key: egui::Key::S, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
            h.run_steps(2);
            assert_eq!(description_on(&h, id), text, "written before the save");
            assert!(h.state().panels.description.is_none(), "the draft is spent");
            assert!(h.state().is_saving(), "the save started");
            host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
            h.run_steps(2);
            assert!(!dirty(&h), "the save took the description");
        }
        h.state_mut().session.as_mut().unwrap().execute("sketch.package.add", &serde_json::json!({ "name": "crm" })).unwrap();
        h.run_steps(2);
        h.state_mut().save();
        assert!(h.state().is_saving());
        type_description(&mut h, class, " Or two.");
        h.event(egui::Event::Key { key: egui::Key::S, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
        h.run_steps(2);
        assert_eq!(host.saves.lock().unwrap().len(), 1, "one save at a time");
        assert!(h.state().panels.description.is_some(), "the draft waits");
        let inspected = crate::control::answer(h.state_mut(), "document.inspect", &serde_json::json!({})).unwrap();
        assert_eq!(inspected["unsaved"], true, "the waiting draft is unsaved while the save runs");
        assert!(h.state().tab_unsaved(0) && painted(&h).iter().any(|t| t == "Saving…"));
        host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
        h.run_steps(2);
        assert!(!dirty(&h) && unsaved_shown(&mut h) && h.state().tab_unsaved(0), "and after it is done");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(description_on(&h, class), "One purchase. Or two.");
        h.state_mut().save();
        host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
        h.run_steps(2);
        assert!(!dirty(&h) && !unsaved_shown(&mut h), "saved, and Saved shows");
        h.state_mut().panels.description = Some(crate::panels::DescriptionDraft { target: table, text: "a\u{7}b".into(), refused: false });
        h.event(egui::Event::Key { key: egui::Key::S, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
        h.run_steps(2);
        assert!(!h.state().is_saving(), "the save did not start");
        assert!(host.saves.lock().unwrap().is_empty(), "the host was not asked");
        assert!(h.state().panels.notice.as_deref().is_some_and(|n| n.contains("control")), "{:?}", h.state().panels.notice);
        assert!(h.state().panels.description.as_ref().is_some_and(|d| d.refused && d.text == "a\u{7}b"), "the draft stays");
        assert!(painted(&h).iter().any(|t| t.starts_with("Unsaved changes")), "not Saved: {:?}", painted(&h));
        assert!(!painted(&h).iter().any(|t| t == "Saved"));
        let refused = crate::control::answer(h.state_mut(), "app.save", &serde_json::json!({})).unwrap_err();
        assert!(refused.contains("description") && refused.contains("control"), "{refused}");
        assert!(host.saves.lock().unwrap().is_empty());
        assert_eq!(crate::control::answer(h.state_mut(), "document.inspect", &serde_json::json!({})).unwrap()["unsaved"], true);
    }
}

#[test]
fn a_notice_in_properties_is_read_whole_and_covers_no_control() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _host, class, _table) = described_project(theme);
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [class.to_string()] })).unwrap();
        h.run_steps(2);
        let foot = |h: &Harness<'static, Shell>| h.state().panels.body.unwrap().bottom();
        let whole = foot(&h);
        let said = "This changed while you were choosing, so nothing was written. Choose again.";
        h.state_mut().panels.notice = Some(said.to_string());
        h.run_steps(2);
        let at = rect_of(&h, "workspace.properties.notice");
        assert!(at.height() > 24.0, "{theme:?}: more than one row, {at:?}");
        assert!(foot(&h) <= at.top() && at.bottom() <= whole, "{theme:?}: the body ends at {} above {at:?}", foot(&h));
        h.state_mut().panels.notice = None;
        h.run_steps(2);
        assert_eq!(foot(&h), whole, "{theme:?}");
    }
}

#[test]
fn a_long_notice_in_a_short_window_leaves_the_panel_its_controls() {
    let (mut h, _host, class, _table) = described_project(ThemeKind::Light);
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [class.to_string()] })).unwrap();
    h.set_size(egui::vec2(1280.0, 400.0));
    h.run_steps(3);
    let end = |h: &Harness<'static, Shell>| {
        let panels = &h.state().panels;
        (panels.content - panels.body.unwrap().height()).max(0.0)
    };
    h.state_mut().panels.scroll = f32::MAX;
    h.run_steps(2);
    let before = h.state().panels.scroll;
    assert!(before > 0.0 && before == end(&h), "the body overflows and is at its end: {before}");
    h.state_mut().panels.notice = Some("This is a long notice, said more than once. ".repeat(20));
    h.run_steps(3);
    let (body, at) = (h.state().panels.body.unwrap(), rect_of(&h, "workspace.properties.notice"));
    assert!(body.height() >= 47.0 && body.bottom() <= at.top(), "{body:?} over {at:?}");
    assert!(h.state().panels.scroll > before && h.state().panels.scroll == end(&h), "still at its end: {}", h.state().panels.scroll);
}

#[test]
fn closing_with_a_description_being_typed_keeps_it_or_asks() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host, class, table) = described_project(theme);
        type_description(&mut h, class, "One purchase.");
        h.state_mut().close_project();
        assert_eq!(description_on(&h, class), "One purchase.", "written before the close");
        assert!(matches!(h.state().ask, Some(crate::close_ask::Ask::Unsaved { .. })), "{:?}", h.state().ask);
        h.state_mut().ask = None;
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run_steps(2);
        assert!(!dirty(&h));
        h.state_mut().panels.description = Some(crate::panels::DescriptionDraft { target: table, text: "a\u{7}b".into(), refused: false });
        h.state_mut().close_project();
        assert!(h.state().panels.description.as_ref().is_some_and(|d| d.refused), "kept");
        assert!(h.state().panels.notice.as_deref().is_some_and(|n| n.contains("control")), "{:?}", h.state().panels.notice);
        assert!(matches!(h.state().ask, Some(crate::close_ask::Ask::Unsaved { .. })), "{:?}", h.state().ask);
        assert!(h.state().tab_unsaved(0));
        h.state_mut().ask = None;
        h.state_mut().save_and_close(0);
        h.run_steps(2);
        assert!(host.saves.lock().unwrap().is_empty(), "no save started");
        assert_eq!(h.state().tabs.len(), 1, "not closed away");
        assert!(h.state().tabs[0].closing.is_none());
        assert!(h.state().close_error().is_some_and(|e| e.words().contains("control")), "{:?}", h.state().tabs[0].close_error);
        assert!(h.state().panels.description.is_some(), "the draft is still there");
    }
}

fn name_on(h: &Harness<'static, Shell>, id: archforge_mof::Uuid) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_core::name_of(st, st.by_uuid(id).unwrap())
}

fn retype_on(h: &mut Harness<'static, Shell>, id: archforge_mof::Uuid, field: &str, text: &str) {
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id.to_string()] })).unwrap();
    h.run();
    retype(h, field, text);
}

#[test]
fn escape_gives_up_a_properties_edit_and_sends_nothing() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _host, class, _) = described_project(theme);
        let before = h.state().session.as_ref().unwrap().undo_label().map(str::to_string);
        retype_on(&mut h, class, "workspace.properties.name", "");
        assert!(h.state().panels.name.as_ref().is_some_and(|n| n.text.is_empty()), "{theme:?}: emptied, not yet written");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        retype_on(&mut h, class, "workspace.properties.description", "Draft.");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!(name_on(&h, class), "Order", "{theme:?}");
        assert_eq!(description_on(&h, class), "", "{theme:?}");
        assert!(h.state().panels.name.is_none() && h.state().panels.description.is_none(), "{theme:?}: the drafts are gone");
        assert_eq!(h.state().panels.notice, None, "{theme:?}: nothing was refused");
        assert_eq!(h.state().session.as_ref().unwrap().undo_label().map(str::to_string), before, "{theme:?}: no step");
    }
}

#[test]
fn an_empty_name_is_refused_in_plain_words_until_the_selection_moves_on() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _host, class, table) = described_project(theme);
        for empty in ["", "   "] {
            retype_on(&mut h, class, "workspace.properties.name", empty);
            h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
            key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
            h.state_mut().session.as_mut().unwrap().set_read_only(false).unwrap();
            assert_eq!(name_on(&h, class), "Order", "{theme:?}");
            assert_eq!(h.state().panels.notice.as_deref(), Some("A name can't be empty."), "{theme:?}");
            assert!(painted(&h).iter().any(|t| t == "A name can't be empty."), "{theme:?}: said at the panel's foot");
            let status = h.get_by_label("A name can't be empty.").accesskit_node();
            assert_eq!((status.role(), status.live()), (egui::accesskit::Role::Status, egui::accesskit::Live::Polite), "{theme:?}: read out");
            assert!(h.state().panels.name.is_none() && !dirty(&h), "{theme:?}: the old name stays, nothing sent");
        }
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [table.to_string()] })).unwrap();
        h.run();
        assert_eq!(h.state().panels.notice, None, "{theme:?}: gone with the selection");
        assert!(h.query_by_label("A name can't be empty.").is_none(), "{theme:?}: and no longer read out");
        let s = h.state_mut().session.as_mut().unwrap();
        let schema = s.doc().uuid(s.doc().container(s.doc().by_uuid(table).unwrap()).unwrap().unwrap().0).unwrap();
        s.execute("sketch.class.add", &serde_json::json!({ "package": schema.to_string(), "name": "order" })).unwrap();
        retype_on(&mut h, table, "workspace.properties.name", "order");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        let notice = h.state().panels.notice.clone().unwrap_or_default();
        assert!(notice.starts_with(char::is_uppercase) && notice.contains("order") && !notice.contains("rename"), "{theme:?}: {notice}");
    }
}

#[test]
fn enter_and_a_click_elsewhere_still_rename_in_properties() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _host, class, _) = described_project(theme);
        retype_on(&mut h, class, "workspace.properties.name", "Purchase");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(name_on(&h, class), "Purchase", "{theme:?}");
        retype_on(&mut h, class, "workspace.properties.name", "Sale");
        let at = rect_of(&h, "workspace.properties.description").center();
        click(&mut h, at);
        assert_eq!(name_on(&h, class), "Sale", "{theme:?}: written when left");
    }
}

#[test]
fn an_agents_save_is_followed_by_its_ticket_whichever_tab_is_shown() {
    use crate::control::answer;
    let none = serde_json::json!({});
    let (mut h, host) = saving_harness(Some(commerce()), None);
    add_schema(&mut h, "shop");
    let begun = answer(h.state_mut(), "app.save", &none).unwrap();
    assert_eq!((begun["saving"].clone(), begun["project"].clone()), (serde_json::json!(true), serde_json::json!("Commerce platform")));
    let ticket = begun["ticket"].clone();
    let saved = |h: &mut Harness<'static, Shell>| answer(h.state_mut(), "app.saved", &serde_json::json!({ "ticket": ticket }));
    assert_eq!(answer(h.state_mut(), "app.save", &none).unwrap()["ticket"], ticket);
    assert_eq!(host.saves.lock().unwrap().len(), 1);
    assert_eq!(saved(&mut h).unwrap()["saving"], true);
    h.state_mut().open_project(crate::Opened { name: "Other".into(), path: "/tmp/Other.archforge".into(), ..Default::default() });
    h.run_steps(2);
    assert_eq!(saved(&mut h).unwrap()["saving"], true, "a parked tab's save is not the shown tab's");
    host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
    h.run_steps(2);
    let done = saved(&mut h).unwrap();
    assert_eq!((done["saved"].clone(), done["saving"].clone()), (serde_json::json!(true), serde_json::json!(false)), "{done}");
    h.state_mut().activate(0);
    h.run_steps(2);
    assert!(!dirty(&h), "the parked project's save marked what it wrote saved");
    add_schema(&mut h, "crm");
    let ticket = answer(h.state_mut(), "app.save", &none).unwrap()["ticket"].clone();
    host.saves.lock().unwrap().pop().unwrap().send(Err(crate::SaveError::Failed("the disk is full".into()))).unwrap();
    h.run_steps(2);
    let failed = answer(h.state_mut(), "app.saved", &serde_json::json!({ "ticket": ticket })).unwrap_err();
    assert!(failed.contains("the disk is full"), "{failed}");
    assert!(answer(h.state_mut(), "app.saved", &serde_json::json!({ "ticket": 999 })).unwrap_err().contains("no save 999"));
    assert!(answer(h.state_mut(), "app.saved", &none).unwrap_err().contains("ticket"));
}

#[test]
fn a_save_whose_tab_closes_before_the_host_answers_is_not_known() {
    use crate::control::answer;
    let (mut h, host) = saving_harness(Some(commerce()), None);
    add_schema(&mut h, "shop");
    let ticket = answer(h.state_mut(), "app.save", &serde_json::json!({})).unwrap()["ticket"].clone();
    h.state_mut().close_tab(0);
    assert!(matches!(h.state().ask, Some(crate::close_ask::Ask::Unsaved { .. })));
    h.state_mut().ask = None;
    h.state_mut().discard_tab(0, true);
    h.run_steps(2);
    host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
    h.run_steps(2);
    assert!(h.state().tabs.is_empty());
    let unknown = answer(h.state_mut(), "app.saved", &serde_json::json!({ "ticket": ticket })).unwrap_err();
    assert!(unknown.contains("not known") && !unknown.contains("failed"), "{unknown}");
}

#[test]
fn a_hold_runs_alone_on_a_model_outside_a_gesture() {
    use crate::hold::HoldRefused;
    assert_eq!(saving_harness(None, None).0.state_mut().begin_hold(), Err(HoldRefused::NoProject));
    let (mut h, _) = saving_harness(Some(commerce()), None);
    let read_only = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().read_only();
    h.state_mut().session.as_mut().unwrap().begin_interaction("sketch.package.add").unwrap();
    assert_eq!(h.state_mut().begin_hold(), Err(HoldRefused::Gesture));
    assert!(!h.state().is_held() && !read_only(&h));
    h.state_mut().session.as_mut().unwrap().cancel().unwrap();
    h.state_mut().begin_hold().unwrap();
    assert!(h.state().is_held() && read_only(&h));
    assert_eq!(h.state_mut().begin_hold(), Err(HoldRefused::Another));
    h.state_mut().end_hold();
    assert!(!h.state().is_held() && !read_only(&h), "the session can change again");
    h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
    h.state_mut().begin_hold().unwrap();
    h.state_mut().end_hold();
    assert!(read_only(&h));
}

#[test]
fn while_held_edits_undo_and_save_are_refused() {
    use archforge_engine::EngineError;
    let (mut h, host) = saving_harness(Some(commerce()), None);
    add_schema(&mut h, "shop");
    h.state_mut().begin_hold().unwrap();
    let session = h.state_mut().session.as_mut().unwrap();
    assert!(matches!(session.execute("sketch.package.add", &serde_json::json!({ "name": "billing" })), Err(EngineError::ReadOnly)));
    assert!(matches!(session.undo(), Err(EngineError::ReadOnly)));
    assert!(!h.state().can_save());
    h.state_mut().save();
    h.state_mut().save_reviewed("A description".into(), 0);
    h.run_steps(2);
    assert!(host.saves.lock().unwrap().is_empty() && !h.state().is_saving(), "no save was asked for");
    h.state_mut().end_hold();
    assert!(h.state().can_save());
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.state_mut().session.as_mut().unwrap().redo().unwrap();
    h.state_mut().save();
    assert_eq!(host.saves.lock().unwrap().len(), 1, "Save works again");
}

#[test]
fn the_save_key_is_left_alone_and_saves_nothing_while_held() {
    use std::sync::atomic::{AtomicBool, Ordering};
    crate::i18n::set_language("en");
    let host = std::sync::Arc::new(SavingHost::default());
    let mut shell = Shell::new(Services { projects: Some(host.clone()), ids: Some(test_ids()), ..Services::default() }, NOTATIONS, &SCREENS);
    shell.open_project(commerce());
    let left = std::sync::Arc::new(AtomicBool::new(false));
    let seen = left.clone();
    let frame = move |ui: &mut egui::Ui, shell: &mut Shell| {
        shell.logic(ui.ctx());
        seen.fetch_or(ui.input(|i| i.key_pressed(egui::Key::S)), Ordering::SeqCst);
        shell.ui(ui);
    };
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1120.0)).build_ui_state(frame, shell);
    h.run_steps(4);
    add_schema(&mut h, "shop");
    let press = |h: &mut Harness<'static, Shell>| {
        h.event(egui::Event::Key { key: egui::Key::S, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
        h.run_steps(2);
    };
    h.state_mut().begin_hold().unwrap();
    press(&mut h);
    assert!(left.swap(false, Ordering::SeqCst), "while held the shell does not take the key");
    assert!(host.saves.lock().unwrap().is_empty() && !h.state().is_saving(), "and no save starts");
    h.state_mut().end_hold();
    press(&mut h);
    assert!(!left.load(Ordering::SeqCst), "after the hold it takes the key");
    assert_eq!(host.saves.lock().unwrap().len(), 1, "and saves");
}

#[test]
fn the_session_generation_moves_with_every_session_shown() {
    let (mut h, _) = saving_harness(Some(commerce()), None);
    let moved = |h: &mut Harness<'static, Shell>, what: &str, last: &mut u64| {
        h.run_steps(3);
        let now = h.state().session_generation();
        assert!(now > *last, "{what}: {now} after {last}");
        *last = now;
    };
    let mut last = 0;
    moved(&mut h, "the first project's model", &mut last);
    h.state_mut().go_home();
    moved(&mut h, "Home", &mut last);
    h.state_mut().activate(0);
    moved(&mut h, "its tab shown from Home", &mut last);
    h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
    moved(&mut h, "another project", &mut last);
    h.state_mut().activate(0);
    moved(&mut h, "back to the first tab", &mut last);
    h.run_steps(3);
    assert_eq!(h.state().session_generation(), last, "frames alone do not move it");
}

#[test]
fn a_hold_hands_the_latest_rows_over_once_and_then_stops_writing() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    let written = || host.written.lock().unwrap().len();
    let edit = |h: &mut Harness<'static, Shell>, name: &str| {
        h.state_mut().session.as_mut().unwrap().execute("sketch.package.add", &serde_json::json!({ "name": name })).unwrap();
    };
    assert!(!h.state_mut().hand_over_held(), "there is no hold to hand over for");
    edit(&mut h, "first");
    let before = written();
    h.state_mut().begin_hold().unwrap();
    assert!(h.state_mut().hand_over_held() && h.state_mut().hand_over_held());
    assert_eq!(written(), before + 1, "the latest rows go over, once");
    h.state_mut().session.as_mut().unwrap().set_read_only(false).unwrap();
    edit(&mut h, "second");
    h.run_steps(3);
    assert_eq!(written(), before + 1);
    h.state_mut().end_hold();
    h.run_steps(3);
    assert_eq!(written(), before + 2, "after the hold the writing goes on");
}

fn edited_project() -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>) {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    add_schema(&mut h, "shop");
    (h, host)
}

fn end_hold(h: &mut Harness<'static, Shell>, how: fn(&mut Shell)) {
    how(h.state_mut());
    h.run_steps(3);
}

fn asked_unsaved(path: &str) -> Option<crate::close_ask::Ask> {
    Some(crate::close_ask::Ask::Unsaved { path: path.into() })
}

const COMMERCE: &str = "/tmp/Commerce platform.archforge";

#[test]
fn showing_another_project_and_opening_wait_for_the_hold() {
    let opened = |name: &str| crate::Opened { name: name.into(), path: format!("/tmp/{name}.archforge").into(), ..Default::default() };
    let (mut h, host) = saving_harness(Some(commerce()), None);
    h.state_mut().open_project(opened("Library"));
    h.run_steps(3);
    h.state_mut().open_path(std::path::Path::new("/tmp/Before.archforge"));
    h.state_mut().begin_hold().unwrap();
    let held = h.state().active;
    h.state_mut().activate(0);
    h.state_mut().go_home();
    h.state_mut().open_path(std::path::Path::new("/tmp/During.archforge"));
    h.state_mut().open_project(opened("Made"));
    host.opens.lock().unwrap().pop().unwrap().1.send(Ok(opened("Before"))).unwrap();
    h.run_steps(3);
    assert_eq!((h.state().active, h.state().tabs.len()), (held, 2), "the project held stays shown, and no answer was taken");
    assert!(host.opens.lock().unwrap().is_empty(), "nothing more was asked to open");
    h.state_mut().end_hold();
    assert_eq!(h.state_mut().begin_hold(), Err(crate::hold::HoldRefused::Another), "what waited runs before the next hold");
    h.run_steps(3);
    let names: Vec<&str> = h.state().tabs.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Commerce platform", "Library", "Before", "Made"], "the answer, then what waited");
    assert_eq!(h.state().active, Some(3), "shown last: the project made");
    let (mut h, host) = saving_harness(Some(commerce()), None);
    h.state_mut().open_project(opened("Library"));
    h.run_steps(3);
    through_hold(
        &mut h,
        &host,
        |s| {
            s.activate(0);
            s.activate(1);
        },
        Shell::end_hold,
    );
    assert_eq!(h.state().active, Some(1));
    let (mut h, host) = saving_harness(Some(commerce()), None);
    through_hold(&mut h, &host, |s| s.open_path(std::path::Path::new("/tmp/Later.archforge")), Shell::end_hold);
    assert_eq!(host.opens.lock().unwrap().len(), 1);
}

#[test]
fn an_opening_waiting_for_the_hold_keeps_folder_picks_off_until_it_runs() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = asked.clone();
    h.state_mut().services.pick_folder = Some(std::sync::Arc::new(move |_: &str| {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        std::sync::mpsc::channel().1
    }));
    h.state_mut().begin_hold().unwrap();
    h.state_mut().open_path(std::path::Path::new("/tmp/Later.archforge"));
    let off = |s: &Shell| !crate::actions::available(s, "home.pin-folder") && !crate::new_project::can_change(s, false);
    assert!(off(h.state()), "Pin a folder and Change… off while the opening waits");
    h.state_mut().pin_from_picker();
    assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 0, "no picker asked");
    end_hold(&mut h, Shell::end_hold);
    assert_eq!(host.opens.lock().unwrap().len(), 1, "the opening runs after the hold");
    assert!(!off(h.state()), "and the pickers are back");
}

fn through_hold(h: &mut Harness<'static, Shell>, host: &SavingHost, during: impl FnOnce(&mut Shell), how: fn(&mut Shell)) {
    h.state_mut().begin_hold().unwrap();
    during(h.state_mut());
    h.run_steps(3);
    let asked = (host.saves.lock().unwrap().len(), host.closed.lock().unwrap().len(), host.opens.lock().unwrap().len());
    assert_eq!((h.state().ask.clone(), asked, h.state().quitting()), (None, (0, 0, 0), false), "nothing runs while held");
    end_hold(h, how);
}

#[test]
fn a_close_and_a_quit_wait_for_the_hold_and_then_run() {
    use crate::hold::Waiting;
    let (mut h, host) = edited_project();
    through_hold(&mut h, &host, |s| s.close_tab(0), Shell::end_hold);
    assert_eq!(h.state().ask, asked_unsaved(COMMERCE), "a close asks its usual question after the hold");
    let (mut h, host) = edited_project();
    through_hold(&mut h, &host, |s| s.save_and_close(0), Shell::end_hold);
    assert_eq!(host.saves.lock().unwrap().len(), 1, "Save answered while held is kept");
    let (mut h, host) = edited_project();
    h.state_mut().save_and_close(0);
    let answer = host.saves.lock().unwrap().pop().unwrap();
    through_hold(&mut h, &host, |_| answer.send(Ok(true)).unwrap(), Shell::end_hold);
    assert_eq!(host.closed.lock().unwrap().len(), 1);
    let (mut h, host) = edited_project();
    let twice = |s: &mut Shell| assert!(s.remember(Waiting::Quit) && s.remember(Waiting::Quit));
    through_hold(&mut h, &host, twice, Shell::end_hold);
    assert_eq!(h.state().ask, asked_unsaved(COMMERCE));
    h.state_mut().ask = None;
    h.state_mut().cancel_quit();
    h.run_steps(3);
    assert_eq!(h.state().ask, None, "the second request was the same quit");
    let (mut h, host) = saving_harness(Some(commerce()), None);
    through_hold(&mut h, &host, Shell::request_quit, Shell::end_hold);
    assert!(h.state().quit_confirmed(), "nothing unsaved: the quit goes through");
    let (mut h, _) = edited_project();
    h.state_mut().request_quit();
    h.run_steps(2);
    h.state_mut().ask = None;
    h.state_mut().begin_hold().unwrap();
    h.run_steps(3);
    assert_eq!(h.state().ask, None);
    end_hold(&mut h, Shell::end_hold);
    assert_eq!(h.state().ask, asked_unsaved(COMMERCE));
    let (mut h, host) = edited_project();
    h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
    h.run_steps(3);
    add_schema(&mut h, "books");
    through_hold(
        &mut h,
        &host,
        |s| {
            s.close_tab(0);
            s.close_tab(1);
        },
        Shell::end_hold,
    );
    assert_eq!(h.state().ask, asked_unsaved(COMMERCE));
    h.state_mut().ask = None;
    h.run_steps(3);
    assert_eq!(h.state().ask, asked_unsaved("/tmp/Library.archforge"));
}

#[test]
fn a_close_that_waited_for_a_failed_hold_asks_first() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        through_hold(&mut h, &host, |s| s.close_tab(0), Shell::fail_hold);
        assert_eq!(h.state().ask, Some(crate::close_ask::Ask::HoldFailed { path: COMMERCE.into(), held: "Commerce platform".into() }));
        assert!(host.closed.lock().unwrap().is_empty(), "it did not run on a state nobody saw");
        assert!(painted(&h).iter().any(|t| t == "Close Commerce platform?"), "{:?}", painted(&h));
        let at = rect_of(&h, "close-ask.go-on").center();
        click(&mut h, at);
        h.run_steps(2);
        assert_eq!(host.closed.lock().unwrap().len(), 1, "closed once the person said so");
    }
    let (mut h, host) = edited_project();
    through_hold(
        &mut h,
        &host,
        |s| {
            s.save_and_close(0);
            s.discard_tab(0, true);
        },
        Shell::fail_hold,
    );
    assert_eq!(h.state().ask, asked_unsaved(COMMERCE));
    assert!(host.saves.lock().unwrap().is_empty() && host.discarded.lock().unwrap().is_empty());
    let (mut h, host) = saving_harness(Some(commerce()), None);
    h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
    h.run_steps(3);
    through_hold(&mut h, &host, |s| s.close_tab(0), Shell::fail_hold);
    assert_eq!(h.state().ask, Some(crate::close_ask::Ask::HoldFailed { path: COMMERCE.into(), held: "Library".into() }));
    assert!(painted(&h).iter().any(|t| t == "Close Commerce platform?"), "{:?}", painted(&h));
    assert!(painted(&h).iter().any(|t| t.starts_with("The last change to Library")), "{:?}", painted(&h));
    let (mut h, host) = edited_project();
    through_hold(&mut h, &host, |s| s.close_tab(0), Shell::fail_hold);
    h.state_mut().ask = None;
    through_hold(&mut h, &host, |s| s.save_and_close(0), Shell::end_hold);
    assert_eq!(host.saves.lock().unwrap().len(), 1);
}

#[test]
fn a_quit_that_waited_for_a_failed_hold_asks_first() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    let home_then_quit = |s: &mut Shell| {
        s.go_home();
        assert!(s.remember(crate::hold::Waiting::Quit));
    };
    through_hold(&mut h, &host, home_then_quit, Shell::fail_hold);
    assert_eq!(h.state().ask, Some(crate::close_ask::Ask::HoldFailed { path: COMMERCE.into(), held: "Commerce platform".into() }));
    assert!(!h.state().quit_confirmed());
    let (mut h, host) = saving_harness(Some(commerce()), None);
    for (theme, go_on) in [(ThemeKind::Light, false), (ThemeKind::Dark, true)] {
        h.state_mut().state.theme = theme;
        through_hold(&mut h, &host, Shell::request_quit, Shell::fail_hold);
        assert!(!h.state().quit_confirmed() && painted(&h).iter().any(|t| t == "Quit Archforge?"), "{:?}", painted(&h));
        let at = rect_of(&h, if go_on { "close-ask.go-on" } else { "close-ask.keep" }).center();
        click(&mut h, at);
        h.run_steps(3);
        assert_eq!((h.state().quit_confirmed(), h.state().quitting()), (go_on, false));
    }
}

fn rows_now(h: &Harness<'static, Shell>) -> std::sync::Arc<archforge_mof::rows::Rows> {
    let (tables, junctions) = NOTATIONS.storage();
    std::sync::Arc::new(archforge_mof::rows::snapshot(h.state().session.as_ref().unwrap().doc(), &tables, &junctions).unwrap())
}

type TestJob = (
    crate::replace::Job,
    std::sync::Arc<std::sync::atomic::AtomicBool>,
    std::sync::mpsc::Sender<Result<(), crate::replace::JobFailure>>,
    std::sync::mpsc::Sender<Result<bool, String>>,
);

fn test_job() -> TestJob {
    let (answer, answers) = std::sync::mpsc::channel();
    let (reading, readings) = std::sync::mpsc::channel();
    let started = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = started.clone();
    let run = Box::new(move || {
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
        answers
    });
    (crate::replace::Job { run, read_back: Box::new(move || readings) }, started, answer, reading)
}

fn held_until_closed(h: &mut Harness<'static, Shell>, schema: &str, during: impl FnOnce(&mut Shell)) {
    let empty = rows_now(h);
    add_schema(h, schema);
    let (job, _, answer, reading) = test_job();
    let read = start_replacing(h, Some(job));
    during(h.state_mut());
    read.send(Ok(empty)).unwrap();
    h.run_steps(3);
    drop(answer);
    h.run_steps(2);
    drop(reading);
    h.run_steps(3);
}

fn start_replacing(h: &mut Harness<'static, Shell>, job: Option<crate::replace::Job>) -> std::sync::mpsc::Sender<crate::VersionRead> {
    let (read, answer) = std::sync::mpsc::channel();
    h.state_mut().begin_replacement(answer, job).unwrap();
    h.run_steps(4);
    read
}

trait Steps {
    fn steps(&mut self, n: usize);
}

impl Steps for Harness<'static, Shell> {
    fn steps(&mut self, n: usize) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut left = n;
        while left > 0 {
            assert!(std::time::Instant::now() < until, "still comparing");
            let waiting = self.state_mut().comparing();
            self.run_steps(1);
            left -= usize::from(!waiting);
        }
    }
}

fn work_and_earlier() -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>, std::sync::Arc<archforge_mof::rows::Rows>) {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    let earlier = rows_now(&h);
    add_schema(&mut h, "shop");
    (h, host, earlier)
}

fn start_viewing(h: &mut Harness<'static, Shell>, commit: &str) {
    h.state_mut().view_version(commit).unwrap();
    h.run_steps(3);
}

fn answer_read(h: &mut Harness<'static, Shell>, host: &SavingHost, answer: crate::VersionRead) {
    host.reads.lock().unwrap().remove(0).1.send(answer).unwrap();
    h.run_steps(4);
}

fn the_work_shows(h: &Harness<'static, Shell>) {
    assert_eq!(h.state().viewing(), None);
    assert!(!h.state().is_held());
    assert!(schema_names(h).contains(&"shop".to_string()));
    assert!(!h.state().session.as_ref().unwrap().read_only());
}

#[test]
fn a_version_shows_read_only_and_going_back_restores_the_work() {
    let (mut h, host, earlier) = work_and_earlier();
    let (diagram, shop) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let shop = s.execute("sketch.package.add", &serde_json::json!({ "name": "till" })).unwrap().value["id"].as_str().unwrap().to_string();
        let d = s.execute("diagram.add", &serde_json::json!({ "kind": SKETCH, "element": shop, "name": "Till" })).unwrap().value;
        (archforge_mof::Uuid::parse(d["id"].as_str().unwrap()).unwrap(), shop)
    };
    crate::canvas::open(h.state_mut(), diagram);
    h.run_steps(3);
    h.state_mut().canvas.pan = egui::vec2(31.0, 47.0);
    h.state_mut().canvas.zoom = 1.5;
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute("view.select", &serde_json::json!({ "ids": [shop] })).unwrap();
    let selection = s.view().selection.clone();
    let generation = h.state().session_generation();
    let shell = h.state_mut();
    shell.save_error = Some("kept".into());
    (shell.explorer.filter, shell.diagrams.filter) = ("in tree".into(), "in list".into());
    shell.panels.menu_scroll = Some(("menu".into(), 9.0));

    start_viewing(&mut h, "c1");
    assert_eq!(h.state().viewing(), None, "nothing shows before the read answers");
    answer_read(&mut h, &host, Ok(earlier));
    assert_eq!(h.state().viewing(), Some("c1"));
    assert!(!schema_names(&h).contains(&"shop".to_string()));
    assert!(!h.state().is_held());
    assert!(h.state().session.as_ref().unwrap().read_only());
    assert!(h.state().canvas.tabs.is_empty(), "the version starts with its own view");
    assert_eq!(h.state().session_generation(), generation + 1);
    h.run_steps(3);

    assert!(h.state_mut().back_to_current_work());
    h.run_steps(3);
    the_work_shows(&h);
    assert_eq!(h.state().session_generation(), generation + 2);
    let canvas = &h.state().canvas;
    assert_eq!((canvas.tabs.clone(), canvas.active, canvas.pan, canvas.zoom), (vec![diagram], Some(diagram), egui::vec2(31.0, 47.0), 1.5));
    assert_eq!(h.state().session.as_ref().unwrap().view().selection, selection);
    assert!(h.state().session.as_ref().unwrap().is_dirty());
    let shell = h.state();
    assert_eq!(shell.save_error.as_deref(), Some("kept"));
    assert_eq!((shell.explorer.filter.as_str(), shell.diagrams.filter.as_str()), ("in tree", "in list"));
    assert_eq!(shell.panels.menu_scroll, Some(("menu".into(), 9.0)));
    let s = h.state_mut().session.as_mut().unwrap();
    s.undo().unwrap();
    s.undo().unwrap();
    assert!(
        !h.state().session.as_ref().unwrap().doc().alive().any(|o| archforge_core::name_of(h.state().session.as_ref().unwrap().doc(), o) == "till")
    );
    assert!(!h.state_mut().back_to_current_work(), "nothing to go back from");
}

#[test]
fn nothing_is_written_saved_or_kept_while_a_version_shows() {
    let (mut h, host, earlier) = work_and_earlier();
    h.state_mut().canvas.zoom = 2.0;
    h.run_steps(2);
    let path = std::path::PathBuf::from(COMMERCE);
    let view = h.state().state.view_of(&path).cloned().unwrap();
    assert_eq!(view.zoom, 2.0);
    start_viewing(&mut h, "c1");
    let written = host.written.lock().unwrap().len();
    answer_read(&mut h, &host, Ok(earlier));
    assert!(!h.state().session.as_ref().unwrap().is_dirty());
    h.run_steps(4);
    assert_eq!(host.written.lock().unwrap().len(), written);
    assert_eq!(h.state().state.view_of(&path), Some(&view));
    assert!(h.state().tab_unsaved(0), "the set-aside work is what is unsaved");
    assert!(!h.state().can_save());
    h.state_mut().written = Some(h.state().session.as_ref().unwrap().revision());
    h.state_mut().start_save(None, crate::SavedBy::Person("Ada".into()));
    h.state_mut().written = None;
    assert!(host.saved_by.lock().unwrap().is_empty());
    assert!(h.state_mut().back_to_current_work());
    h.run_steps(3);
    assert_eq!(host.written.lock().unwrap().len(), written, "the work counts as handed over still");
}

#[test]
fn every_way_out_returns_to_the_work_first() {
    type Check = fn(&mut Harness<'static, Shell>, &SavingHost);
    let asked: Check = |h, _| assert_eq!(h.state().ask, asked_unsaved(COMMERCE));
    let parked: Check = |h, _| {
        h.state_mut().activate(0);
        h.run_steps(3);
        the_work_shows(h);
        assert!(dirty(h));
    };
    let routes: [(fn(&mut Shell), Check); 6] = [
        (Shell::go_home, parked),
        (|s| s.activate(1), parked),
        (|s| s.close_tab(0), asked),
        (Shell::request_quit, asked),
        (|s| s.save_and_close(0), |_, host| assert_eq!(host.saved_by.lock().unwrap().len(), 1)),
        (|s| s.discard_tab(0, true), |_, host| assert_eq!(*host.discarded.lock().unwrap(), vec![std::path::PathBuf::from(COMMERCE)])),
    ];
    for (route, check) in routes {
        let (mut h, host, earlier) = work_and_earlier();
        h.state_mut().open_project(crate::Opened { name: "Other".into(), path: "/tmp/Other.archforge".into(), ..Default::default() });
        h.run_steps(3);
        h.state_mut().activate(0);
        h.run_steps(3);
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        assert_eq!(h.state().viewing(), Some("c1"));
        route(h.state_mut());
        h.run_steps(3);
        assert_eq!(h.state().viewing(), None);
        check(&mut h, &host);
    }
}

#[test]
fn a_read_that_fails_leaves_the_work_and_says_why() {
    for refused in [true, false] {
        let (mut h, host, _) = work_and_earlier();
        start_viewing(&mut h, "c1");
        if refused {
            answer_read(&mut h, &host, Err("Too many versions".to_string().into()));
        } else {
            host.reads.lock().unwrap().clear();
            h.run_steps(4);
        }
        the_work_shows(&h);
        let said = h.state().save_error.clone().unwrap();
        assert_eq!(said.contains("Too many"), refused, "{said}");
        h.state_mut().session.as_mut().unwrap().execute("sketch.package.add", &serde_json::json!({ "name": "after" })).unwrap();
    }
}

#[test]
fn going_back_during_the_read_lets_no_late_answer_land() {
    let (mut h, host, earlier) = work_and_earlier();
    start_viewing(&mut h, "c1");
    let (_, late) = host.reads.lock().unwrap().remove(0);
    assert!(h.state_mut().back_to_current_work());
    h.run_steps(3);
    the_work_shows(&h);
    late.send(Ok(earlier.clone())).unwrap();
    h.run_steps(3);
    the_work_shows(&h);
    assert_eq!(h.state().loads.kept_commits(), ["c1"], "the late answer lands nowhere but the cache");
    start_viewing(&mut h, "c2");
    answer_read(&mut h, &host, Ok(earlier));
    assert_eq!(h.state().viewing(), Some("c2"));
}

#[test]
fn closing_or_quitting_during_the_read_asks_about_the_work() {
    let routes: [fn(&mut Shell); 2] = [|s| s.close_tab(0), Shell::request_quit];
    for route in routes {
        let (mut h, host, earlier) = work_and_earlier();
        start_viewing(&mut h, "c1");
        route(h.state_mut());
        h.run_steps(2);
        assert_eq!(h.state().ask, None, "it waits for the read");
        answer_read(&mut h, &host, Ok(earlier));
        h.run_steps(3);
        the_work_shows(&h);
        assert_eq!(h.state().ask, asked_unsaved(COMMERCE));
    }
}

const OTHER: &str = "/tmp/Other.archforge";

fn project_named(name: &str) -> crate::Opened {
    crate::Opened { name: name.into(), path: format!("/tmp/{name}.archforge").into(), ..Default::default() }
}

fn shown_project(h: &Harness<'static, Shell>) -> Option<std::path::PathBuf> {
    h.state().project.as_ref().map(|p| p.path.clone())
}

fn beside_another(
    other_first: bool,
) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>, usize, usize, std::sync::Arc<archforge_mof::rows::Rows>) {
    let [first, second] = if other_first { ["Other", "Commerce platform"] } else { ["Commerce platform", "Other"] };
    let (own, other) = if other_first { (1, 0) } else { (0, 1) };
    let (mut h, host) = saving_harness(Some(project_named(first)), None);
    h.state_mut().open_project(project_named(second));
    h.run_steps(3);
    h.state_mut().activate(other);
    h.run_steps(3);
    add_schema(&mut h, "till");
    h.state_mut().activate(own);
    h.run_steps(3);
    let earlier = rows_now(&h);
    add_schema(&mut h, "shop");
    (h, host, own, other, earlier)
}

fn the_other_shows(h: &Harness<'static, Shell>) {
    assert_eq!(shown_project(h).as_deref(), Some(std::path::Path::new(OTHER)));
    let names = schema_names(h);
    assert!(names.contains(&"till".to_string()) && !names.contains(&"shop".to_string()), "{names:?}");
    assert!(!h.state().session.as_ref().unwrap().read_only());
}

#[test]
fn the_work_goes_back_to_its_own_project_on_every_path() {
    let routes: [(fn(&mut Shell, usize), Option<&str>); 4] = [
        (|s, other| s.activate(other), Some(OTHER)),
        (|s, _| s.go_home(), None),
        (|s, _| s.open_project(project_named("Third")), Some("/tmp/Third.archforge")),
        (|s, _| s.open_project(project_named("Other")), Some(OTHER)),
    ];
    for other_first in [false, true] {
        for (route, shows) in routes {
            let (mut h, host, own, other, earlier) = beside_another(other_first);
            start_viewing(&mut h, "c1");
            answer_read(&mut h, &host, Ok(earlier));
            route(h.state_mut(), other);
            h.run_steps(3);
            assert_eq!(h.state().viewing(), None);
            assert_eq!(shown_project(&h).as_deref(), shows.map(std::path::Path::new));
            if shows == Some(OTHER) {
                the_other_shows(&h);
            }
            assert!(!h.state_mut().back_to_current_work(), "nothing went along to the project shown");
            h.state_mut().activate(own);
            h.run_steps(3);
            assert_eq!(shown_project(&h).as_deref(), Some(std::path::Path::new(COMMERCE)));
            the_work_shows(&h);
            assert!(dirty(&h));
        }
    }
}

#[test]
fn clearing_the_workspace_leaves_nothing_for_the_next_project() {
    for other_first in [false, true] {
        let (mut h, host, own, _, earlier) = beside_another(other_first);
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        h.state_mut().closed(own);
        h.run_steps(3);
        assert_eq!(h.state().viewing(), None);
        assert!(!h.state_mut().back_to_current_work());
        the_other_shows(&h);
    }
}

#[test]
fn a_tab_named_during_the_read_is_the_one_acted_on() {
    for other_first in [false, true] {
        let (mut h, host, own, other, earlier) = beside_another(other_first);
        start_viewing(&mut h, "c1");
        h.state_mut().activate(other);
        answer_read(&mut h, &host, Ok(earlier));
        h.run_steps(3);
        assert_eq!(h.state().viewing(), None);
        the_other_shows(&h);
        h.state_mut().activate(own);
        h.run_steps(3);
        the_work_shows(&h);

        let (mut h, host, _, other, earlier) = beside_another(other_first);
        start_viewing(&mut h, "c1");
        h.state_mut().discard_tab(other, true);
        answer_read(&mut h, &host, Ok(earlier));
        h.run_steps(3);
        assert_eq!(*host.discarded.lock().unwrap(), vec![std::path::PathBuf::from(OTHER)]);
        assert_eq!(h.state().viewing(), Some("c1"));
        assert!(h.state_mut().back_to_current_work());
        h.run_steps(3);
        assert_eq!(shown_project(&h).as_deref(), Some(std::path::Path::new(COMMERCE)));
        the_work_shows(&h);
    }
}

#[test]
fn closing_without_asking_stops_on_the_works_refused_write() {
    let (mut h, host, earlier) = work_and_earlier();
    start_viewing(&mut h, "c1");
    answer_read(&mut h, &host, Ok(earlier));
    h.state_mut().close_tab_now(0);
    h.run_steps(2);
    assert_eq!(h.state().viewing(), None);
    assert_eq!(host.closed.lock().unwrap().as_slice(), [std::path::PathBuf::from(COMMERCE)]);
    host.closings.lock().unwrap().remove(0).send(Err("could not write".into())).unwrap();
    h.run_steps(2);
    assert_eq!(h.state().tabs[0].close_error, Some(crate::CloseError::Said("could not write".into())));
}

#[test]
fn closing_a_parked_tab_hands_its_last_edit_over_off_the_frame() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    h.state_mut().open_project(crate::Opened { name: "Other".into(), path: "/tmp/Other.archforge".into(), ..Default::default() });
    h.run_steps(2);
    let parked = h.state_mut().tabs[0].parked.as_mut().and_then(|p| p.session.as_mut()).unwrap();
    parked.execute("sketch.package.add", &serde_json::json!({ "name": "shop" })).unwrap();
    let built = archforge_mof::rows::built_here();
    h.state_mut().close_tab_now(0);
    assert_eq!(archforge_mof::rows::built_here(), built, "no rows were built on the frame");
    let (tables, junctions) = NOTATIONS.storage();
    let session = h.state().tabs[0].parked.as_ref().and_then(|p| p.session.as_ref()).unwrap();
    let edit = archforge_mof::rows::snapshot(session.doc(), &tables, &junctions).unwrap();
    assert_eq!(host.written.lock().unwrap().last(), Some(&(std::path::PathBuf::from(COMMERCE), edit)), "the edit was handed over");
    assert_eq!(host.closed.lock().unwrap().as_slice(), [std::path::PathBuf::from(COMMERCE)]);
}

fn viewing_word() -> String {
    format!("{}: ", crate::control::VIEWING)
}

#[track_caller]
fn refused_for_viewing(answer: Result<serde_json::Value, String>, what: &str) {
    match answer {
        Err(refused) => assert!(refused.starts_with(&viewing_word()), "{what}: {refused}"),
        Ok(value) => panic!("{what} ran: {value}"),
    }
}

fn accepted(h: &Harness<'static, Shell>, method: &str, params: serde_json::Value, read_only: bool) -> crate::control::ControlRequest {
    crate::control::ControlRequest {
        method: method.into(),
        params,
        origin: None,
        conversation: None,
        reply: std::sync::mpsc::channel().0,
        state: Default::default(),
        read_only,
        live: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
        generation: h.state().session_generation(),
    }
}

fn changing_requests() -> Vec<(&'static str, serde_json::Value)> {
    let add = serde_json::json!({ "command": "sketch.package.add", "params": { "name": "x" } });
    let mixed = serde_json::json!({ "steps": [{ "command": "sketch.package.list" }, add] });
    vec![
        ("engine.execute", add.clone()),
        ("engine.execute", serde_json::json!({ "command": "view.select", "params": { "ids": [] } })),
        ("engine.batch", serde_json::json!({ "steps": [add] })),
        ("engine.batch", mixed),
        ("engine.undo", serde_json::json!({})),
        ("engine.redo", serde_json::json!({})),
        ("app.save", serde_json::json!({})),
    ]
}

fn every_change_is_refused(h: &mut Harness<'static, Shell>) {
    let revision = h.state().session.as_ref().unwrap().revision();
    for (method, params) in changing_requests() {
        for read_only in [false, true] {
            let request = accepted(h, method, params.clone(), read_only);
            refused_for_viewing(crate::control::answer_request(h.state_mut(), &request), method);
        }
        refused_for_viewing(crate::control::answer(h.state_mut(), method, &params), method);
    }
    assert_eq!(h.state().session.as_ref().unwrap().revision(), revision);
}

fn inspected(h: &mut Harness<'static, Shell>) -> serde_json::Value {
    let request = accepted(h, "document.inspect", serde_json::json!({}), false);
    crate::control::answer_request(h.state_mut(), &request).unwrap()
}

#[test]
fn an_agent_can_read_a_version_and_change_nothing_until_it_goes_back() {
    let (mut h, host, earlier) = work_and_earlier();
    assert_eq!(inspected(&mut h)["viewing"], serde_json::Value::Null);
    start_viewing(&mut h, "c1");
    answer_read(&mut h, &host, Ok(earlier));
    let saves = host.saved_by.lock().unwrap().len();
    every_change_is_refused(&mut h);
    assert_eq!(host.saved_by.lock().unwrap().len(), saves, "no save started");

    let listing = serde_json::json!({ "command": "sketch.package.list" });
    let batch = serde_json::json!({ "steps": [listing.clone(), listing.clone()] });
    for (method, params) in [
        ("engine.commands", serde_json::json!({})),
        ("engine.describe", serde_json::json!({ "command": "sketch.package.add" })),
        ("ui.inspect", serde_json::json!({})),
        ("sketch.job.request", serde_json::json!({})),
    ] {
        let request = accepted(&h, method, params, false);
        assert!(crate::control::answer_request(h.state_mut(), &request).is_ok(), "{method}");
    }
    let long = serde_json::json!({ "steps": vec![listing.clone(); crate::control::MAX_STEPS + 1] });
    assert!(crate::control::answer(h.state_mut(), "engine.batch", &long).unwrap_err().contains("1 to 256"), "its own reason");
    for (method, params) in [("engine.execute", listing.clone()), ("engine.batch", batch)] {
        let request = accepted(&h, method, params, true);
        let answer = crate::control::answer_request(h.state_mut(), &request).unwrap().to_string();
        assert!(!answer.contains("shop"), "{method} describes the version: {answer}");
    }
    let saved = accepted(&h, "app.saved", serde_json::json!({ "ticket": 99 }), false);
    assert!(crate::control::answer_request(h.state_mut(), &saved).unwrap_err().contains("no save 99"));
    let shown = inspected(&mut h);
    assert_eq!(shown["viewing"], serde_json::json!({ "version": "c1", "reading": false, "work_unsaved": true }));
    assert_eq!((&shown["unsaved"], &shown["undo"]), (&serde_json::json!(false), &serde_json::Value::Null), "the rest is the version's");

    assert!(h.state_mut().back_to_current_work());
    h.run_steps(3);
    assert_eq!(inspected(&mut h)["viewing"], serde_json::Value::Null);
    let add = accepted(&h, "engine.execute", serde_json::json!({ "command": "sketch.package.add", "params": { "name": "after" } }), false);
    assert!(crate::control::answer_request(h.state_mut(), &add).is_ok());
    assert!(schema_names(&h).contains(&"after".to_string()));
    let save = accepted(&h, "app.save", serde_json::json!({}), false);
    assert!(crate::control::answer_request(h.state_mut(), &save).is_ok());
    assert_eq!(host.saved_by.lock().unwrap().len(), saves + 1);
}

#[test]
fn a_version_still_being_read_counts_as_viewing() {
    let (mut h, host, earlier) = work_and_earlier();
    start_viewing(&mut h, "c1");
    every_change_is_refused(&mut h);
    assert_eq!(inspected(&mut h)["viewing"], serde_json::json!({ "version": "c1", "reading": true, "work_unsaved": true }));
    assert!(schema_names(&h).contains(&"shop".to_string()), "the work still shows");
    answer_read(&mut h, &host, Ok(earlier));
    assert_eq!(inspected(&mut h)["viewing"]["reading"], false);
}

#[test]
fn a_request_accepted_before_a_change_of_session_runs_on_neither() {
    let from_another_session = |answer: Result<serde_json::Value, String>| answer.is_err_and(|why| why.contains("after this request was sent"));
    let add = serde_json::json!({ "command": "sketch.package.add", "params": { "name": "x" } });
    let (mut h, host, earlier) = work_and_earlier();
    let before_viewing = accepted(&h, "engine.execute", add.clone(), false);
    let reading_before = accepted(&h, "document.inspect", serde_json::json!({}), false);
    start_viewing(&mut h, "c1");
    answer_read(&mut h, &host, Ok(earlier));
    for request in [&before_viewing, &reading_before] {
        assert!(from_another_session(crate::control::answer_request(h.state_mut(), request)));
    }
    let while_viewing = accepted(&h, "engine.execute", add, false);
    let revision = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().revision();
    assert!(h.state_mut().back_to_current_work());
    h.run_steps(3);
    let work = revision(&h);
    assert!(from_another_session(crate::control::answer_request(h.state_mut(), &while_viewing)));
    assert_eq!(revision(&h), work);
}

fn agent_call(h: &mut Harness<'static, Shell>, method: &str, params: serde_json::Value, read_only: bool) -> Result<serde_json::Value, String> {
    let request = accepted(h, method, params, read_only);
    crate::control::answer_request(h.state_mut(), &request)
}

fn sketch_job(h: &Harness<'static, Shell>) -> Option<&'static str> {
    h.state().notation_states.own::<SketchState>().unwrap().job.as_ref().map(|j| j.state)
}

#[test]
fn a_notations_method_goes_pending_ready_cancelled_and_past_its_deadline_through_the_hook() {
    let (mut h, ..) = sketch_harness();
    let status = |h: &mut Harness<'static, Shell>, n: u64| agent_call(h, "sketch.job.status", serde_json::json!({ "request": n }), false);
    let first = agent_call(&mut h, "sketch.job.request", serde_json::json!({}), false).unwrap();
    assert_eq!(first["state"], "pending");
    assert_eq!(status(&mut h, 1).unwrap()["state"], "pending", "pending until done");
    h.state_mut().notation_states.own_mut::<SketchState>().unwrap().job.as_mut().unwrap().done = true;
    h.step();
    assert_eq!(sketch_job(&h), Some("ready"), "the frame looked after it");
    assert_eq!(status(&mut h, 1).unwrap()["state"], "ready");

    assert_eq!(agent_call(&mut h, "sketch.job.request", serde_json::json!({}), true).unwrap()["request"], 2, "a read-only token may ask");
    assert_eq!(agent_call(&mut h, "sketch.job.cancel", serde_json::json!({ "request": 2 }), true).unwrap()["state"], "cancelled");
    assert_eq!(status(&mut h, 2).unwrap()["state"], "cancelled");
    assert!(status(&mut h, 1).unwrap_err().starts_with("expiredResult: "), "the job replaced");

    agent_call(&mut h, "sketch.job.request", serde_json::json!({}), false).unwrap();
    let start = h.ctx.input(|i| i.time);
    let frames_until = |h: &mut Harness<'static, Shell>, seconds: f64| {
        for tenth in 1..=(seconds * 10.0) as u32 {
            h.input_mut().time = Some(start + f64::from(tenth) / 10.0);
            h.step();
        }
    };
    frames_until(&mut h, 1.0);
    assert_eq!(sketch_job(&h), Some("pending"), "a second of input time");
    frames_until(&mut h, 2.5);
    assert_eq!(sketch_job(&h), Some("deadlineExceeded"), "past two seconds, with no input event and no call");
    assert_eq!(status(&mut h, 3).unwrap()["state"], "deadlineExceeded");
}

#[test]
fn a_notations_method_passes_the_shells_checks_as_a_read() {
    crate::i18n::set_language("en");
    let (mut h, ..) = sketch_harness();
    let earlier = accepted(&h, "sketch.job.request", serde_json::json!({}), true);
    h.state_mut().begin_hold().unwrap();
    assert!(agent_call(&mut h, "sketch.job.request", serde_json::json!({}), true).is_ok(), "held, read-only");
    h.state_mut().end_hold();
    let refused = agent_call(&mut h, "sketch.job.status", serde_json::json!({ "request": 1, "page": 2 }), false).unwrap_err();
    assert_eq!(refused, "sketch.job.status has no parameter \"page\"; it takes request");
    let refused = agent_call(&mut h, "sketch.job.status", serde_json::json!({ "request": "one" }), false).unwrap_err();
    assert!(refused.contains("\"request\" must be of type integer"), "{refused}");
    let refused = agent_call(&mut h, "sketch.job.request", serde_json::json!({ "package": "x" }), false).unwrap_err();
    assert_eq!(refused, "sketch.job.request takes no parameters, not \"package\"");
    let refused = agent_call(&mut h, "sketch.job.stop", serde_json::json!({}), false).unwrap_err();
    assert!(refused.contains("engine.commands") && refused.contains("sketch.job.request, sketch.job.status, sketch.job.cancel"), "{refused}");
    h.state_mut().notation_states.own_mut::<SketchState>().unwrap().silent = true;
    let refused = agent_call(&mut h, "sketch.job.status", serde_json::json!({ "request": 1 }), false).unwrap_err();
    assert_eq!(refused, "sketch.job.status is listed, but its notation answers nothing to it", "never an empty success");
    h.state_mut().notation_states.own_mut::<SketchState>().unwrap().silent = false;
    h.state_mut().session_replaced();
    let refused = crate::control::answer_request(h.state_mut(), &earlier).unwrap_err();
    assert!(refused.starts_with("changed: "), "{refused}");
    assert_eq!(h.state().notation_states.own::<SketchState>().unwrap().jobs, 1, "the earlier request started nothing");
}

#[test]
fn the_refusal_keeps_its_word_and_translates_its_sentence() {
    assert_eq!(crate::control::VIEWING, "viewing", "agents rely on the word");
    let (mut h, host, earlier) = work_and_earlier();
    start_viewing(&mut h, "c1");
    answer_read(&mut h, &host, Ok(earlier));
    let mut sentence_in = |language: &str| {
        crate::i18n::set_language(language);
        let refused = crate::control::answer(h.state_mut(), "app.save", &serde_json::json!({})).unwrap_err();
        crate::i18n::set_language("en");
        refused.strip_prefix(&viewing_word()).unwrap_or_else(|| panic!("the word stays as it is: {refused}")).to_string()
    };
    let (english, german) = (sentence_in("en"), sentence_in("de"));
    assert!(english.contains("current work"), "it says how to return: {english}");
    assert!(!german.is_empty());
    assert_ne!(german, english, "the sentence is translated");
}

fn chat_and_a_version(
    theme: ThemeKind,
) -> (Harness<'static, Shell>, crate::chat_fixture::Rig, std::sync::Arc<SavingHost>, std::sync::Arc<archforge_mof::rows::Rows>) {
    let (mut h, rig) = chat_harness(theme, true);
    let host = std::sync::Arc::new(SavingHost::default());
    h.state_mut().services.projects = Some(host.clone());
    let earlier = rows_now(&h);
    (h, rig, host, earlier)
}

fn chat_turns<'a>(h: &'a Harness<'static, Shell>) -> &'a [crate::chat_panel::Turn] {
    &h.state().chat_panel.chat.as_ref().unwrap().turns
}

#[test]
fn no_question_goes_while_a_version_is_in_view() {
    use crate::chat::{ChatEvent, FailureKind, TurnEnd};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig, host, earlier) = chat_and_a_version(theme);
        ask_in_chat(&mut h, "First");
        chat_event(&mut h, &rig, failed_turn(FailureKind::Other));
        let id = h.state().chat_panel.chat.as_ref().unwrap().id;
        let nothing_goes = |h: &mut Harness<'static, Shell>| {
            h.state_mut().chat_panel.draft = "Second".into();
            let before = (chat_turns(h).len(), chat_calls(&rig).0, chat_calls(&rig).1, rig.store.kept(id).unwrap().turns.len());
            crate::chat_panel::send(h.state_mut());
            crate::chat_panel::retry(h.state_mut(), None);
            assert!(!h.state().chat_panel.chat.as_ref().unwrap().step.busy(), "nothing is written");
            h.run_steps(3);
            assert_eq!((chat_turns(h).len(), chat_calls(&rig).0, chat_calls(&rig).1, rig.store.kept(id).unwrap().turns.len()), before);
            assert_eq!(h.state().chat_panel.draft, "Second", "the text stays");
        };
        start_viewing(&mut h, "c1");
        nothing_goes(&mut h);
        answer_read(&mut h, &host, Ok(earlier));
        assert_eq!(h.state().viewing(), Some("c1"));
        nothing_goes(&mut h);

        assert!(h.state_mut().back_to_current_work());
        h.run_steps(3);
        let turns = chat_turns(&h).len();
        crate::chat_panel::send(h.state_mut());
        h.run();
        assert_eq!(chat_turns(&h).len(), turns + 1, "the same question goes");
        chat_event(&mut h, &rig, ChatEvent::Text { delta: "its own reply".into() });
        chat_event(&mut h, &rig, ChatEvent::TurnEnded(TurnEnd::Completed));
        h.run();
        let reply = chat_turns(&h)
            .last()
            .unwrap()
            .items
            .iter()
            .find_map(|i| if let crate::chat_panel::Item::Text { text, .. } = i { Some(text.as_str()) } else { None });
        assert_eq!((chat_turns(&h).last().unwrap().question.as_str(), reply), ("Second", Some("its own reply")));
    }
}

#[test]
fn a_question_on_its_way_when_a_version_is_entered_starts_no_turn() {
    use crate::chat::{ChatEvent, FailureKind, TurnEnd};
    use crate::chat_panel::{Chip, Step, TurnState};
    use std::sync::atomic::Ordering::SeqCst;
    for case in ["Creating", "Asking", "Rerunning", "Keeping"] {
        let (mut h, rig, host, earlier) = chat_and_a_version(ThemeKind::Light);
        if case != "Creating" {
            ask_in_chat(&mut h, "Before");
            let end = if case == "Rerunning" { failed_turn(FailureKind::Other) } else { ChatEvent::TurnEnded(TurnEnd::Completed) };
            chat_event(&mut h, &rig, end);
        }
        if case == "Keeping" {
            h.state_mut().chat_panel.chat.as_mut().unwrap().removed.insert(Chip::Diagram);
        }
        rig.store.hold.store(true, SeqCst);
        if case == "Rerunning" {
            crate::chat_panel::retry(h.state_mut(), None);
        } else {
            ask_in_chat(&mut h, "Just before");
        }
        let waiting = match h.state().chat_panel.chat.as_ref().unwrap().step {
            Step::Creating(..) => "Creating",
            Step::Asking(..) => "Asking",
            Step::Rerunning(..) => "Rerunning",
            Step::Keeping(..) => "Keeping",
            Step::Idle => "Idle",
        };
        assert_eq!(waiting, case);
        let calls = (chat_calls(&rig).0, chat_calls(&rig).1);
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        assert_eq!(h.state().viewing(), None, "{case}: the version waits for the question");
        rig.store.release();
        h.run_steps(8);
        assert_eq!(h.state().viewing(), Some("c1"), "{case}");
        assert_eq!((chat_calls(&rig).0, chat_calls(&rig).1), calls, "{case}: nothing reached the agent");
        let id = h.state().chat_panel.chat.as_ref().unwrap().id;
        assert_eq!(chat_turns(&h).last().unwrap().state, TurnState::Stopped, "{case}");
        assert_eq!(rig.store.kept(id).unwrap().turns.last().unwrap().outcome, crate::chat_store::Outcome::Stopped, "{case}");
    }
}

#[test]
fn a_refused_change_shows_as_refused_on_the_turns_rows() {
    let (mut h, rig, host, earlier) = chat_and_a_version(ThemeKind::Light);
    ask_in_chat(&mut h, "First");
    chat_event(&mut h, &rig, crate::chat::ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
    start_viewing(&mut h, "c1");
    answer_read(&mut h, &host, Ok(earlier));
    let chat = h.state_mut().chat_panel.chat.as_mut().unwrap();
    chat.allow_changes = true;
    chat.turns.last_mut().unwrap().state = crate::chat_panel::TurnState::Running;
    let add = serde_json::json!({ "command": "sketch.package.add", "params": { "name": "x" } });
    refused_for_viewing(crate::chat_fixture::call(h.state_mut(), "engine.execute", add), "the turn's change");
    let rows = chat_turns(&h).last().unwrap().items.iter();
    let rows: Vec<_> = rows.filter_map(|i| if let crate::chat_panel::Item::Tool(t) = i { Some(t.status) } else { None }).collect();
    assert_eq!(rows, [crate::chat_store::ToolStatus::Refused]);
}

fn restore_under_way(h: &mut Harness<'static, Shell>, host: &SavingHost, rows: std::sync::Arc<archforge_mof::rows::Rows>) -> RestoreEnds {
    h.state_mut().restore_version("c1", "2026-11-08T14:02:11Z").unwrap();
    h.steps(3);
    answer_read(h, host, Ok(rows));
    host.restores.lock().unwrap().remove(0)
}

#[track_caller]
fn the_version_is_installed(h: &Harness<'static, Shell>) {
    assert!(!h.state().is_held());
    assert!(!schema_names(h).contains(&"shop".to_string()));
    let session = h.state().session.as_ref().unwrap();
    assert_eq!((session.undo_label(), session.is_dirty(), session.read_only()), (None, false, false), "undo starts fresh");
}

#[test]
fn a_finished_restore_installs_the_version_and_undo_starts_fresh() {
    use crate::replace::JobFailure;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host, earlier) = work_and_earlier();
        h.state_mut().state.theme = theme;
        let (answer, _reading) = restore_under_way(&mut h, &host, earlier);
        assert!(h.state().is_held(), "held while the job runs");
        let written = host.written.lock().unwrap().len();
        answer.send(Ok::<(), JobFailure>(())).unwrap();
        h.steps(4);
        the_version_is_installed(&h);
        assert_eq!(host.written.lock().unwrap().len(), written);
    }
}

#[test]
fn a_refused_restore_starts_nothing_and_keeps_the_version_in_view() {
    use crate::hold::HoldRefused::{Another, Gesture, NoProject};
    let (mut h, host) = saving_harness(None, None);
    assert_eq!(h.state_mut().restore_version("c1", "d"), Err(NoProject));
    assert!(host.reads.lock().unwrap().is_empty() && host.restores.lock().unwrap().is_empty());
    let (mut h, host, _) = work_and_earlier();
    h.state_mut().session.as_mut().unwrap().begin_interaction("sketch.package.add").unwrap();
    assert_eq!(h.state_mut().restore_version("c1", "d"), Err(Gesture));
    assert!(host.reads.lock().unwrap().is_empty() && host.restores.lock().unwrap().is_empty(), "a gesture under way stops it before the read");
    let (mut h, host, earlier) = work_and_earlier();
    start_viewing(&mut h, "c1");
    answer_read(&mut h, &host, Ok(earlier));
    h.state_mut().begin_hold().unwrap();
    assert_eq!(h.state_mut().restore_version("c2", "d"), Err(Another));
    assert_eq!(h.state().viewing(), Some("c1"));
    assert!(host.reads.lock().unwrap().is_empty() && host.restores.lock().unwrap().is_empty(), "no read and no job");
}

#[test]
fn a_failed_restore_from_a_version_in_view_leaves_the_work_as_it_was() {
    use crate::replace::JobFailure;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host, earlier) = work_and_earlier();
        h.state_mut().state.theme = theme;
        let s = h.state_mut().session.as_mut().unwrap();
        let shop = s.execute("sketch.package.add", &serde_json::json!({ "name": "till" })).unwrap().value["id"].clone();
        s.execute("view.select", &serde_json::json!({ "ids": [shop] })).unwrap();
        let selection = s.view().selection.clone();
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier.clone()));
        let (answer, _reading) = restore_under_way(&mut h, &host, earlier);
        assert_eq!(h.state().viewing(), None, "current work first");
        answer.send(Err(JobFailure::Failed("told".into()))).unwrap();
        h.run_steps(4);
        the_work_shows(&h);
        assert_eq!(h.state().save_error.as_deref(), Some("told"));
        let session = h.state().session.as_ref().unwrap();
        assert!(session.is_dirty(), "still unsaved");
        assert_eq!(session.view().selection, selection);
        assert!(session.undo_label().is_some(), "undo is as it was");
    }
}

#[test]
fn only_a_failure_that_saved_the_work_marks_it_saved() {
    use crate::replace::JobFailure;
    let failures: [(fn() -> JobFailure, bool); 2] = [(|| JobFailure::WorkSaved("told".into()), false), (|| JobFailure::Failed("told".into()), true)];
    for (failure, unsaved) in failures {
        let (mut h, host, earlier) = work_and_earlier();
        let (answer, _reading) = restore_under_way(&mut h, &host, earlier);
        answer.send(Err(failure())).unwrap();
        h.run_steps(4);
        the_work_shows(&h);
        assert_eq!((dirty(&h), h.state().save_error.as_deref()), (unsaved, Some("told")));
    }
}

#[test]
fn an_unclear_restore_installs_only_when_read_back_as_finished() {
    use crate::replace::JobFailure;
    let reads: [Option<Result<bool, String>>; 3] = [Some(Ok(true)), Some(Err("could not".into())), None];
    for read in reads {
        let (mut h, host, earlier) = work_and_earlier();
        let (answer, reading) = restore_under_way(&mut h, &host, earlier);
        answer.send(Err(JobFailure::Unclear)).unwrap();
        h.steps(2);
        let finished = read == Some(Ok(true));
        match read {
            Some(said) => reading.send(said).unwrap(),
            None => drop(reading),
        }
        h.steps(4);
        if finished {
            the_version_is_installed(&h);
        } else {
            assert!(h.state().is_held() && schema_names(&h).contains(&"shop".to_string()), "held, with the work");
        }
    }
}

fn switch_asked(h: &mut Harness<'static, Shell>, host: &SavingHost) -> SwitchEnds {
    h.state_mut().switch_branch("elsewhere".to_string()).unwrap();
    h.run_steps(4);
    assert!(h.state().is_held(), "held while the switch runs");
    host.switches.lock().unwrap().remove(0)
}

fn switch_checked(h: &mut Harness<'static, Shell>, ends: &SwitchEnds, rows: std::sync::Arc<archforge_mof::rows::Rows>) {
    ends.check.send(Ok(rows)).unwrap();
    h.steps(4);
}

fn in_both<A, B>(fixture: impl Fn() -> (Harness<'static, Shell>, A, B), test: impl Fn(Harness<'static, Shell>, A, B)) {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, a, b) = fixture();
        h.state_mut().state.theme = theme;
        test(h, a, b);
    }
}

fn switch_moved(h: &mut Harness<'static, Shell>, ends: &SwitchEnds) {
    ends.moved.0.send(Ok(())).unwrap();
    h.steps(8);
}

#[track_caller]
fn the_work_stays_saying(h: &Harness<'static, Shell>, why: &str) {
    assert_eq!(h.state().save_error.as_deref(), Some(why));
    assert!(!h.state().is_held() && schema_names(h).contains(&"shop".to_string()));
}

#[test]
fn a_finished_switch_installs_the_branch_and_undo_starts_fresh() {
    for unsaved in [false, true] {
        in_both(work_and_earlier, |mut h, host, earlier| {
            let ends = switch_asked(&mut h, &host);
            assert_eq!(ends.branch, "elsewhere");
            ends.unsaved.store(unsaved, std::sync::atomic::Ordering::SeqCst);
            switch_checked(&mut h, &ends, earlier);
            assert!(h.state().is_held() && schema_names(&h).contains(&"shop".to_string()), "not before the move");
            let written = host.written.lock().unwrap().len();
            switch_moved(&mut h, &ends);
            assert!(!h.state().is_held() && !schema_names(&h).contains(&"shop".to_string()));
            let session = h.state().session.as_ref().unwrap();
            assert_eq!((session.undo_label(), session.is_dirty(), session.read_only()), (None, unsaved, false));
            assert_eq!(host.written.lock().unwrap().len(), written, "what was read is what the branch holds");
        });
    }
}

#[test]
fn a_switch_a_restore_and_a_replace_tell_the_notations_the_history_was_replaced() {
    let replaced = |h: &Harness<'static, Shell>| h.state().notation_states.own::<SketchState>().unwrap().replaced;
    let (mut h, host, earlier) = work_and_earlier();
    let ends = switch_asked(&mut h, &host);
    switch_checked(&mut h, &ends, earlier);
    assert_eq!(replaced(&h), 0, "not before the move");
    switch_moved(&mut h, &ends);
    assert_eq!(replaced(&h), 1, "the branch switch");

    let (mut h, host, earlier) = work_and_earlier();
    let (answer, _reading) = restore_under_way(&mut h, &host, earlier);
    assert_eq!(replaced(&h), 0, "not before the job");
    answer.send(Ok(())).unwrap();
    h.steps(4);
    the_version_is_installed(&h);
    assert_eq!(replaced(&h), 1, "the restore");

    let (mut h, _, earlier) = work_and_earlier();
    let read = start_replacing(&mut h, None);
    assert_eq!(replaced(&h), 0, "not before the read");
    read.send(Ok(earlier)).unwrap();
    h.steps(4);
    assert!(!h.state().is_held() && !schema_names(&h).contains(&"shop".to_string()), "installed");
    assert_eq!(replaced(&h), 1, "the replace");
}

#[test]
fn closing_a_diagram_tab_tells_the_notations_which_tab_closed() {
    let (mut h, _, _) = work_and_earlier();
    let s = h.state_mut().session.as_mut().unwrap();
    let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
    let till = id(s.execute("sketch.package.add", &serde_json::json!({ "name": "till" })).unwrap().value).to_string();
    let [a, b] =
        ["A", "B"].map(|name| id(s.execute("diagram.add", &serde_json::json!({ "kind": SKETCH, "element": till, "name": name })).unwrap().value));
    for d in [a, b] {
        crate::canvas::open(h.state_mut(), d);
    }
    h.run_steps(2);
    click_id(&mut h, &format!("workspace.tabs.{a}.close"));
    assert_eq!(h.state().canvas.tabs, [b]);
    assert_eq!(h.state().notation_states.own::<SketchState>().unwrap().closed, [a]);
}

fn three_sketch_diagrams(theme: ThemeKind) -> (Harness<'static, Shell>, [archforge_mof::Uuid; 3]) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let s = h.state_mut().session.as_mut().unwrap();
    let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
    let pkg = id(s.execute("sketch.package.add", &serde_json::json!({ "name": "till" })).unwrap().value).to_string();
    let ds = ["A", "B", "C"].map(|name| {
        let d = id(s.execute("diagram.add", &serde_json::json!({ "kind": SKETCH, "element": pkg, "name": name })).unwrap().value);
        let c = id(s.execute("sketch.class.add", &serde_json::json!({ "package": pkg, "name": name })).unwrap().value);
        let p = serde_json::json!({ "diagram": d.to_string(), "element": c.to_string(), "x": 900, "y": 700, "width": 240, "height": 166 });
        s.execute("diagram.place", &p).unwrap();
        d
    });
    (h, ds)
}

fn view_of(h: &Harness<'static, Shell>) -> (Option<archforge_mof::Uuid>, (egui::Vec2, f32)) {
    let c = &h.state().canvas;
    (c.active, (c.pan, c.zoom))
}

#[test]
fn each_open_tab_comes_back_at_the_view_it_was_left_with() {
    in_both_appearances(|theme| {
        let (mut fresh, [.., c]) = three_sketch_diagrams(theme);
        crate::canvas::open(fresh.state_mut(), c);
        fresh.run();
        let fitted = view_of(&fresh).1;
        let (mut h, [a, b, c]) = three_sketch_diagrams(theme);
        let views = [(egui::vec2(-37.0, 52.0), 0.5), (egui::vec2(11.0, -7.0), 1.25), (egui::vec2(70.0, -20.0), 0.8)];
        for (d, view) in [(a, views[0]), (b, views[1])] {
            crate::canvas::open(h.state_mut(), d);
            h.run();
            (h.state_mut().canvas.pan, h.state_mut().canvas.zoom) = view;
            h.run();
        }
        click_id(&mut h, &format!("workspace.tabs.{a}"));
        assert_eq!(view_of(&h), (Some(a), views[0]), "{theme:?}: A as it was left, not at B's view");
        (h.state_mut().canvas.pan, h.state_mut().canvas.zoom) = views[2];
        h.run();
        for (d, view, step) in [(b, views[1], "B"), (a, views[2], "A again"), (b, views[1], "B again")] {
            click_id(&mut h, &format!("workspace.tabs.{d}"));
            assert_eq!(view_of(&h), (Some(d), view), "{theme:?}: {step} as it was last left");
        }
        crate::canvas::open(h.state_mut(), c);
        h.run();
        assert_eq!(view_of(&h), (Some(c), fitted), "{theme:?}: C, opened in a new tab, fitted");
    });
}

#[test]
fn a_tab_chosen_in_the_same_frame_inherits_no_view() {
    in_both_appearances(|theme| {
        let (mut fresh, [a, ..]) = three_sketch_diagrams(theme);
        crate::canvas::open(fresh.state_mut(), a);
        fresh.run();
        let fitted_a = view_of(&fresh).1;
        let (mut h, [a, b, c]) = three_sketch_diagrams(theme);
        let views = [(egui::vec2(-37.0, 52.0), 0.5), (egui::vec2(11.0, -7.0), 1.25)];
        for (d, view) in [(a, views[0]), (b, views[1])] {
            crate::canvas::open(h.state_mut(), d);
            h.run();
            (h.state_mut().canvas.pan, h.state_mut().canvas.zoom) = view;
            h.run();
        }
        crate::canvas::open(h.state_mut(), c);
        crate::canvas::open(h.state_mut(), a);
        h.run();
        assert_eq!(view_of(&h), (Some(a), views[0]), "{theme:?}: A's own view");
        let fitted_c = {
            let (mut fresh, [.., c]) = three_sketch_diagrams(theme);
            crate::canvas::open(fresh.state_mut(), c);
            fresh.run();
            view_of(&fresh).1
        };
        click_id(&mut h, &format!("workspace.tabs.{c}"));
        assert_eq!(view_of(&h), (Some(c), fitted_c), "{theme:?}: C fitted, not at B's view");
        click_id(&mut h, &format!("workspace.tabs.{a}.close"));
        click_id(&mut h, &format!("workspace.tabs.{b}"));
        crate::canvas::open(h.state_mut(), c);
        crate::canvas::open(h.state_mut(), a);
        h.run();
        assert_eq!(view_of(&h), (Some(a), views[0]), "{theme:?}: A reopened after a view never drawn, as last left");
        click_id(&mut h, &format!("workspace.tabs.{a}.close"));
        click_id(&mut h, &format!("workspace.tabs.{b}"));
        crate::canvas::open(h.state_mut(), a);
        h.run();
        assert_eq!(view_of(&h), (Some(a), fitted_a), "{theme:?}: A reopened after B drawn, a new tab, fitted");
    });
}

fn reopens_on(h: &mut Harness<'static, Shell>, host: &SavingHost, path: &std::path::Path) -> Option<String> {
    h.state_mut().close_tab_now(0);
    h.run_steps(2);
    host.closings.lock().unwrap().pop().expect("the closing").send(Ok(())).unwrap();
    h.run_steps(2);
    h.state_mut().open_path(path);
    host.opened_on.lock().unwrap().pop().expect("opened")
}

#[test]
fn a_finished_switch_is_remembered_and_its_notice_goes() {
    in_both(work_and_earlier, |mut h, host, earlier| {
        let path = h.state().project.as_ref().unwrap().path.clone();
        h.state_mut().project.as_mut().unwrap().notice = Some(crate::BranchNotice::Gone { name: "old".into() });
        let ends = switch_asked(&mut h, &host);
        switch_checked(&mut h, &ends, earlier.clone());
        assert_eq!(h.state().state.branch_of(&path), None, "not before the move");
        assert!(h.state().project.as_ref().unwrap().notice.is_some());
        switch_moved(&mut h, &ends);
        assert_eq!(h.state().state.branch_of(&path), Some("elsewhere"));
        assert_eq!(h.state().project.as_ref().unwrap().notice, None);
        h.state_mut().state.keep_branch(&path, Some("MAIN".to_string()));
        assert_eq!(h.state().state.branch_of(&path), None, "main is no name");
        h.state_mut().state.keep_branch(&path, Some("elsewhere".to_string()));
        assert_eq!(reopens_on(&mut h, &host, &path).as_deref(), Some("elsewhere"));
    });
}

#[test]
fn a_switch_that_did_not_arrive_is_not_remembered() {
    type Then = fn(&SwitchEnds);
    let ways: [Then; 3] = [
        |e| e.moved.0.send(Err(crate::replace::JobFailure::Failed("no".to_string()))).unwrap(),
        |e| {
            e.moved.0.send(Err(crate::replace::JobFailure::Unclear)).unwrap();
            e.moved.1.send(Ok(false)).unwrap();
        },
        |e| {
            e.moved.0.send(Err(crate::replace::JobFailure::Unclear)).unwrap();
            e.moved.1.send(Err("no".to_string())).unwrap();
        },
    ];
    for then in ways {
        in_both(work_and_earlier, |mut h, host, earlier| {
            let path = h.state().project.as_ref().unwrap().path.clone();
            h.state_mut().state.keep_branch(&path, Some("before".to_string()));
            h.state_mut().project.as_mut().unwrap().notice = Some(crate::BranchNotice::Gone { name: "old".into() });
            let ends = switch_asked(&mut h, &host);
            switch_checked(&mut h, &ends, earlier);
            then(&ends);
            h.run_steps(10);
            assert_eq!(h.state().state.branch_of(&path), Some("before"));
            assert!(h.state().project.as_ref().unwrap().notice.is_some());
            if !h.state().is_held() {
                assert_eq!(reopens_on(&mut h, &host, &path).as_deref(), Some("before"));
            }
        });
    }
}

#[test]
fn a_rename_is_remembered_only_for_the_branch_in_use() {
    in_both(work_and_earlier, |mut h, host, _| {
        let path = h.state().project.as_ref().unwrap().path.clone();
        h.state_mut().state.keep_branch(&path, Some("topic".to_string()));
        h.state_mut().branch_renamed(&path, "other", "new");
        assert_eq!(h.state().state.branch_of(&path), Some("topic"), "another branch");
        h.state_mut().branch_renamed(&path, "TOPIC", "renamed");
        assert_eq!(h.state().state.branch_of(&path), Some("renamed"));
        h.state_mut().branch_renamed(std::path::Path::new("/tmp/Other.archforge"), "renamed", "x");
        assert_eq!(reopens_on(&mut h, &host, &path).as_deref(), Some("renamed"), "another project");
    });
}

#[test]
fn a_request_from_before_any_change_of_session_is_refused_by_its_word() {
    type Rows = std::sync::Arc<archforge_mof::rows::Rows>;
    type Step = fn(&mut Harness<'static, Shell>, &SavingHost, Rows);
    let ready: Step = |_, _, _| {};
    let view: Step = |h, host, earlier| {
        start_viewing(h, "c1");
        answer_read(h, host, Ok(earlier));
    };
    let ways: [(&str, Step, Step); 5] = [
        ("viewing", ready, view),
        ("returning", view, |h, _, _| assert!(h.state_mut().back_to_current_work())),
        ("a branch change", ready, |h, host, earlier| {
            let ends = switch_asked(h, host);
            switch_checked(h, &ends, earlier);
            switch_moved(h, &ends);
        }),
        ("Restore", ready, |h, host, earlier| {
            restore_under_way(h, host, earlier).0.send(Ok(())).unwrap();
            h.steps(8);
        }),
        (
            "another tab",
            |h, _, _| {
                h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() })
            },
            |h, _, _| h.state_mut().activate(0),
        ),
    ];
    for (what, first, moving) in ways {
        in_both(work_and_earlier, |mut h, host, earlier| {
            first(&mut h, &host, earlier.clone());
            h.steps(3);
            let inspect = |h: &Harness<'static, Shell>| accepted(h, "document.inspect", serde_json::json!({}), false);
            let stale = inspect(&h);
            moving(&mut h, &host, earlier);
            h.steps(3);
            let refused = crate::control::answer_request(h.state_mut(), &stale).unwrap_err();
            assert!(refused.starts_with(&format!("{}: ", crate::control::CHANGED)), "{what}: {refused}");
            let fresh = inspect(&h);
            assert!(crate::control::answer_request(h.state_mut(), &fresh).is_ok(), "{what}");
        });
    }
}

#[test]
fn an_agent_is_told_the_branch_and_has_no_way_to_change_it() {
    in_both(work_and_earlier, |mut h, host, _| {
        *host.branch_now.lock().unwrap() = Some("topic".to_string());
        let inspected = |h: &mut Harness<'static, Shell>| crate::control::answer(h.state_mut(), "document.inspect", &serde_json::json!({})).unwrap();
        assert_eq!(inspected(&mut h)["branch"], "topic");
        *host.branch_now.lock().unwrap() = None;
        assert_eq!(inspected(&mut h)["branch"], serde_json::Value::Null);
        h.state_mut().session = None;
        assert_eq!(inspected(&mut h).get("branch"), Some(&serde_json::Value::Null), "the field is there with nothing open");
        assert!(crate::control::METHODS.iter().all(|(m, _)| !m.contains("branch")));
    });
}

#[test]
fn a_switch_asks_for_its_check_only_after_the_latest_rows_have_gone_over() {
    in_both(work_and_earlier, |mut h, host, _| {
        h.state_mut().save();
        h.state_mut().switch_branch("elsewhere".to_string()).unwrap();
        h.run_steps(4);
        assert!(host.switches.lock().unwrap().is_empty(), "the save has not answered");
        host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
        h.run_steps(6);
        assert_eq!(host.switches.lock().unwrap().len(), 1);
        assert_eq!(host.written.lock().unwrap().last().unwrap().1, *rows_now(&h), "the latest rows went first");
    });
}

#[test]
fn a_failed_check_says_why_and_the_work_stays() {
    in_both(work_and_earlier, |mut h, host, _| {
        host.switch_refused.lock().unwrap().replace("Another switch".to_string());
        h.state_mut().switch_branch("elsewhere".to_string()).unwrap();
        h.run_steps(4);
        the_work_stays_saying(&h, "Another switch");
        let ends = switch_asked(&mut h, &host);
        ends.check.send(Err("The reason".to_string().into())).unwrap();
        h.run_steps(4);
        the_work_stays_saying(&h, "The reason");
        drop(switch_asked(&mut h, &host));
        h.run_steps(4);
        the_work_stays_saying(&h, "The switch did not finish, so the project stayed on its branch.");
        h.state_mut().begin_replacement(std::sync::mpsc::channel().1, None).unwrap();
        h.run_steps(4);
        the_work_stays_saying(&h, "The reading stopped without an answer, so nothing was changed.");
    });
}

#[test]
fn a_move_with_no_clear_answer_is_read_back() {
    let told: [(Result<bool, String>, fn(&Harness<'static, Shell>)); 3] = [
        (Ok(true), the_version_is_installed),
        (Ok(false), |h| the_work_stays_saying(h, "The switch did not finish, so the project stayed on its branch.")),
        (Err("no".to_string()), |h| {
            assert!(h.state().is_held() && h.state().save_error.as_deref().is_some_and(|w| w.starts_with("Archforge could not tell")))
        }),
    ];
    for (answer, then) in told {
        in_both(work_and_earlier, |mut h, host, earlier| {
            let ends = switch_asked(&mut h, &host);
            switch_checked(&mut h, &ends, earlier);
            ends.moved.0.send(Err(crate::replace::JobFailure::Unclear)).unwrap();
            h.steps(3);
            ends.moved.1.send(answer.clone()).unwrap();
            h.steps(6);
            then(&h);
        });
    }
}

#[test]
fn a_switch_from_every_starting_point() {
    use crate::hold::HoldRefused::{Another, NoProject};
    assert_eq!(Shell::new(Services::default(), NOTATIONS, &SCREENS).switch_branch("x".to_string()), Err(NoProject), "this part draws nothing");
    in_both(work_and_earlier, |mut h, host, earlier| {
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        assert_eq!(h.state().viewing(), Some("c1"));
        h.state_mut().begin_hold().unwrap();
        assert_eq!((h.state_mut().switch_branch("x".to_string()), h.state().viewing()), (Err(Another), Some("c1")));
        assert!(host.switches.lock().unwrap().is_empty());
        h.state_mut().end_hold();
        let _ends = switch_asked(&mut h, &host);
        assert_eq!(h.state().viewing(), None, "current work first");
        assert!(schema_names(&h).contains(&"shop".to_string()));
    });
}

#[test]
fn closing_or_quitting_during_a_switch_waits_for_it() {
    let routes: [fn(&mut Shell); 2] = [|s| s.close_tab(0), Shell::request_quit];
    for (n, route) in routes.into_iter().enumerate() {
        for during_check in [true, false] {
            in_both(work_and_earlier, |mut h, host, earlier| {
                let ends = switch_asked(&mut h, &host);
                if !during_check {
                    switch_checked(&mut h, &ends, earlier.clone());
                }
                route(h.state_mut());
                h.run_steps(3);
                assert!(!h.state().quit_confirmed() && host.closings.lock().unwrap().is_empty() && h.state().is_held(), "it waits");
                if during_check {
                    switch_checked(&mut h, &ends, earlier);
                }
                switch_moved(&mut h, &ends);
                assert!(if n == 0 { !host.closings.lock().unwrap().is_empty() } else { h.state().quit_confirmed() }, "then goes ahead");
            });
        }
    }
}

#[test]
fn a_switch_lets_the_conversation_go_only_once_it_has_finished() {
    use crate::chat::{ChatEvent, TurnEnd};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig, host, earlier) = chat_and_a_version(theme);
        ask_in_chat(&mut h, "First");
        chat_event(&mut h, &rig, ChatEvent::TurnEnded(TurnEnd::Completed));
        let old = h.state().chat_panel.chat.as_ref().unwrap().id;
        h.state_mut().chat_panel.draft = "Still typing".into();
        h.state_mut().chat_panel.load_error = Some("old".into());
        let ends = switch_asked(&mut h, &host);
        ends.check.send(Err("The reason".to_string().into())).unwrap();
        h.run_steps(4);
        assert_eq!(h.state().chat_panel.chat.as_ref().unwrap().id, old, "{theme:?}: the switch failed");
        let ended = chat_calls(&rig).3;
        let ends = switch_asked(&mut h, &host);
        switch_checked(&mut h, &ends, earlier);
        switch_moved(&mut h, &ends);
        assert_eq!(chat_calls(&rig).3, ended + 1, "{theme:?}: its program ended");
        let panel = &h.state().chat_panel;
        assert!(panel.chat.as_ref().is_none_or(|c| c.id != old && c.turns.is_empty()), "{theme:?}: a new conversation");
        assert_eq!((panel.draft.as_str(), panel.load_error.as_deref()), ("Still typing", None));
        assert_eq!(h.state().save_error, None, "{theme:?}: the failed switch's reason went with it");
    }
}

#[test]
fn a_switch_settles_the_toasts_of_deleted_conversations() {
    in_both(
        || chat_history(ThemeKind::Light),
        |mut h, _rig, chats| {
            let host = std::sync::Arc::new(SavingHost::default());
            h.state_mut().services.projects = Some(host.clone());
            crate::chat_delete::ask(h.state_mut(), chats[2], 2);
            crate::chat_delete::confirm(h.state_mut());
            h.run_steps(4);
            assert_eq!(h.state().chats.deletions.len(), 1, "its toast shows");
            let rows = rows_now(&h);
            let ends = switch_asked(&mut h, &host);
            switch_checked(&mut h, &ends, rows);
            switch_moved(&mut h, &ends);
            assert!(h.state().chats.deletions.is_empty());
        },
    );
}

#[test]
fn closing_or_quitting_during_a_restore_waits_for_it() {
    use crate::replace::JobFailure;
    let routes: [fn(&mut Shell); 2] = [|s| s.close_tab(0), Shell::request_quit];
    for (n, route) in routes.into_iter().enumerate() {
        let (mut h, host, earlier) = work_and_earlier();
        let (answer, _reading) = restore_under_way(&mut h, &host, earlier);
        route(h.state_mut());
        h.steps(3);
        assert!(!h.state().quit_confirmed() && host.closings.lock().unwrap().is_empty() && h.state().is_held(), "it waits");
        answer.send(Ok::<(), JobFailure>(())).unwrap();
        h.steps(6);
        assert!(if n == 0 { !host.closings.lock().unwrap().is_empty() } else { h.state().quit_confirmed() }, "then goes ahead");
    }
}

#[test]
fn a_repair_made_while_building_is_unsaved_and_written_but_row_order_is_not_one() {
    use crate::replace::JobFailure;
    for reordered in [false, true] {
        let (mut h, host, _) = work_and_earlier();
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let shop = id(s.execute("sketch.package.add", &serde_json::json!({ "name": "till" })).unwrap().value);
        let table = id(s.execute("sketch.class.add", &serde_json::json!({ "package": shop, "name": "customer" })).unwrap().value);
        s.execute("sketch.attribute.add", &serde_json::json!({ "class": table, "name": "id" })).unwrap();
        s.execute("sketch.attribute.add", &serde_json::json!({ "class": table, "name": "code" })).unwrap();
        if !reordered {
            let diagram = id(s.execute("diagram.add", &serde_json::json!({ "kind": SKETCH, "element": shop, "name": "Shop" })).unwrap().value);
            s.execute("diagram.place", &serde_json::json!({ "diagram": diagram, "element": table, "x": 0, "y": 0, "width": 240, "height": 20 }))
                .unwrap();
        }
        let mut rows = (*rows_now(&h)).clone();
        if reordered {
            rows.tables.iter_mut().for_each(|t| t.reverse());
            rows.junctions.iter_mut().for_each(|j| j.reverse());
            assert!(rows.junctions.iter().any(|j| j.len() > 1), "a list to read in another order");
        }
        h.steps(2);
        let (answer, _reading) = restore_under_way(&mut h, &host, std::sync::Arc::new(rows));
        let written = host.written.lock().unwrap().len();
        answer.send(Ok::<(), JobFailure>(())).unwrap();
        h.steps(5);
        assert_eq!((dirty(&h), host.written.lock().unwrap().len()), (!reordered, written + usize::from(!reordered)));
    }
}

#[test]
fn a_restore_or_a_switch_builds_no_rows_on_the_frame() {
    use crate::replace::JobFailure;
    in_both(work_and_earlier, |mut h, host, earlier| {
        h.steps(2);
        let built = archforge_mof::rows::built_here();
        let (answer, _reading) = restore_under_way(&mut h, &host, earlier);
        answer.send(Ok::<(), JobFailure>(())).unwrap();
        h.steps(5);
        the_version_is_installed(&h);
        assert_eq!(archforge_mof::rows::built_here(), built, "no rows were built on the frame for a restore");
    });
    in_both(work_and_earlier, |mut h, host, earlier| {
        h.steps(2);
        let built = archforge_mof::rows::built_here();
        let ends = switch_asked(&mut h, &host);
        switch_checked(&mut h, &ends, earlier);
        switch_moved(&mut h, &ends);
        the_version_is_installed(&h);
        assert_eq!(archforge_mof::rows::built_here(), built, "no rows were built on the frame for a switch");
    });
}

#[test]
fn a_comparison_that_ends_without_an_answer_counts_as_a_repair() {
    use crate::replace::JobFailure;
    in_both(work_and_earlier, |mut h, host, earlier| {
        h.run_steps(2);
        crate::replace::COMPARED.with(|c| *c.borrow_mut() = Some(std::sync::mpsc::channel().1));
        let (answer, _reading) = restore_under_way(&mut h, &host, earlier);
        let written = host.written.lock().unwrap().len();
        answer.send(Ok::<(), JobFailure>(())).unwrap();
        h.steps(5);
        assert!(!h.state().is_held() && dirty(&h), "installed, unsaved");
        assert_eq!(host.written.lock().unwrap().len(), written + 1, "its rows are written again");
    });
}

#[test]
fn a_comparison_past_its_limit_counts_as_a_repair() {
    use crate::replace::{COMPARE_LIMIT, JobFailure};
    use std::sync::atomic::Ordering::Relaxed;
    in_both(work_and_earlier, |mut h, host, earlier| {
        let now = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1_000));
        let clock = now.clone();
        h.state_mut().services.clock = Some(std::sync::Arc::new(move || crate::chat_words::Clock { now: clock.load(Relaxed), offset: None }));
        h.run_steps(2);
        let (_silent, answer_of_comparison) = std::sync::mpsc::channel();
        crate::replace::COMPARED.with(|c| *c.borrow_mut() = Some(answer_of_comparison));
        let (answer, _reading) = restore_under_way(&mut h, &host, earlier);
        now.fetch_add(COMPARE_LIMIT - 1, Relaxed);
        answer.send(Ok::<(), JobFailure>(())).unwrap();
        h.run_steps(5);
        assert!(h.state().is_held(), "waiting for the comparison");
        let written = host.written.lock().unwrap().len();
        now.fetch_add(1, Relaxed);
        h.run_steps(3);
        assert!(!h.state().is_held() && dirty(&h), "installed, unsaved");
        assert_eq!(host.written.lock().unwrap().len(), written + 1, "its rows are written again");
    });
}

#[test]
fn a_chat_write_after_a_long_comparison_gets_its_whole_settle_time() {
    use crate::hold::CHAT_SETTLE_LIMIT;
    use std::sync::atomic::Ordering::{Relaxed, SeqCst};
    in_both(
        || chat_history(ThemeKind::Light),
        |mut h, rig, chats| {
            h.state_mut().services.projects = Some(std::sync::Arc::new(SavingHost::default()));
            h.run_steps(2);
            let rows = rows_now(&h);
            let (comparison, answer_of_comparison) = std::sync::mpsc::channel();
            crate::replace::COMPARED.with(|c| *c.borrow_mut() = Some(answer_of_comparison));
            let read = start_replacing(&mut h, None);
            read.send(Ok(rows)).unwrap();
            h.run_steps(3);
            rig.now.fetch_add(crate::replace::COMPARE_LIMIT - 1, Relaxed);
            h.run_steps(2);
            assert!(h.state().is_held(), "the comparison holds it");
            rig.store.hold.store(true, SeqCst);
            crate::chat_delete::ask(h.state_mut(), chats[2], 2);
            crate::chat_delete::confirm(h.state_mut());
            comparison.send(false).unwrap();
            h.run_steps(3);
            rig.now.fetch_add(CHAT_SETTLE_LIMIT - 1, Relaxed);
            h.run_steps(3);
            assert!(h.state().is_held() && h.state().save_error.is_none(), "Chat still has time: {:?}", h.state().save_error);
            rig.store.release();
            h.run_steps(4);
            assert!(!h.state().is_held() && h.state().save_error.is_none(), "then it goes on");
        },
    );
}

#[test]
fn a_version_is_not_read_over_another_hold_or_without_a_project() {
    let (mut h, host) = saving_harness(None, None);
    assert!(matches!(h.state_mut().view_version("c1"), Err(crate::hold::HoldRefused::NoProject)));
    let (mut h2, host2, earlier) = work_and_earlier();
    h2.state_mut().begin_hold().unwrap();
    assert!(matches!(h2.state_mut().view_version("c1"), Err(crate::hold::HoldRefused::Another)));
    h2.state_mut().end_hold();
    h2.run_steps(2);
    assert!(host.reads.lock().unwrap().is_empty() && host2.reads.lock().unwrap().is_empty());
    start_viewing(&mut h2, "c1");
    answer_read(&mut h2, &host2, Ok(earlier));
    assert!(matches!(h2.state_mut().view_version("c2"), Err(crate::hold::HoldRefused::Another)));
    assert!(host2.reads.lock().unwrap().is_empty());
}

#[test]
fn a_replacement_waits_for_a_save_then_takes_the_sessions_place() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    add_schema(&mut h, "shop");
    let saved_rows = rows_now(&h);
    add_schema(&mut h, "billing");
    h.state_mut().save();
    let generation = h.state().session_generation();
    let read = start_replacing(&mut h, None);
    let handed = host.written.lock().unwrap().len();
    read.send(Ok(saved_rows)).unwrap();
    h.steps(3);
    assert!(h.state().is_held() && schema_names(&h).len() == 2, "the save has not answered: {:?}", schema_names(&h));
    host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
    h.steps(4);
    assert!(!h.state().is_held());
    assert_eq!(schema_names(&h), ["shop"]);
    assert!(!h.state().session.as_ref().unwrap().can_undo(), "undo starts fresh");
    assert!(h.state().session_generation() > generation, "requests sent before it are refused");
    assert_eq!(host.written.lock().unwrap().len(), handed, "what was read is not written back");
}

#[test]
fn a_replacement_that_cannot_be_read_or_built_runs_no_job() {
    for answer in [Some(Err("the commit is gone".to_string().into())), Some(Ok(std::sync::Arc::new(archforge_mof::rows::Rows::default()))), None] {
        let (mut h, _) = saving_harness(Some(commerce()), None);
        add_schema(&mut h, "shop");
        let (job, started, ..) = test_job();
        let read = start_replacing(&mut h, Some(job));
        match answer {
            Some(a) => read.send(a).unwrap(),
            None => drop(read),
        }
        h.run_steps(3);
        assert!(!h.state().is_held() && !started.load(std::sync::atomic::Ordering::SeqCst), "no job ran");
        assert_eq!(schema_names(&h), ["shop"]);
        assert!(h.state().save_error.is_some(), "it says why");
    }
}

#[test]
fn a_replacement_stops_a_running_turn_and_is_refused_when_chat_does_not_settle() {
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    ask_in_chat(&mut h, "A long question");
    let _read = start_replacing(&mut h, None);
    assert_eq!(chat_calls(&rig).2, 1, "the turn was asked to stop");
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    rig.store.hold.store(true, std::sync::atomic::Ordering::SeqCst);
    ask_in_chat(&mut h, "A question its project never answers");
    let _read = start_replacing(&mut h, None);
    rig.now.fetch_add(crate::hold::CHAT_SETTLE_LIMIT, std::sync::atomic::Ordering::Relaxed);
    h.run_steps(3);
    assert!(!h.state().is_held());
    assert_eq!(h.state().save_error.as_deref(), Some("Chat did not finish in time, so nothing was changed."));
}

#[test]
fn a_replacement_stops_when_the_latest_rows_cannot_be_handed_over() {
    let (mut h, _) = saving_harness(Some(commerce()), None);
    add_schema(&mut h, "shop");
    h.state_mut().services.projects = None;
    h.state_mut().session.as_mut().unwrap().execute("sketch.package.add", &serde_json::json!({ "name": "billing" })).unwrap();
    let (job, started, ..) = test_job();
    let _read = start_replacing(&mut h, Some(job));
    assert!(!h.state().is_held() && !started.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(schema_names(&h).len(), 2, "the session is as it was");
}

#[test]
fn a_job_runs_after_the_build_and_decides_by_its_answer() {
    use crate::replace::JobFailure::Failed;
    use std::sync::atomic::Ordering::SeqCst;
    let (mut h, _) = saving_harness(Some(commerce()), None);
    let empty = rows_now(&h);
    add_schema(&mut h, "shop");
    let (job, started, answer, _) = test_job();
    let read = start_replacing(&mut h, Some(job));
    assert!(!started.load(SeqCst), "nothing is written before the replacement is built");
    read.send(Ok(empty.clone())).unwrap();
    h.steps(3);
    assert!(started.load(SeqCst) && h.state().is_held() && schema_names(&h) == ["shop"]);
    answer.send(Ok(())).unwrap();
    h.steps(3);
    assert!(!h.state().is_held() && schema_names(&h).is_empty(), "{:?}", schema_names(&h));
    add_schema(&mut h, "shop");
    let (job, _, answer, _reading) = test_job();
    let read = start_replacing(&mut h, Some(job));
    read.send(Ok(empty)).unwrap();
    h.steps(3);
    answer.send(Err(Failed("the disk is full".into()))).unwrap();
    h.steps(3);
    assert!(!h.state().is_held() && schema_names(&h) == ["shop"]);
    assert_eq!(h.state().save_error.as_deref(), Some("the disk is full"));
}

#[test]
fn a_lost_reply_is_read_back_and_that_decides() {
    for finished in [true, false] {
        let (mut h, _) = saving_harness(Some(commerce()), None);
        let empty = rows_now(&h);
        add_schema(&mut h, "shop");
        let (job, _, answer, reading) = test_job();
        let read = start_replacing(&mut h, Some(job));
        read.send(Ok(empty)).unwrap();
        h.steps(3);
        drop(answer);
        h.steps(3);
        assert!(h.state().is_held(), "waiting for the reading back");
        reading.send(Ok(finished)).unwrap();
        h.steps(3);
        assert!(!h.state().is_held());
        assert_eq!(schema_names(&h).is_empty(), finished, "finished {finished}");
    }
}

#[test]
fn an_outcome_that_cannot_be_read_stays_held_until_the_project_is_closed() {
    use crate::close_ask::Ask;
    let (mut h, host) = saving_harness(Some(commerce()), None);
    held_until_closed(&mut h, "shop", |_| {});
    let written = host.written.lock().unwrap().len();
    let held = |h: &Harness<'static, Shell>| h.state().is_held() && schema_names(h) == ["shop"];
    assert!(held(&h) && h.state().save_error.as_deref().is_some_and(|e| e.contains("could not tell")), "{:?}", h.state().save_error);
    h.state_mut().request_quit();
    h.run_steps(3);
    assert!(matches!(h.state().ask, Some(Ask::CannotWrite { .. })) && !h.state().quit_confirmed());
    let at = rect_of(&h, "close-ask.keep").center();
    click(&mut h, at);
    h.run_steps(3);
    assert!(held(&h) && h.state().ask.is_none());
    h.state_mut().close_tab(0);
    assert!(matches!(h.state().ask, Some(Ask::CannotWrite { .. })));
    h.state_mut().ask = None;
    h.state_mut().discard_tab(0, false);
    h.run_steps(2);
    assert!(!h.state().is_held());
    assert_eq!(host.unwritten.lock().unwrap().len(), 1);
    assert!(host.discarded.lock().unwrap().is_empty(), "nothing was put back");
    assert_eq!(host.written.lock().unwrap().len(), written, "nothing was written back");
    host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
    h.run_steps(3);
    assert!(!h.state().quit_confirmed() && !h.state().quitting(), "the quit was forgotten");
}

#[test]
fn a_hold_until_closed_lets_only_closing_without_writing_end_it() {
    use std::sync::atomic::Ordering::Relaxed;
    let (mut h, rig_host) = saving_harness(Some(commerce()), None);
    let empty = rows_now(&h);
    add_schema(&mut h, "shop");
    let now = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1_000));
    let clock = now.clone();
    h.state_mut().services.clock = Some(std::sync::Arc::new(move || crate::chat_words::Clock { now: clock.load(Relaxed), offset: None }));
    let (mut job, _, answer, _reading) = test_job();
    let (slow, read_back) = (now.clone(), job.read_back);
    job.read_back = Box::new(move || {
        slow.fetch_add(crate::replace::READ_BACK_LIMIT - 1, Relaxed);
        read_back()
    });
    let read = start_replacing(&mut h, Some(job));
    read.send(Ok(empty)).unwrap();
    h.run_steps(3);
    drop(answer);
    h.run_steps(3);
    assert!(h.state().save_error.is_none(), "still reading back");
    now.fetch_add(1, Relaxed);
    h.run_steps(3);
    assert!(h.state().save_error.as_deref().is_some_and(|e| e.contains("could not tell")), "{:?}", h.state().save_error);
    h.state_mut().discard_tab(0, true);
    assert!(rig_host.discarded.lock().unwrap().is_empty() && h.state().is_held(), "Don't save puts nothing back");
    h.state_mut().request_quit();
    h.run_steps(3);
    h.state_mut().ask = None;
    h.state_mut().discard_tab(0, false);
    rig_host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
    h.run_steps(4);
    assert!(h.state().quit_confirmed(), "the quit follows the closing");
}

#[test]
fn a_closing_refused_keeps_the_hold_until_the_project_really_closes() {
    use crate::close_ask::Ask;
    let (mut h, host) = saving_harness(Some(commerce()), None);
    held_until_closed(&mut h, "shop", |_| {});
    let written = host.written.lock().unwrap().len();
    let close = |h: &mut Harness<'static, Shell>| {
        h.state_mut().ask = None;
        h.state_mut().discard_tab(0, false);
        h.run_steps(2);
    };
    h.state_mut().request_quit();
    h.run_steps(2);
    close(&mut h);
    assert_eq!(h.state_mut().begin_hold(), Err(crate::hold::HoldRefused::Another), "its closing is not over yet");
    host.closings.lock().unwrap().pop().unwrap().send(Err("the disk is full".into())).unwrap();
    h.run_steps(3);
    assert!(h.state().is_held() && h.state().session.as_ref().unwrap().read_only() && !h.state().can_save());
    assert_eq!(h.state().active, Some(0), "it shows again");
    assert_eq!(host.written.lock().unwrap().len(), written, "and nothing was written");
    h.state_mut().close_tab(0);
    assert!(matches!(&h.state().ask, Some(Ask::CannotWrite { why, .. }) if why == "the disk is full"), "{:?}", h.state().ask);
    close(&mut h);
    drop(host.closings.lock().unwrap().pop());
    h.run_steps(3);
    assert!(h.state().is_held() && h.state().session.as_ref().unwrap().read_only());
    close(&mut h);
    host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
    h.run_steps(3);
    assert!(!h.state().is_held() && h.state().tabs.is_empty() && !h.state().holding.pending(), "only a real closing ends it");
    assert!(!h.state().quit_confirmed(), "the quit went with the refusal");
}

#[test]
fn a_hold_until_closed_ends_when_there_is_no_host_to_ask() {
    let (mut h, _) = saving_harness(Some(commerce()), None);
    held_until_closed(&mut h, "shop", |_| {});
    h.state_mut().services.projects = None;
    h.state_mut().discard_tab(0, false);
    h.run_steps(2);
    assert!(h.state().tabs.is_empty() && !h.state().is_held() && !h.state().holding.pending());
}

#[test]
fn another_projects_closing_refused_does_not_bring_the_hold_back() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
    h.run_steps(3);
    h.state_mut().close_tab(0);
    h.run_steps(2);
    held_until_closed(&mut h, "billing", |_| {});
    let closing = h.state().tabs.iter().position(|t| t.path.ends_with("Library.archforge")).unwrap();
    h.state_mut().discard_tab(closing, false);
    h.run_steps(2);
    assert_eq!(h.state_mut().begin_hold(), Err(crate::hold::HoldRefused::Another), "its closing is not over yet");
    let first = host.closings.lock().unwrap().remove(0);
    first.send(Err("the disk is full".into())).unwrap();
    h.run_steps(3);
    assert!(!h.state().is_held(), "the project refused was not the one held");
}

#[test]
fn a_quit_during_a_held_projects_closing_waits_and_goes_with_a_refusal() {
    for refused in [true, false] {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        held_until_closed(&mut h, "shop", |_| {});
        h.state_mut().session.as_mut().unwrap().mark_saved().unwrap();
        h.state_mut().discard_tab(0, false);
        h.state_mut().request_quit();
        h.run_steps(3);
        assert!(!h.state().quit_confirmed(), "it waits for the closing");
        let answer = if refused { Err("the disk is full".to_string()) } else { Ok(()) };
        host.closings.lock().unwrap().pop().unwrap().send(answer).unwrap();
        h.run_steps(4);
        assert_eq!((h.state().quit_confirmed(), h.state().is_held()), (!refused, refused));
    }
}

#[test]
fn another_project_closing_does_not_end_the_hold() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
    h.run_steps(3);
    h.state_mut().close_tab(0);
    h.run_steps(2);
    held_until_closed(&mut h, "billing", |_| {});
    host.closings.lock().unwrap().remove(0).send(Ok(())).unwrap();
    h.run_steps(3);
    assert!(h.state().is_held() && h.state().tabs.len() == 1);
}

#[test]
fn a_close_that_waited_behind_a_hold_until_closed_asks_again() {
    use crate::close_ask::Ask;
    let (mut h, host) = saving_harness(Some(commerce()), None);
    h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
    h.run_steps(3);
    held_until_closed(&mut h, "billing", |s| s.close_tab(0));
    h.state_mut().discard_tab(1, false);
    h.run_steps(3);
    assert!(h.state().ask.is_none(), "what waited waits for the closing's answer");
    host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
    h.run_steps(3);
    assert!(!h.state().is_held());
    assert!(matches!(&h.state().ask, Some(Ask::HoldFailed { path, .. }) if path.ends_with("Commerce platform.archforge")), "{:?}", h.state().ask);
    assert!(host.closed.lock().unwrap().is_empty());
}

#[test]
fn keep_open_forgets_a_waiting_quit_only_when_held_until_closed() {
    let (mut h, _) = saving_harness(Some(commerce()), None);
    add_schema(&mut h, "shop");
    h.state_mut().begin_hold().unwrap();
    h.state_mut().request_quit();
    h.run_steps(2);
    h.state_mut().ask = asked_unsaved(COMMERCE);
    h.run_steps(2);
    let at = rect_of(&h, "close-ask.cancel").center();
    click(&mut h, at);
    assert_eq!(h.state().ask, None);
    h.state_mut().end_hold();
    h.run_steps(3);
    assert_eq!(h.state().ask, asked_unsaved(COMMERCE), "the quit that waited still runs");
}

#[test]
fn a_chat_write_started_after_settling_holds_the_replacement_back() {
    use std::sync::atomic::Ordering::{Relaxed, SeqCst};
    let deleting = |wrote_first: bool, release: bool| {
        let (mut h, rig, chats) = chat_history(ThemeKind::Light);
        h.state_mut().services.projects = Some(std::sync::Arc::new(SavingHost::default()));
        h.steps(2);
        let rows = rows_now(&h);
        let (job, started, answer, _reading) = test_job();
        let read = start_replacing(&mut h, Some(job));
        if wrote_first {
            read.send(Ok(rows.clone())).unwrap();
            h.steps(3);
        }
        rig.store.hold.store(true, SeqCst);
        crate::chat_delete::ask(h.state_mut(), chats[2], 2);
        crate::chat_delete::confirm(h.state_mut());
        h.steps(2);
        if wrote_first {
            answer.send(Ok(())).unwrap();
        } else {
            read.send(Ok(rows)).unwrap();
        }
        h.steps(3);
        assert_eq!(started.load(SeqCst), wrote_first, "no job starts while Chat is writing");
        let generation = h.state().session_generation();
        assert!(h.state().is_held());
        if release {
            rig.store.release();
            h.steps(3);
            if !wrote_first {
                assert!(started.load(SeqCst));
                answer.send(Ok(())).unwrap();
                h.steps(3);
            }
            assert!(!h.state().is_held() && h.state().session_generation() > generation, "then it goes on");
        } else {
            rig.now.fetch_add(crate::hold::CHAT_SETTLE_LIMIT, Relaxed);
            h.steps(3);
        }
        h
    };
    deleting(false, true);
    deleting(true, true);
    assert!(!deleting(false, false).state().is_held(), "before anything was written the operation just stops");
    let h = deleting(true, false);
    assert!(h.state().is_held() && h.state().save_error.as_deref().is_some_and(|e| e.contains("could not tell")), "written, so it cannot just stop");
}

#[test]
fn open_project_asks_the_picker_and_the_host_and_shows_the_model_it_read() {
    let rows = {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        add_schema(&mut h, "shop");
        host.written.lock().unwrap().pop().unwrap().1
    };
    let (mut h, host) = saving_harness(None, Some("/Users/robin/Documents/Archforge/Shop.archforge"));
    let at = rect_of(&h, "home.start.open-project").center();
    click(&mut h, at);
    h.run_steps(2);
    let (path, tx) = host.opens.lock().unwrap().pop().expect("the host was asked to open");
    assert_eq!(path, std::path::PathBuf::from("/Users/robin/Documents/Archforge/Shop.archforge"));
    let opened = crate::Opened { name: "Shop".into(), path, model: Some(std::sync::Arc::new(rows)), unsaved: true, notice: None };
    tx.send(Ok(opened)).unwrap();
    h.run_steps(4);
    let shell = h.state();
    assert_eq!(shell.title(), "• Shop — Archforge", "opened with unsaved changes: the title marks them");
    assert_eq!(shell.state.recent.first().map(|r| r.name.as_str()), Some("Shop"));
    let session = shell.session.as_ref().expect("the model read opens");
    assert!(session.doc().alive().any(|o| archforge_core::name_of(session.doc(), o) == "shop"));
    assert!(session.is_dirty());
    assert!(host.written.lock().unwrap().is_empty());
}

#[test]
fn a_project_that_never_held_a_model_opens_with_a_fresh_one() {
    let empty = crate::Opened { model: Some(std::sync::Arc::new(archforge_mof::rows::Rows::default())), ..commerce() };
    let (mut h, host) = saving_harness(Some(empty), None);
    assert!(h.state().session_error.is_none(), "{:?}", h.state().session_error);
    assert!(h.state().session.is_some());
    assert_eq!(host.written.lock().unwrap().len(), 1);
    add_schema(&mut h, "shop");
    assert_eq!(host.written.lock().unwrap().len(), 2);
}

#[test]
fn a_failed_opening_says_why_on_home_and_a_cancelled_picker_opens_nothing() {
    let (mut h, host) = saving_harness(None, None);
    let at = rect_of(&h, "home.start.open-project").center();
    click(&mut h, at);
    assert!(host.opens.lock().unwrap().is_empty(), "no folder chosen, nothing asked");
    let (mut h, host) = saving_harness(None, Some("/tmp/Broken.archforge"));
    click(&mut h, at);
    let (_, tx) = host.opens.lock().unwrap().pop().unwrap();
    tx.send(Err(crate::CreateError::Failed { detail: "the project's model is damaged".into() })).unwrap();
    h.run_steps(4);
    assert!(h.state().project.is_none());
    assert_eq!(h.state().open_error.as_deref(), Some("the project's model is damaged"));
    click(&mut h, at);
    host.opens.lock().unwrap().clear();
    h.run_steps(4);
    assert_eq!(h.state().open_error.as_deref(), Some("The opening stopped without an answer"));
}

fn home_at_its_foot(theme: ThemeKind, view: crate::state::RecentView, size: egui::Vec2) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>) {
    let (mut h, host) = saving_harness(None, None);
    h.state_mut().state.theme = theme;
    h.state_mut().state.recent_view = view;
    for n in 0..12 {
        h.state_mut().state.remember(&format!("Shop {n}"), &std::path::PathBuf::from(format!("/tmp/Shop {n}.archforge")), n);
    }
    h.set_size(size);
    h.run_steps(2);
    scroll_home_down(&mut h);
    (h, host)
}

fn scroll_home_down(h: &mut Harness<'static, Shell>) {
    let page = h.ctx.content_rect().with_min_y(crate::home::STRIP + crate::home::BAR);
    wheel(h, page.center(), -20_000.0);
}

fn wheel(h: &mut Harness<'static, Shell>, at: egui::Pos2, dy: f32) {
    h.event(egui::Event::PointerMoved(at));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, dy),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Wheel,
    });
    h.run_steps(60);
}

fn seen_whole(h: &Harness<'static, Shell>, text: &str) -> Option<egui::Rect> {
    let window = h.ctx.content_rect();
    h.output().shapes.iter().find_map(|c| match &c.shape {
        egui::Shape::Text(t) if t.galley.text() == text && !t.galley.elided => {
            let r = egui::Rect::from_min_size(t.pos, t.galley.size());
            (window.contains_rect(r) && c.clip_rect.contains_rect(r)).then_some(r)
        }
        _ => None,
    })
}

fn lowest_recent(h: &Harness<'static, Shell>) -> String {
    let page = h.ctx.content_rect().with_min_y(crate::home::STRIP + crate::home::BAR);
    let shown = |w: &&crate::widgets::Entry| {
        (w.kind == "row" || w.kind == "card") && w.id.starts_with("home.recent.") && page.contains(rect_of(h, &w.id).center())
    };
    let entry = h.state().widgets().iter().filter(shown).max_by(|a, b| a.rect[1].total_cmp(&b.rect[1]));
    entry.map(|w| w.id.clone()).expect("a recent project is in the window")
}

#[test]
fn a_recent_project_that_cannot_be_opened_says_why_without_scrolling() {
    use crate::state::RecentView;
    let why = "its model tables were written by another version of Archforge, so this one cannot read them; create a new project to carry on";
    let line = format!("The project could not be opened: {why}");
    in_both_appearances(|theme| {
        for view in [RecentView::List, RecentView::Gallery] {
            for size in [egui::vec2(640.0, 400.0), egui::vec2(1280.0, 800.0), egui::vec2(1920.0, 1200.0)] {
                let case = format!("{theme:?} {view:?} {size:?}");
                let (mut h, host) = home_at_its_foot(theme, view, size);
                let project = lowest_recent(&h);
                click_id(&mut h, &project);
                h.run_steps(2);
                let (_, tx) = host.opens.lock().unwrap().pop().unwrap_or_else(|| panic!("{case}: {project} opens"));
                tx.send(Err(crate::CreateError::Failed { detail: why.into() })).unwrap();
                h.run_steps(4);
                assert!(seen_whole(&h, &line).is_some(), "{case}: {:?}", painted(&h));
                h.state_mut().open_path(std::path::Path::new("/tmp/Shop 1.archforge"));
                h.run_steps(2);
                assert!(!painted(&h).contains(&line), "{case}: said until the next opening");
            }
        }
    });
}

#[test]
fn a_reason_longer_than_its_card_scrolls_in_it() {
    let why = "a folder on the way to the project could not be read ".repeat(16);
    let line = format!("The project could not be opened: {}", why.trim());
    in_both_appearances(|theme| {
        for size in [egui::vec2(214.0, 150.0), egui::vec2(320.0, 200.0), egui::vec2(640.0, 400.0), egui::vec2(1280.0, 800.0)] {
            let case = format!("{theme:?} {size:?}");
            let (mut h, _) = home_at_its_foot(theme, crate::state::RecentView::List, size);
            h.state_mut().open_error = Some(why.trim().into());
            h.run_steps(2);
            let words = |h: &Harness<'static, Shell>| {
                let seen = h.output().shapes.iter().find_map(|c| match &c.shape {
                    egui::Shape::Text(t) if t.galley.text() == line => {
                        Some((t.galley.elided, egui::Rect::from_min_size(t.pos, t.galley.size()), c.clip_rect))
                    }
                    _ => None,
                });
                let (cut, all, through) = seen.unwrap_or_else(|| panic!("{case}: {:?}", painted(h)));
                assert!(!cut, "{case}: no row is left out");
                (all, through)
            };
            let page = h.ctx.content_rect().with_min_y(crate::home::STRIP + crate::home::BAR);
            let card = rect_of(&h, "home.notice");
            assert!(page.contains_rect(card), "{case}: {card:?} is inside the page {page:?}");
            let (all, through) = words(&h);
            let row = crate::ux::types::SMALL.line;
            assert!(through.top() <= all.top() && through.bottom() >= all.top() + row, "{case}: the first row shows, {all:?} through {through:?}");
            assert!(card.contains_rect(through.shrink(4.0)), "{case}: seen in the card {card:?} alone, {all:?} through {through:?}");
            let footer = |h: &Harness<'static, Shell>| h.state().widgets().iter().find(|w| w.id == "home.footer.help").map(|w| w.rect);
            let still = footer(&h);
            let inside = card.shrink(3.0);
            let dot = egui::pos2(card.left() + 17.0, card.top() + 19.0);
            for at in [card.center(), dot, inside.left_top(), inside.right_top(), inside.left_bottom(), inside.right_bottom()] {
                wheel(&mut h, at, -20_000.0);
                let (all, through) = words(&h);
                assert!(through.bottom() + 1.0 >= all.bottom(), "{case} at {at:?}: the last row shows, {all:?} through {through:?}");
                wheel(&mut h, at, 20_000.0);
                let (all, through) = words(&h);
                assert!(through.top() <= all.top(), "{case} at {at:?}: and the first again, {all:?} through {through:?}");
                assert_eq!(footer(&h), still, "{case} at {at:?}: the page stays");
            }
        }
        let (mut h, _) = home_at_its_foot(theme, crate::state::RecentView::List, egui::vec2(1280.0, 800.0));
        h.state_mut().open_error = Some("the folder is gone".into());
        h.run_steps(2);
        let (at, before) = (rect_of(&h, "home.notice").center(), rect_of(&h, "home.recent.11"));
        wheel(&mut h, at, -20_000.0);
        assert!(rect_of(&h, "home.recent.11").top() < before.top(), "{theme:?}: the page moves");
    });
}

const TINY: egui::Vec2 = egui::vec2(214.0, 150.0);

fn home_controls(h: &Harness<'static, Shell>) -> Vec<(String, [f32; 4])> {
    let own = |w: &&crate::widgets::Entry| w.id.starts_with("home.") && !w.id.starts_with("home.notice");
    h.state().widgets().iter().filter(own).map(|w| (w.id.clone(), w.rect)).collect()
}

#[test]
fn the_reason_on_home_closes_and_gives_the_page_back() {
    use crate::state::RecentView;
    let why = "a folder on the way to the project could not be read ".repeat(16);
    in_both_appearances(|theme| {
        for view in [RecentView::List, RecentView::Gallery] {
            for size in [TINY, egui::vec2(320.0, 200.0), egui::vec2(640.0, 400.0), egui::vec2(1280.0, 800.0)] {
                for by_key in [false, true] {
                    let case = format!("{theme:?} {view:?} {size:?} by key {by_key}");
                    let (mut h, host) = home_at_its_foot(theme, view, size);
                    let page = egui::Rect::from_min_max(egui::pos2(0.0, crate::home::STRIP + crate::home::BAR), size.to_pos2());
                    let project = |h: &Harness<'static, Shell>| {
                        let of = |w: &&crate::widgets::Entry| w.id.starts_with("home.recent.") && (w.kind == "row" || w.kind == "card");
                        let shown = h.state().widgets().iter().filter(of).map(|w| rect_of(h, &w.id).intersect(page));
                        shown.filter(|r| r.height() > 20.0).max_by(|a, b| a.top().total_cmp(&b.top()))
                    };
                    wheel(&mut h, page.center(), 150.0);
                    for _ in 0..20 {
                        if project(&h).is_some() {
                            break;
                        }
                        wheel(&mut h, page.center(), 20.0);
                    }
                    let under = project(&h).unwrap_or_else(|| panic!("{case}: a project is in view, {:?}", home_controls(&h)));
                    let before = home_controls(&h);
                    h.state_mut().open_error = Some(why.trim().into());
                    h.state_mut().picker_error = Some("no folder picker here".into());
                    h.run_steps(2);
                    let card = rect_of(&h, "home.notice");
                    assert!(card.contains_rect(rect_of(&h, "home.notice.close")), "{case}: the button is on the card");
                    if by_key {
                        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
                    } else {
                        click_id(&mut h, "home.notice.close");
                    }
                    h.run_steps(2);
                    assert!(!has_id(&h, "home.notice"), "{case}: closed, with nothing older said in its place");
                    assert_eq!((&h.state().open_error, &h.state().picker_error), (&None, &None), "{case}");
                    assert!(host.opens.lock().unwrap().is_empty(), "{case}: closing opens nothing");
                    assert_eq!(home_controls(&h), before, "{case}: the page as it was");
                    click(&mut h, under.center());
                    h.run_steps(2);
                    assert_eq!(host.opens.lock().unwrap().len(), 1, "{case}: the project at {under:?} opens");
                }
            }
        }
    });
}

#[test]
fn the_reason_on_home_is_read_and_closed_by_the_keyboard() {
    let why = "a folder on the way to the project could not be read ".repeat(16);
    let line = format!("The project could not be opened: {}", why.trim());
    let words = |h: &Harness<'static, Shell>| {
        let drawn = h.output().shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text() == line => Some((egui::Rect::from_min_size(t.pos, t.galley.size()), c.clip_rect)),
            _ => None,
        });
        drawn.expect("the reason is drawn")
    };
    let stops = |h: &mut Harness<'static, Shell>| -> Vec<egui::Id> {
        let mut out = Vec::new();
        for _ in 0..200 {
            key(h, egui::Key::Tab, egui::Modifiers::NONE);
            let Some(id) = h.ctx.memory(|m| m.focused()) else { continue };
            if out.contains(&id) {
                return out;
            }
            out.push(id);
        }
        panic!("Tab does not come round: {}", out.len());
    };
    in_both_appearances(|theme| {
        for size in [TINY, egui::vec2(640.0, 400.0)] {
            let case = format!("{theme:?} {size:?}");
            let (mut h, _host) = home_at_its_foot(theme, crate::state::RecentView::List, size);
            let bare = stops(&mut h);
            h.state_mut().open_error = Some(why.trim().into());
            h.run_steps(2);
            let with_card = stops(&mut h);
            let lost: Vec<_> = bare.iter().filter(|id| !with_card.contains(id)).collect();
            assert!(lost.is_empty(), "{case}: Tab still reaches them all, but for {lost:?}");
            let close = h.ctx.memory(|m| m.focused());
            assert!(close.is_some() && with_card.len() > bare.len(), "{case}: and the card's button");
            let still = home_controls(&h);
            let mut pages = 0;
            loop {
                let (all, through) = words(&h);
                if through.bottom() + 1.0 >= all.bottom() {
                    break;
                }
                key(&mut h, egui::Key::PageDown, egui::Modifiers::NONE);
                h.run_steps(60);
                let (now, _) = words(&h);
                assert!(now.top() < all.top() && all.top() - now.top() < through.height(), "{case}: on by less than what shows");
                pages += 1;
                assert!(pages < 100, "{case}: the end is reached");
            }
            assert!(pages > 0, "{case}: the reason did not fit");
            for _ in 0..pages {
                key(&mut h, egui::Key::PageUp, egui::Modifiers::NONE);
                h.run_steps(60);
            }
            let (all, through) = words(&h);
            assert!(through.top() <= all.top(), "{case}: back at the first row");
            assert_eq!(home_controls(&h), still, "{case}: the page stays");
            h.state_mut().panels.menu = Some(crate::home::RECENT_SORT);
            h.run_steps(2);
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            assert!(h.state().panels.menu.is_none() && has_id(&h, "home.notice"), "{case}: the menu's Escape");
            h.state_mut().about = Some(Default::default());
            h.run_steps(2);
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            assert!(h.state().about.is_none() && has_id(&h, "home.notice"), "{case}: About's Escape");
            if has_id(&h, "home.header.search") {
                click_id(&mut h, "home.header.search");
                h.run_steps(2);
                key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
                assert!(has_id(&h, "home.notice"), "{case}: the search's Escape");
            }
            for held in NOT_ALONE {
                key(&mut h, egui::Key::Escape, held);
                assert!(has_id(&h, "home.notice"), "{case}: Escape with {held:?}");
            }
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            h.run_steps(2);
            assert!(!has_id(&h, "home.notice"), "{case}: Escape alone closes it");
        }
    });
}

#[test]
fn a_reason_said_again_starts_at_its_first_row() {
    let why = "a folder on the way to the project could not be read ".repeat(16);
    let why = why.trim();
    let top = |h: &Harness<'static, Shell>| {
        let drawn = h.output().shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text().ends_with(why) => Some((t.pos.y, c.clip_rect)),
            _ => None,
        });
        drawn.expect("the reason is drawn")
    };
    in_both_appearances(|theme| {
        for size in [TINY, egui::vec2(1280.0, 800.0)] {
            for picker in [false, true] {
                let (mut h, host) = home_at_its_foot(theme, crate::state::RecentView::List, size);
                let fail = |h: &mut Harness<'static, Shell>| {
                    if picker {
                        let (tx, rx) = std::sync::mpsc::channel();
                        tx.send(crate::Picked::Unavailable(why.into())).unwrap();
                        h.state_mut().picking = Some((crate::Pick::Open, rx));
                    } else {
                        h.state_mut().open_path(std::path::Path::new("/tmp/Shop 1.archforge"));
                        let (_, tx) = host.opens.lock().unwrap().pop().expect("it opens");
                        tx.send(Err(crate::CreateError::Failed { detail: why.into() })).unwrap();
                    }
                    h.run_steps(2);
                };
                fail(&mut h);
                let first = top(&h);
                for between in ["the close button", "Escape", "nothing"] {
                    let case = format!("{theme:?} {size:?} picker {picker} after {between}");
                    let card = rect_of(&h, "home.notice");
                    wheel(&mut h, card.center(), -20_000.0);
                    assert!(top(&h).0 < first.0, "{case}: read to its end");
                    match between {
                        "the close button" => click_id(&mut h, "home.notice.close"),
                        "Escape" => key(&mut h, egui::Key::Escape, egui::Modifiers::NONE),
                        _ => {}
                    }
                    fail(&mut h);
                    assert_eq!(top(&h), first, "{case}: from the first row");
                }
                h.state_mut().open_path(std::path::Path::new("/tmp/Shop 2.archforge"));
                h.run_steps(2);
                assert!(!has_id(&h, "home.notice"), "{theme:?} {size:?} picker {picker}: an opening takes it away");
            }
        }
    });
}

#[test]
fn the_newest_failure_is_the_one_home_says() {
    let (opening, picker) = ("the project could not be read ".repeat(24), "no folder picker could be shown ".repeat(24));
    let (opening, picker) = (opening.trim(), picker.trim());
    let top = |h: &Harness<'static, Shell>, why: &str| {
        h.output().shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text().ends_with(why) => Some(t.pos.y),
            _ => None,
        })
    };
    in_both_appearances(|theme| {
        for size in [TINY, egui::vec2(1280.0, 800.0)] {
            let case = format!("{theme:?} {size:?}");
            let (mut h, host) = home_at_its_foot(theme, crate::state::RecentView::List, size);
            let open = |h: &mut Harness<'static, Shell>| {
                h.state_mut().open_path(std::path::Path::new("/tmp/Shop 1.archforge"));
                let (_, tx) = host.opens.lock().unwrap().pop().expect("it opens");
                tx.send(Err(crate::CreateError::Failed { detail: opening.into() })).unwrap();
                h.run_steps(2);
            };
            let pick = |h: &mut Harness<'static, Shell>, answer: crate::Picked| {
                let (tx, rx) = std::sync::mpsc::channel();
                tx.send(answer).unwrap();
                h.state_mut().picking = Some((crate::Pick::Open, rx));
                h.run_steps(2);
            };
            open(&mut h);
            let first = top(&h, opening).expect("the opening's reason");
            let card = rect_of(&h, "home.notice");
            wheel(&mut h, card.center(), -20_000.0);
            let read_to = top(&h, opening);
            assert!(read_to < Some(first), "{case}: read on");
            pick(&mut h, crate::Picked::Nothing);
            assert_eq!(top(&h, opening), read_to, "{case}: a pick called off leaves it");
            pick(&mut h, crate::Picked::Unavailable(picker.into()));
            assert_eq!((top(&h, opening), top(&h, picker)), (None, Some(first)), "{case}: the pick's reason, from its first row");
            open(&mut h);
            assert_eq!((top(&h, opening), top(&h, picker)), (Some(first), None), "{case}: the opening's again");
        }
    });
}

#[test]
fn the_reason_on_home_leaves_the_page_in_reach_and_takes_its_own_clicks() {
    use crate::state::RecentView;
    in_both_appearances(|theme| {
        for view in [RecentView::List, RecentView::Gallery] {
            let (mut h, host) = home_at_its_foot(theme, view, egui::vec2(1280.0, 800.0));
            h.state_mut().open_error = Some("the folder is gone".into());
            h.run_steps(2);
            let card = rect_of(&h, "home.notice");
            click(&mut h, card.center());
            h.run_steps(2);
            assert!(host.opens.lock().unwrap().is_empty(), "{theme:?} {view:?}: a click on the card opens nothing");
            scroll_home_down(&mut h);
            let card = rect_of(&h, "home.notice");
            for id in ["home.recent.11", "home.footer.help"] {
                assert!(rect_of(&h, id).bottom() <= card.top(), "{theme:?} {view:?}: {id} is clear of the card");
            }
        }
    });
}

#[test]
fn opening_from_the_workspace_says_it_waits_and_why_it_failed_and_keeps_the_project() {
    let (mut h, host) = saving_harness(Some(commerce()), Some("/tmp/Broken.archforge"));
    h.state_mut().open_from_picker();
    h.run_steps(2);
    assert!(h.state().is_opening());
    let (_, tx) = host.opens.lock().unwrap().pop().expect("the host was asked to open");
    tx.send(Err(crate::CreateError::Failed { detail: "the open project's last changes could not be written".into() })).unwrap();
    h.run_steps(4);
    let shell = h.state();
    assert!(!shell.is_opening());
    assert_eq!(shell.title(), "Commerce platform — Archforge", "the open project stays");
    assert!(shell.session.is_some());
    assert_eq!(shell.open_error.as_deref(), Some("the open project's last changes could not be written"));
    add_schema(&mut h, "shop");
    assert!(h.state().open_error.is_none());
}

fn refused_in_german(kinds: &[&str], template: &str) -> (String, String) {
    let kinds: Vec<String> = kinds.iter().map(|k| k.to_string()).collect();
    crate::i18n::set_language("en");
    let english = crate::unsupported_kinds(&kinds);
    crate::i18n::set_language("de");
    let german = crate::unsupported_kinds(&kinds);
    assert!(german != english && kinds.iter().all(|k| german.contains(k.as_str())), "{german}");
    let around = crate::i18n::fmt(&crate::i18n::tr(template), &[("why", &german)]);
    (german, around)
}

#[test]
fn an_opening_refused_for_unsupported_diagram_kinds_says_so_and_keeps_the_projects() {
    in_both_appearances(|theme| {
        let (mut h, host) = saving_harness(Some(commerce()), Some("/tmp/Old.archforge"));
        h.state_mut().state.theme = theme;
        h.state_mut().state.language = "de".into();
        h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
        h.run_steps(2);
        add_schema(&mut h, "shop");
        let revision = h.state().session.as_ref().unwrap().revision();
        h.state_mut().open_from_picker();
        h.run_steps(2);
        let (_, tx) = host.opens.lock().unwrap().pop().expect("the host was asked to open");
        let kinds = ["old.class", "", "old.class", "legacy.kind"].map(String::from).to_vec();
        tx.send(Err(crate::CreateError::UnsupportedKinds { kinds })).unwrap();
        h.run_steps(4);
        let (said, line) = refused_in_german(&["old.class", "legacy.kind"], "The project could not be opened: {why}");
        let shell = h.state();
        assert_eq!(shell.open_error.as_deref(), Some(said.as_str()), "{theme:?}");
        assert_eq!(said.matches("old.class").count(), 1, "{theme:?}: each kind once");
        assert!(!shell.is_opening() && shell.tabs.len() == 2 && shell.active == Some(1), "{theme:?}: no tab opened");
        let shown = shell.project.as_ref().map(|o| o.path.clone());
        assert!(shell.tabs[0].parked.is_some() && shown == Some("/tmp/Library.archforge".into()), "{theme:?}");
        assert_eq!(shell.session.as_ref().map(|s| s.revision()), Some(revision), "{theme:?}");
        assert!(painted_has(&h, &line), "{theme:?}: {:?}", painted(&h));
        h.state_mut().go_home();
        h.run_steps(2);
        let start: String = line.chars().take(60).collect();
        assert!(h.state().project.is_none() && painted_has(&h, &start), "{theme:?}: {:?}", painted(&h));
        assert_eq!(h.state().tabs.len(), 2, "{theme:?}");
    });
}

#[test]
fn the_unsupported_kinds_sentence_names_a_few_kinds_each_once() {
    crate::i18n::set_language("en");
    let said = |kinds: &[&str]| crate::unsupported_kinds(&kinds.iter().map(|k| k.to_string()).collect::<Vec<_>>());
    assert_eq!(said(&["old.class"]), "It holds diagrams whose kind Archforge does not support (old.class); create a new project to carry on.");
    assert_eq!(said(&["", ""]), "It holds diagrams whose kind Archforge does not support; create a new project to carry on.");
    let long = "k".repeat(200);
    assert!(said(&["a", "b", "a", "c", "d", "e", &long]).contains("(a, b, c, …);"), "the first three, each once, and that more were found");
    assert!(said(&["a", "", "b", "a"]).contains("(a, b);"), "nothing more was found");
    assert!(said(&[&long]).contains(&format!("({});", "k".repeat(64))), "a kind is cut short");
}

fn work_and_unsupported() -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>, std::sync::Arc<archforge_mof::rows::Rows>) {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    let s = h.state_mut().session.as_mut().unwrap();
    let till = s.execute("sketch.package.add", &serde_json::json!({ "name": "till" })).unwrap().value["id"].as_str().unwrap().to_string();
    s.execute("diagram.add", &serde_json::json!({ "kind": SKETCH, "element": till, "name": "Till" })).unwrap();
    h.run_steps(2);
    let mut rows = (*rows_now(&h)).clone();
    let (tables, _) = NOTATIONS.storage();
    let at = tables.iter().position(|t| t.name == "diagram_diagram").unwrap();
    let kind = tables[at].columns.iter().position(|c| c.name == "kind").unwrap();
    rows.tables[at].iter_mut().for_each(|row| row[kind] = archforge_mof::rows::Cell::Text("legacy.kind".into()));
    add_schema(&mut h, "shop");
    (h, host, std::sync::Arc::new(rows))
}

#[test]
fn a_model_of_unsupported_diagram_kinds_says_why_in_the_status_bar() {
    let rows = work_and_unsupported().2;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = saving_harness(Some(crate::Opened { model: Some(rows.clone()), ..commerce() }), None);
        h.state_mut().state.theme = theme;
        h.state_mut().state.language = "de".into();
        h.run_steps(2);
        assert!(h.state().session.is_none(), "{theme:?}");
        assert_eq!(h.state().session_error, Some(crate::SessionError::UnsupportedKinds { kinds: vec!["legacy.kind".into()] }), "{theme:?}");
        let said = refused_in_german(&["legacy.kind"], "{why}").0;
        assert!(painted_has(&h, &crate::i18n::tr("The model could not be opened")) && painted_has(&h, &said), "{theme:?}: {:?}", painted(&h));
    }
}

#[test]
fn broken_bindings_keep_the_stores_words() {
    let broken = |n: u8| archforge_notations::BrokenBinding {
        binding: archforge_mof::Uuid([n; 16]),
        end: archforge_notations::BindingEnd::Diagram,
        names: Some(archforge_mof::Uuid([n + 100; 16])),
    };
    for all in [vec![broken(1)], vec![broken(1), broken(2), broken(3)]] {
        let e = archforge_notations::OpenError::BrokenBindings(all);
        let said = e.to_string();
        assert!(!said.is_empty(), "{e:?}");
        assert_eq!(crate::SessionError::from(e.clone()), crate::SessionError::Engine(said.clone()));
        assert_eq!(crate::open_refusal(e), said);
    }
}

#[test]
fn a_restore_or_a_switch_to_unsupported_diagram_kinds_says_so_and_keeps_the_work() {
    for restore in [true, false] {
        in_both(work_and_unsupported, |mut h, host, rows| {
            h.state_mut().state.language = "de".into();
            let revision = h.state().session.as_ref().unwrap().revision();
            if restore {
                h.state_mut().restore_version("c1", "2026-11-08T14:02:11Z").unwrap();
                h.run_steps(3);
                answer_read(&mut h, &host, Ok(rows));
            } else {
                h.state_mut().switch_branch("old".into()).unwrap();
                h.run_steps(4);
                host.switches.lock().unwrap().remove(0).check.send(Ok(rows)).unwrap();
                h.run_steps(4);
            }
            let (said, expected) = refused_in_german(&["legacy.kind"], if restore { "{why} Nothing was changed." } else { "{why}" });
            assert_eq!(h.state().save_error.as_deref(), Some(expected.as_str()), "restore {restore}");
            assert!(painted_has(&h, &said), "restore {restore}: {:?}", painted(&h));
            assert!(!h.state().is_held() && schema_names(&h).contains(&"shop".to_string()), "restore {restore}: the work stays");
            assert_eq!(h.state().session.as_ref().unwrap().revision(), revision, "restore {restore}");
        });
    }
}

#[test]
fn projects_open_in_tabs_that_keep_their_models_and_home_keeps_them_open() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    add_schema(&mut h, "shop");
    let library = crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() };
    h.state_mut().open_project(library.clone());
    h.run_steps(2);
    assert_eq!(h.state().tabs.len(), 2);
    assert_eq!(h.state().active, Some(1));
    assert_eq!(h.state().title(), "Library — Archforge");
    add_schema(&mut h, "books");
    let at = rect_of(&h, "workspace.header.project.0").center();
    click(&mut h, egui::pos2(at.x - 20.0, at.y));
    h.run_steps(2);
    assert_eq!(h.state().active, Some(0));
    assert_eq!(schema_names(&h), ["shop"]);
    add_schema(&mut h, "crm");
    let last = host.written.lock().unwrap().last().unwrap().0.clone();
    assert_eq!(last, std::path::PathBuf::from("/tmp/Commerce platform.archforge"));
    let at = rect_of(&h, "workspace.header.home").center();
    click(&mut h, at);
    h.run_steps(2);
    assert!(h.state().project.is_none() && h.state().tabs.len() == 2);
    assert!(ids(&h).iter().any(|i| i == "home.start.open-project"));
    let at = rect_of(&h, "workspace.header.project.1").center();
    click(&mut h, egui::pos2(at.x - 20.0, at.y));
    h.run_steps(2);
    assert_eq!(h.state().active, Some(1));
    assert_eq!(schema_names(&h), ["books"]);
    h.state_mut().open_project(commerce());
    assert_eq!(h.state().active, Some(0));
    assert_eq!(h.state().tabs.len(), 2);
    let at = rect_of(&h, "workspace.header.project.0.close").center();
    click(&mut h, at);
    h.run_steps(2);
    let save = rect_of(&h, "close-ask.save");
    assert_eq!(label_colours(&h, "Save", save), [egui::Color32::from(crate::ux::palette(false).on_accent)]);
    let at = save.center();
    click(&mut h, at);
    h.run_steps(2);
    host.saves.lock().unwrap().pop().expect("the save asked for").send(Ok(true)).unwrap();
    h.run_steps(2);
    assert_eq!(host.closed.lock().unwrap().as_slice(), [std::path::PathBuf::from("/tmp/Commerce platform.archforge")]);
    assert!(h.state().tabs.len() == 2 && h.state().tabs[0].closing());
    assert_eq!(h.state().active, Some(1));
    h.state_mut().activate(0);
    assert_eq!(h.state().active, Some(1), "a closing tab is not shown");
    host.closings.lock().unwrap().pop().unwrap().send(Err("the disk is full".into())).unwrap();
    h.run_steps(2);
    assert!(h.state().tabs.len() == 2 && !h.state().tabs[0].closing());
    assert_eq!(h.state().active, Some(0));
    assert_eq!(h.state().close_error(), Some(&crate::CloseError::Said("the disk is full".into())));
    let mut kept = schema_names(&h);
    kept.sort();
    assert_eq!(kept, ["crm", "shop"], "the project stays shown with its model");
    add_schema(&mut h, "billing");
    assert_eq!(h.state().close_error(), None);
    let at = rect_of(&h, "workspace.header.project.0.close").center();
    click(&mut h, at);
    h.run_steps(2);
    let at = rect_of(&h, "close-ask.discard").center();
    click(&mut h, at);
    assert_eq!(host.discarded.lock().unwrap().as_slice(), [std::path::PathBuf::from("/tmp/Commerce platform.archforge")]);
    host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
    h.run_steps(2);
    assert_eq!(h.state().tabs.len(), 1);
    assert_eq!(h.state().title(), "• Library — Archforge");
    assert_eq!(schema_names(&h), ["books"]);
    let at = rect_of(&h, "workspace.header.project.0.close").center();
    click(&mut h, at);
    h.run_steps(2);
    let at = rect_of(&h, "close-ask.discard").center();
    click(&mut h, at);
    host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
    h.run_steps(2);
    assert!(h.state().tabs.is_empty() && h.state().project.is_none());
    assert!(ids(&h).iter().any(|i| i == "home.start.open-project"), "Home after the last tab");
}

#[test]
fn eight_tabs_stay_left_of_help_at_every_width_down_to_the_smallest_window() {
    for w in [640.0, 900.0, 1600.0] {
        crate::i18n::set_language("en");
        let mut shell = Shell::new(Services { ids: Some(test_ids()), ..Services::default() }, NOTATIONS, &SCREENS);
        for i in 0..crate::MAX_TABS {
            shell.open_project(crate::Opened {
                name: format!("A project with a rather long name {i}"),
                path: format!("/tmp/P{i}.archforge").into(),
                ..Default::default()
            });
        }
        let mut h = Harness::builder().with_size(egui::vec2(w, 800.0)).build_ui_state(
            |ui, shell: &mut Shell| {
                shell.logic(ui.ctx());
                shell.ui(ui);
            },
            shell,
        );
        h.run_steps(3);
        let help = rect_of(&h, "workspace.header.help");
        for i in 0..crate::MAX_TABS {
            let tab = rect_of(&h, &format!("workspace.header.project.{i}"));
            assert!(tab.right() <= help.left() && tab.left() >= 0.0, "{w}: tab {i} at {tab:?}, help at {help:?}");
        }
        let shown = rect_of(&h, &format!("workspace.header.project.{}.close", crate::MAX_TABS - 1));
        assert!(shown.right() <= help.left(), "{w}: the shown tab's close button at {shown:?}");
    }
}

#[test]
fn the_recent_list_keeps_each_project_once_newest_first_and_drops_what_it_cannot_take() {
    let mut state = UiState::default();
    for i in 0..20u64 {
        state.remember(&format!("P{i}"), &std::env::temp_dir().join(format!("P{i}.archforge")), i);
    }
    assert_eq!(state.recent.len(), crate::state::MAX_RECENT);
    assert_eq!(state.recent[0].name, "P19");
    state.remember("P15", &std::env::temp_dir().join("P15.archforge"), 100);
    assert_eq!((state.recent[0].name.as_str(), state.recent[0].opened), ("P15", 100));
    assert_eq!(state.recent.iter().filter(|r| r.name == "P15").count(), 1, "once");
    let at = |file: &str| std::env::temp_dir().join(file);
    let entry = |name: &str, path: std::path::PathBuf| crate::state::RecentProject { name: name.into(), path, opened: 1, view: None, branch: None };
    let long = "x".repeat(230);
    state.recent = vec![
        entry("Good", at("Good.archforge")),
        entry(&long, at("Long.archforge")),
        entry("", at("Nameless.archforge")),
        entry("Relative", "relative/path.archforge".into()),
        entry("Two\nlines", at("Lines.archforge")),
        entry("Tab\there", at("Tab.archforge")),
        entry(&"x".repeat(500), at("TooLong.archforge")),
        entry("Again", at("Good.archforge")),
    ];
    state.sanitize();
    assert_eq!(state.recent.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Good", long.as_str()], "a long valid name stays");
    let read: UiState =
        serde_json::from_str(r#"{"theme":"dark","recent":[{"name":"Kept","path":"/k.archforge","opened":5},{"name":null,"opened":-1},7]}"#).unwrap();
    assert_eq!(read.theme, ThemeKind::Dark);
    assert_eq!(read.recent.iter().filter(|r| r.name == "Kept").count(), 1);
    assert_eq!(crate::home::ago(0, 30), "Just now");
    assert_eq!(crate::home::ago(0, 120), "2 minutes ago");
    assert_eq!(crate::home::ago(0, 3_600), "1 hour ago");
    assert_eq!(crate::home::ago(0, 90_000), "Yesterday");
    assert_eq!(crate::home::ago(0, 3 * 86_400), "3 days ago");
}

#[test]
fn a_recent_project_opens_from_its_row_or_shows_its_tab() {
    let (mut h, host) = saving_harness(None, None);
    h.state_mut().state.remember("Shop", std::path::Path::new("/tmp/Shop.archforge"), 1);
    h.run_steps(2);
    let at = rect_of(&h, "home.recent.0").center();
    click(&mut h, at);
    h.run_steps(2);
    let (path, tx) = host.opens.lock().unwrap().pop().expect("the row asks the host to open its project");
    assert_eq!(path, std::path::PathBuf::from("/tmp/Shop.archforge"));
    tx.send(Ok(crate::Opened { name: "Shop".into(), path, ..Default::default() })).unwrap();
    h.run_steps(4);
    assert_eq!(h.state().title(), "Shop — Archforge");
    let at = rect_of(&h, "workspace.header.home").center();
    click(&mut h, at);
    h.run_steps(2);
    let at = rect_of(&h, "home.recent.0").center();
    click(&mut h, at);
    h.run_steps(2);
    assert!(host.opens.lock().unwrap().is_empty());
    assert_eq!(h.state().active, Some(0));
}

fn reopened_while_closing(theme: ThemeKind) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>) {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    h.state_mut().state.theme = theme;
    h.state_mut().close_tab(0);
    h.run_steps(2);
    let at = rect_of(&h, "home.recent.0").center();
    click(&mut h, at);
    h.run_steps(2);
    assert!(h.state().tabs[0].closing() && host.opens.lock().unwrap().is_empty(), "{theme:?}: nothing opens while it closes");
    assert_eq!(h.state().holding.reopen, [std::path::PathBuf::from(COMMERCE)], "{theme:?}: the opening waits");
    (h, host)
}

#[test]
fn a_reopen_waits_for_a_folder_pick_answered_after_its_tab_closed() {
    in_both_appearances(|theme| {
        let (mut h, host) = reopened_while_closing(theme);
        let (answer, rx) = std::sync::mpsc::channel();
        h.state_mut().ask_pick(crate::Pick::Pin, || rx);
        host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
        h.run_steps(4);
        assert!(host.opens.lock().unwrap().is_empty(), "{theme:?}: nothing opens while the pick waits");
        assert_eq!(h.state().holding.reopen, [std::path::PathBuf::from(COMMERCE)], "{theme:?}: the opening still waits");
        drop(answer);
        h.run_steps(4);
        assert_eq!(host.opens.lock().unwrap().len(), 1, "{theme:?}: it opens once the pick is answered");
    });
}

#[test]
fn a_project_opened_while_its_tab_closes_opens_again_once_closed() {
    in_both_appearances(|theme| {
        let (mut h, host) = reopened_while_closing(theme);
        let at = rect_of(&h, "home.recent.0").center();
        click(&mut h, at);
        h.run_steps(2);
        host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
        h.step();
        h.step();
        let asked = h.ctx.repaint_causes().iter().any(|c| c.file.ends_with("ui-egui/src/lib.rs"));
        assert!(asked, "{theme:?}: {:?}", h.ctx.repaint_causes());
        h.run_steps(1);
        let (path, tx) = host.opens.lock().unwrap().pop().expect("the host opens it once the closing ends");
        tx.send(Ok(crate::Opened { name: "Commerce platform".into(), path, ..Default::default() })).unwrap();
        h.run_steps(4);
        assert!(host.opens.lock().unwrap().is_empty(), "{theme:?}: the second ask opened nothing more");
        assert_eq!((h.state().tabs.len(), h.state().active, h.state().title().as_str()), (1, Some(0), "Commerce platform — Archforge"));
        assert!(!h.state().tabs[0].closing() && !h.state().holding.pending());
        let (mut h, host) = reopened_while_closing(theme);
        let at = rect_of(&h, "home.recent.0").center();
        click(&mut h, at);
        h.run_steps(2);
        host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
        h.run_steps(3);
        let (_, tx) = host.opens.lock().unwrap().pop().expect("the host opens it once the closing ends");
        tx.send(Err(crate::CreateError::Failed { detail: "the folder is gone".into() })).unwrap();
        h.run_steps(4);
        assert!(host.opens.lock().unwrap().is_empty() && h.state().holding.reopen.is_empty(), "{theme:?}: asked once");
        assert_eq!(h.state().open_error.as_deref(), Some("Commerce platform: the folder is gone"), "{theme:?}: named");
    });
}

#[test]
fn a_project_opened_while_its_closing_is_refused_shows_its_tab() {
    in_both_appearances(|theme| {
        let (mut h, host) = reopened_while_closing(theme);
        h.state_mut().open_path(std::path::Path::new("/tmp/Shop.archforge"));
        host.closings.lock().unwrap().pop().unwrap().send(Err("the server would not stop".into())).unwrap();
        h.run_steps(3);
        assert_eq!(
            (h.state().tabs.len(), h.state().active, h.state().close_error()),
            (1, Some(0), Some(&crate::CloseError::Said("the server would not stop".into())))
        );
        assert!(h.state().holding.reopen.is_empty(), "{theme:?}: the opening ran on the tab kept, not after the other opening");
        let (shop, tx) = host.opens.lock().unwrap().pop().expect("the other opening");
        tx.send(Ok(crate::Opened { name: "Shop".into(), path: shop, ..Default::default() })).unwrap();
        h.run_steps(3);
        assert_eq!((h.state().tabs.len(), h.state().active), (2, Some(1)), "{theme:?}: the project asked for last shows");
    });
}

#[test]
fn a_project_opened_while_its_tab_closes_waits_for_another_opening_and_the_new_project_dialog() {
    in_both_appearances(|theme| {
        let (mut h, host) = reopened_while_closing(theme);
        h.state_mut().open_path(std::path::Path::new("/tmp/Shop.archforge"));
        host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
        h.run_steps(3);
        let (shop, tx) = host.opens.lock().unwrap().pop().expect("the other opening");
        assert!(h.state().tabs.is_empty() && host.opens.lock().unwrap().is_empty(), "{theme:?}: it waits for that opening");
        tx.send(Ok(crate::Opened { name: "Shop".into(), path: shop, ..Default::default() })).unwrap();
        h.run_steps(3);
        assert_eq!(host.opens.lock().unwrap().pop().map(|(p, _)| p), Some(COMMERCE.into()), "{theme:?}: then it opens");
        let (mut h, host) = reopened_while_closing(theme);
        crate::new_project::open(h.state_mut());
        host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
        h.run_steps(3);
        assert!(h.state().tabs.is_empty() && host.opens.lock().unwrap().is_empty(), "{theme:?}: it waits for the dialog");
        h.state_mut().new_project = None;
        h.run_steps(3);
        assert_eq!(host.opens.lock().unwrap().pop().map(|(p, _)| p), Some(COMMERCE.into()), "{theme:?}: then it opens");
    });
}

#[test]
fn a_project_waiting_for_its_tab_to_close_does_not_hold_up_another_tab() {
    in_both_appearances(|theme| {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
        h.run_steps(3);
        h.state_mut().close_tab(0);
        h.run_steps(2);
        h.state_mut().open_path(std::path::Path::new(COMMERCE));
        assert_eq!(h.state_mut().begin_hold(), Ok(()), "{theme:?}: Library's hold starts");
        h.state_mut().open_path(std::path::Path::new("/tmp/Shop.archforge"));
        host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
        h.run_steps(3);
        assert!(h.state().tabs.len() == 1 && host.opens.lock().unwrap().is_empty(), "{theme:?}: it waits for the hold");
        end_hold(&mut h, Shell::end_hold);
        let (shop, tx) = host.opens.lock().unwrap().pop().expect("Shop, asked for during the hold");
        assert!(host.opens.lock().unwrap().is_empty(), "{theme:?}: Commerce waits for Shop's opening");
        tx.send(Ok(crate::Opened { name: "Shop".into(), path: shop, ..Default::default() })).unwrap();
        h.run_steps(3);
        assert_eq!(host.opens.lock().unwrap().pop().map(|(p, _)| p), Some(COMMERCE.into()));
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
        h.run_steps(3);
        h.state_mut().close_tab(0);
        h.run_steps(2);
        h.state_mut().open_path(std::path::Path::new(COMMERCE));
        h.state_mut().begin_hold().unwrap();
        host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
        h.run_steps(3);
        h.state_mut().open_path(std::path::Path::new(COMMERCE));
        end_hold(&mut h, Shell::end_hold);
        let (_, tx) = host.opens.lock().unwrap().pop().expect("Commerce's opening");
        tx.send(Err(crate::CreateError::Failed { detail: "the folder is gone".into() })).unwrap();
        h.run_steps(3);
        assert!(host.opens.lock().unwrap().is_empty() && h.state().holding.reopen.is_empty(), "{theme:?}: asked once");
    });
}

#[test]
fn a_reopen_that_failed_stays_said_while_the_next_reopen_opens() {
    in_both_appearances(|theme| {
        for read_back in [true, false] {
            let (mut h, host) = saving_harness(Some(commerce()), None);
            h.state_mut().state.theme = theme;
            let library = std::path::PathBuf::from("/tmp/Library.archforge");
            h.state_mut().open_project(crate::Opened { name: "Library".into(), path: library.clone(), ..Default::default() });
            h.run_steps(3);
            let model = Some(rows_now(&h)).filter(|_| read_back);
            h.state_mut().close_tab(1);
            h.state_mut().close_tab(0);
            h.run_steps(2);
            h.state_mut().open_path(std::path::Path::new(COMMERCE));
            h.state_mut().open_path(&library);
            for closing in host.closings.lock().unwrap().drain(..) {
                closing.send(Ok(())).unwrap();
            }
            h.run_steps(3);
            let (_, tx) = host.opens.lock().unwrap().pop().expect("Commerce's opening");
            tx.send(Err(crate::CreateError::Failed { detail: "the folder is gone".into() })).unwrap();
            h.run_steps(3);
            let said = Some("Commerce platform: the folder is gone");
            assert_eq!(h.state().open_error.as_deref(), said, "{theme:?}: said while Library opens");
            let (path, tx) = host.opens.lock().unwrap().pop().expect("Library's opening");
            tx.send(Ok(crate::Opened { name: "Library".into(), path, model, ..Default::default() })).unwrap();
            h.run_steps(3);
            assert_eq!((h.state().tabs.len(), h.state().open_error.as_deref()), (1, said), "{theme:?} {read_back}: and once it has opened");
            add_schema(&mut h, "shop");
            assert_eq!(h.state().open_error, None, "{theme:?} {read_back}: a change of the person's replaces it");
        }
    });
}

#[test]
fn a_reopen_with_no_tab_free_says_which_project() {
    in_both_appearances(|theme| {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        for n in 1..crate::MAX_TABS {
            h.state_mut().open_project(crate::Opened { name: format!("P{n}"), path: format!("/tmp/P{n}.archforge").into(), ..Default::default() });
        }
        h.run_steps(3);
        h.state_mut().close_tab(0);
        h.run_steps(2);
        h.state_mut().open_path(std::path::Path::new(COMMERCE));
        h.state_mut().begin_hold().unwrap();
        h.state_mut().open_path(std::path::Path::new("/tmp/Shop.archforge"));
        host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
        h.run_steps(3);
        end_hold(&mut h, Shell::end_hold);
        let (shop, tx) = host.opens.lock().unwrap().pop().expect("Shop, asked for during the hold");
        tx.send(Ok(crate::Opened { name: "Shop".into(), path: shop, ..Default::default() })).unwrap();
        h.run_steps(3);
        assert_eq!(h.state().tabs.len(), crate::MAX_TABS, "{theme:?}: Shop took the last tab");
        assert_eq!(h.state().open_error.as_deref(), Some("Commerce platform: Close a project to open another"), "{theme:?}");
        assert!(h.state().holding.reopen.is_empty() && host.opens.lock().unwrap().is_empty(), "{theme:?}: nothing more is asked");
    });
}

#[test]
fn openings_after_a_hold_show_open_tabs_while_another_project_opens() {
    in_both_appearances(|theme| {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
        h.run_steps(3);
        h.state_mut().open_path(std::path::Path::new("/tmp/Shop.archforge"));
        h.state_mut().begin_hold().unwrap();
        h.state_mut().open_path(std::path::Path::new(COMMERCE));
        h.state_mut().close_tab(0);
        end_hold(&mut h, Shell::end_hold);
        assert_eq!(*host.closed.lock().unwrap(), [std::path::PathBuf::from(COMMERCE)], "{theme:?}: shown, then closed");
        assert_eq!(host.opens.lock().unwrap().len(), 1, "{theme:?}: Shop is still opening");
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
        h.run_steps(3);
        h.state_mut().open_path(std::path::Path::new("/tmp/Shop.archforge"));
        h.state_mut().begin_hold().unwrap();
        h.state_mut().open_path(std::path::Path::new(COMMERCE));
        end_hold(&mut h, Shell::end_hold);
        assert_eq!((h.state().active, host.opens.lock().unwrap().len()), (Some(0), 1), "{theme:?}: Commerce shows, Shop still opening");
    });
}

#[test]
fn a_project_waiting_for_its_tab_to_close_does_not_open_while_quitting() {
    in_both_appearances(|theme| {
        let (mut h, host) = reopened_while_closing(theme);
        host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
        h.state_mut().request_quit();
        h.run_steps(3);
        assert!(h.state().quit_confirmed() && host.opens.lock().unwrap().is_empty(), "{theme:?}: the window is closing");
        let (mut h, host) = edited_project();
        h.state_mut().state.theme = theme;
        h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
        h.run_steps(3);
        h.state_mut().close_tab(1);
        h.run_steps(2);
        h.state_mut().open_path(std::path::Path::new("/tmp/Library.archforge"));
        h.state_mut().request_quit();
        host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
        h.run_steps(3);
        assert_eq!(h.state().ask, asked_unsaved(COMMERCE), "{theme:?}: the quit asks about Commerce");
        assert!(host.opens.lock().unwrap().is_empty(), "{theme:?}: Library waits while quitting");
        let ours = |h: &Harness<'static, Shell>| h.ctx.repaint_causes().iter().any(|c| c.file.ends_with("ui-egui/src/lib.rs"));
        h.step();
        assert!(!ours(&h), "{theme:?}: only the person's answer moves it on: {:?}", h.ctx.repaint_causes());
        let at = rect_of(&h, "close-ask.cancel").center();
        let button =
            |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        h.input_mut().events.extend([egui::Event::PointerMoved(at), button(true), button(false)]);
        h.step();
        assert!(!h.state().quitting() && host.opens.lock().unwrap().is_empty(), "{theme:?}: called off");
        h.step();
        assert!(ours(&h), "{theme:?}: {:?}", h.ctx.repaint_causes());
        h.run_steps(2);
        assert_eq!(host.opens.lock().unwrap().pop().map(|(p, _)| p), Some("/tmp/Library.archforge".into()));
    });
}

const PICKED: &str = "/Users/robin/Picked";

const PICKS: [crate::Pick; 3] = [crate::Pick::Open, crate::Pick::Pin, crate::Pick::Location];

fn pick_waiting(h: &mut Harness<'static, Shell>, pick: crate::Pick) -> std::sync::mpsc::Sender<Picked> {
    if pick == crate::Pick::Location {
        crate::new_project::open(h.state_mut());
    }
    let (answer, rx) = std::sync::mpsc::channel();
    h.state_mut().ask_pick(pick, || rx);
    h.run_steps(2);
    assert!(h.state().picking.is_some(), "{pick:?}: the pick waits");
    answer
}

fn count_withdrawals(h: &mut Harness<'static, Shell>) -> std::sync::Arc<std::sync::atomic::AtomicUsize> {
    let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = count.clone();
    h.state_mut().services.withdraw_pick = Some(std::sync::Arc::new(move || {
        counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }));
    count
}

fn pick_taken(h: &Harness<'static, Shell>, host: &SavingHost, pick: crate::Pick) -> bool {
    let picked = std::path::Path::new(PICKED);
    match pick {
        crate::Pick::Open => host.opens.lock().unwrap().iter().any(|(p, _)| p == picked),
        crate::Pick::Pin => h.state().state.pinned.iter().any(|p| p == picked),
        crate::Pick::Location => h.state().new_project.as_ref().and_then(|d| d.folder.as_deref()) == Some(picked),
    }
}

#[test]
fn a_folder_pick_that_never_answers_keeps_its_command_on_and_asking_again_takes_its_place() {
    for pick in PICKS {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::<std::sync::mpsc::Sender<Picked>>::new()));
        let (project, folder) = (asked.clone(), asked.clone());
        h.state_mut().services.pick_project = Some(std::sync::Arc::new(move |_| {
            let (tx, rx) = std::sync::mpsc::channel();
            project.lock().unwrap().push(tx);
            rx
        }));
        h.state_mut().services.pick_folder = Some(std::sync::Arc::new(move |_: &str| {
            let (tx, rx) = std::sync::mpsc::channel();
            folder.lock().unwrap().push(tx);
            rx
        }));
        let never = pick_waiting(&mut h, pick);
        let withdrawn = count_withdrawals(&mut h);
        h.run_steps(4);
        match pick {
            crate::Pick::Location => assert!(crate::new_project::can_change(h.state(), false), "{pick:?}: Change… is off"),
            _ => {
                assert!(crate::actions::available(h.state(), crate::actions::OPEN), "{pick:?}: Open project is off");
                assert!(crate::actions::available(h.state(), "home.pin-folder"), "{pick:?}: Pin a folder is off");
            }
        }
        match pick {
            crate::Pick::Open => crate::actions::run(h.state_mut(), crate::actions::OPEN),
            crate::Pick::Pin => crate::actions::run(h.state_mut(), "home.pin-folder"),
            crate::Pick::Location => {
                let change = centre_of(&h, "new-project.location.change");
                press(&mut h, change);
            }
        }
        h.run_steps(2);
        assert_eq!(withdrawn.load(std::sync::atomic::Ordering::SeqCst), 1, "{pick:?}: the old pick is withdrawn from the host once");
        assert!(never.send(Picked::Folder(PICKED.into())).is_err(), "{pick:?}: the old pick is let go");
        let again = asked.lock().unwrap().pop().expect("a pick asked anew");
        h.run_steps(3);
        assert!(!pick_taken(&h, &host, pick), "{pick:?}: taken before the new pick answered");
        again.send(Picked::Folder(PICKED.into())).unwrap();
        h.run_steps(3);
        assert!(pick_taken(&h, &host, pick), "{pick:?}: the new pick's answer is not taken");
    }
}

#[test]
fn a_quit_goes_ahead_while_a_folder_pick_waits_and_lets_the_pick_go() {
    let ways: [(&str, fn(&mut Harness<'static, Shell>)); 4] = [
        ("request_quit", |h| h.state_mut().request_quit()),
        ("the close button", |h| h.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close)),
        ("⌘Q", |h| {
            let modifiers = egui::Modifiers::MAC_CMD.plus(egui::Modifiers::COMMAND);
            h.input_mut().events.push(egui::Event::Key { key: egui::Key::Q, physical_key: None, pressed: true, repeat: false, modifiers });
        }),
        ("a field letting go", |h| h.state_mut().edit.closing = Some(crate::actions::Closing::Asked(crate::actions::Then::Quit))),
    ];
    in_both_appearances(|theme| {
        for ((pick, (way, quit)), in_its_frame) in PICKS.into_iter().flat_map(|p| ways.map(|w| (p, w))).flat_map(|c| [(c, false), (c, true)]) {
            let what = format!("{theme:?}, {pick:?}, {way}, answered in the quit's frame {in_its_frame}");
            let (mut h, host) = saving_harness(Some(commerce()), None);
            h.state_mut().state.theme = theme;
            let answer = pick_waiting(&mut h, pick);
            let withdrawn = count_withdrawals(&mut h);
            quit(&mut h);
            if in_its_frame {
                answer.send(Picked::Folder(PICKED.into())).unwrap();
            }
            h.run_steps(3);
            assert!(h.state().quit_confirmed(), "{what}: the quit goes ahead");
            assert_eq!(withdrawn.load(std::sync::atomic::Ordering::SeqCst), 1, "{what}: the pick is withdrawn from the host once");
            assert!(answer.send(Picked::Folder(PICKED.into())).is_err(), "{what}: the pick is let go");
            h.run_steps(3);
            assert!(!pick_taken(&h, &host, pick), "{what}: the answer does nothing");
        }
    });
}

#[test]
fn a_quit_asking_about_unsaved_changes_holds_a_folder_picks_answer_until_it_is_answered() {
    in_both_appearances(|theme| {
        for (pick, (cancel, meanwhile)) in PICKS.into_iter().flat_map(|p| [(true, false), (true, true), (false, true)].map(|c| (p, c))) {
            let what = format!("{theme:?}, {pick:?}, cancelled {cancel}, answered meanwhile {meanwhile}");
            let (mut h, host) = edited_project();
            h.state_mut().state.theme = theme;
            let answer = pick_waiting(&mut h, pick);
            let withdrawn = count_withdrawals(&mut h);
            h.state_mut().request_quit();
            h.run_steps(2);
            assert_eq!(h.state().ask, asked_unsaved(COMMERCE), "{what}: the quit asks first");
            if meanwhile {
                answer.send(Picked::Folder(PICKED.into())).unwrap();
                h.run_steps(3);
                assert!(!pick_taken(&h, &host, pick), "{what}: the answer waits for the question");
            }
            let at = rect_of(&h, if cancel { "close-ask.cancel" } else { "close-ask.discard" }).center();
            click(&mut h, at);
            h.run_steps(2);
            if cancel {
                assert!(!h.state().quitting() && !h.state().quit_confirmed(), "{what}: the quit is called off");
                if !meanwhile {
                    answer.send(Picked::Folder(PICKED.into())).unwrap();
                }
                h.run_steps(3);
                assert!(pick_taken(&h, &host, pick), "{what}: the answer is taken");
                assert_eq!(withdrawn.load(std::sync::atomic::Ordering::SeqCst), 0, "{what}: nothing withdrawn");
            } else {
                host.closings.lock().unwrap().pop().expect("the project closes without its changes").send(Ok(())).unwrap();
                h.run_steps(3);
                assert!(h.state().quit_confirmed(), "{what}: the quit goes ahead");
                assert!(!pick_taken(&h, &host, pick), "{what}: the answer does nothing");
                assert_eq!(withdrawn.load(std::sync::atomic::Ordering::SeqCst), 1, "{what}: the pick is withdrawn from the host");
            }
        }
    });
}

#[test]
fn a_quit_waiting_for_a_hold_holds_a_folder_picks_answer_and_then_lets_it_go() {
    in_both_appearances(|theme| {
        for pick in PICKS {
            let (mut h, host) = saving_harness(Some(commerce()), None);
            h.state_mut().state.theme = theme;
            let answer = pick_waiting(&mut h, pick);
            h.state_mut().begin_hold().unwrap();
            h.state_mut().request_quit();
            h.run_steps(3);
            answer.send(Picked::Folder(PICKED.into())).unwrap();
            h.run_steps(3);
            assert!(!h.state().quit_confirmed() && !pick_taken(&h, &host, pick), "{theme:?}, {pick:?}: both wait for the hold");
            end_hold(&mut h, Shell::end_hold);
            h.run_steps(3);
            assert!(h.state().quit_confirmed(), "{theme:?}, {pick:?}: the quit goes ahead");
            assert!(!pick_taken(&h, &host, pick), "{theme:?}, {pick:?}: the answer does nothing");
        }
    });
}

#[test]
fn home_sorts_the_recent_projects_by_name_and_shows_them_as_a_gallery() {
    let (mut h, host) = saving_harness(None, None);
    for (name, opened) in [("beta", 3), ("Alpha", 1), ("Gamma", 2)] {
        h.state_mut().state.remember(name, &std::path::PathBuf::from(format!("/tmp/{name}.archforge")), opened);
    }
    h.run_steps(2);
    let first = |h: &mut Harness<'static, Shell>| {
        let at = rect_of(h, "home.recent.0").center();
        click(h, at);
        h.run_steps(2);
        let (path, _tx) = host.opens.lock().unwrap().pop().expect("the first entry asks the host to open its project");
        path
    };
    assert_eq!(first(&mut h), std::path::PathBuf::from("/tmp/beta.archforge"), "the last opened first");
    let at = rect_of(&h, "home.recent.sort").center();
    click(&mut h, at);
    h.run_steps(2);
    let at = rect_of(&h, "home.recent.sort.1").center();
    click(&mut h, at);
    h.run_steps(2);
    assert_eq!(h.state().state.recent_sort, crate::state::RecentSort::Name);
    assert_eq!(first(&mut h), std::path::PathBuf::from("/tmp/Alpha.archforge"));
    let at = rect_of(&h, "home.recent.grid").center();
    click(&mut h, at);
    h.run_steps(2);
    assert_eq!(h.state().state.recent_view, crate::state::RecentView::Gallery);
    let cards = h.state().widgets().iter().filter(|w| w.id.starts_with("home.recent.") && w.kind == "card").count();
    assert_eq!(cards, 3);
    assert_eq!(first(&mut h), std::path::PathBuf::from("/tmp/Alpha.archforge"));
    let saved = serde_json::to_string(&h.state().state).unwrap();
    let read: crate::state::UiState = serde_json::from_str(&saved).unwrap();
    assert_eq!((read.recent_view, read.recent_sort), (crate::state::RecentView::Gallery, crate::state::RecentSort::Name));
}

#[test]
fn a_pinned_folder_is_pinned_from_the_picker_opens_the_project_picker_in_it_and_unpins_from_its_menu() {
    crate::i18n::set_language("en");
    let host = std::sync::Arc::new(SavingHost::default());
    let started_in: std::sync::Arc<std::sync::Mutex<Vec<Option<std::path::PathBuf>>>> = std::sync::Arc::default();
    let seen = started_in.clone();
    let services = Services {
        projects: Some(host.clone()),
        ids: Some(test_ids()),
        pick_project: Some(std::sync::Arc::new(move |start: Option<&std::path::Path>| {
            seen.lock().unwrap().push(start.map(std::path::Path::to_path_buf));
            Picked::at_once(None)
        })),
        pick_folder: Some(std::sync::Arc::new(|_| Picked::at_once(Some(std::path::PathBuf::from("/Users/robin/Work/Models"))))),
        ..Services::default()
    };
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1120.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        Shell::new(services, NOTATIONS, &SCREENS),
    );
    h.run_steps(2);
    let at = rect_of(&h, "home.pin-folder").center();
    click(&mut h, at);
    h.run_steps(2);
    assert_eq!(h.state().state.pinned, [std::path::PathBuf::from("/Users/robin/Work/Models")]);
    let at = rect_of(&h, "home.pin-folder").center();
    click(&mut h, at);
    h.run_steps(2);
    assert_eq!(h.state().state.pinned.len(), 1);
    let at = rect_of(&h, "home.pinned.0").center();
    click(&mut h, at);
    h.run_steps(2);
    assert_eq!(started_in.lock().unwrap().pop(), Some(Some(std::path::PathBuf::from("/Users/robin/Work/Models"))));
    let at = rect_of(&h, "home.pinned.0.more").center();
    click(&mut h, at);
    h.run_steps(2);
    assert!(started_in.lock().unwrap().is_empty(), "the menu button opens no picker");
    let at = rect_of(&h, "home.pinned.0.menu.1").center();
    click(&mut h, at);
    h.run_steps(2);
    assert!(h.state().state.pinned.is_empty());
    assert!(!ids(&h).iter().any(|i| i == "home.pinned.0"));
    let mut state: crate::state::UiState = serde_json::from_str(r#"{"pinned":["/a/Models","relative/x","/a/Models",7,"/"]}"#).unwrap();
    state.sanitize();
    assert_eq!(state.pinned, [std::path::PathBuf::from("/a/Models")]);
}

#[cfg(unix)]
#[test]
fn a_folder_whose_path_is_not_text_is_neither_pinned_nor_listed_and_the_preferences_still_write() {
    use std::os::unix::ffi::OsStrExt as _;
    let odd = std::path::Path::new(std::ffi::OsStr::from_bytes(b"/tmp/odd\xff"));
    let mut state = crate::state::UiState::default();
    state.pin(odd);
    state.remember("Odd", &odd.join("Odd.archforge"), 1);
    assert!(state.pinned.is_empty() && state.recent.is_empty());
    state.pinned.push(odd.to_path_buf());
    state.sanitize();
    assert!(state.pinned.is_empty(), "a preferences file cannot hold one either");
    assert!(serde_json::to_vec(&state).is_ok());
}

#[test]
fn homes_search_finds_projects_and_actions_and_runs_them_from_the_keyboard() {
    let (mut h, host) = saving_harness(None, None);
    for (name, opened) in [("Shop", 2), ("Library", 1)] {
        h.state_mut().state.remember(name, &std::path::PathBuf::from(format!("/tmp/{name}.archforge")), opened);
    }
    h.run_steps(2);
    let results = |h: &Harness<'static, Shell>| ids(h).iter().filter(|i| i.starts_with("home.header.search.result.")).count();
    assert_eq!(results(&h), 0, "closed until asked");
    let at = rect_of(&h, "home.header.search").center();
    click(&mut h, at);
    h.run_steps(2);
    assert!(h.state().home_search.open);
    assert!(results(&h) >= 2 + 4, "{:?}", ids(&h));
    h.event(egui::Event::Text("shop".into()));
    h.run_steps(2);
    assert_eq!(results(&h), 1, "only Shop: {:?}", ids(&h));
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run_steps(2);
    let (path, _tx) = host.opens.lock().unwrap().pop().expect("Enter opened the project");
    assert_eq!(path, std::path::PathBuf::from("/tmp/Shop.archforge"));
    assert!(!h.state().home_search.open, "running a result closes the search");
    key(&mut h, egui::Key::K, egui::Modifiers::COMMAND);
    h.run_steps(2);
    assert!(h.state().home_search.open);
    h.event(egui::Event::Text("dark".into()));
    h.run_steps(2);
    assert_eq!(results(&h), 1);
    key(&mut h, egui::Key::Enter, egui::Modifiers::SHIFT);
    h.run_steps(2);
    assert!(h.state().state.theme.is_dark());
    key(&mut h, egui::Key::K, egui::Modifiers::COMMAND);
    h.run_steps(2);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    h.run_steps(1);
    assert_eq!(h.state().home_search.highlight, 2);
    key(&mut h, egui::Key::ArrowUp, egui::Modifiers::NONE);
    h.run_steps(1);
    assert_eq!(h.state().home_search.highlight, 1);
    let enter = NOT_ALONE[2..].iter().map(|m| (egui::Key::Enter, *m));
    for (k, more) in [egui::Key::ArrowDown, egui::Key::Escape].into_iter().flat_map(|k| NOT_ALONE.map(|m| (k, m))).chain(enter) {
        key(&mut h, k, more);
        let search = &h.state().home_search;
        assert!(search.open && search.highlight == 1 && host.opens.lock().unwrap().is_empty(), "{k:?} with {more:?}");
    }
    h.event(egui::Event::Text("zzz".into()));
    h.run_steps(2);
    assert_eq!(results(&h), 0, "no matches");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    h.run_steps(2);
    assert!(!h.state().home_search.open && h.state().home_search.query.is_empty());
}

#[test]
fn homes_search_finds_the_projects_in_the_pinned_folders_one_search_at_a_time_and_opens_them() {
    crate::i18n::set_language("en");
    let host = std::sync::Arc::new(SavingHost::default());
    type Pending = (std::sync::mpsc::Sender<Vec<crate::FoundProject>>, Box<dyn Fn() + Send>);
    let asked: std::sync::Arc<std::sync::Mutex<Vec<Vec<std::path::PathBuf>>>> = std::sync::Arc::default();
    let pending: std::sync::Arc<std::sync::Mutex<Vec<Pending>>> = std::sync::Arc::default();
    let (seen, waiting) = (asked.clone(), pending.clone());
    let services = Services {
        projects: Some(host.clone()),
        ids: Some(test_ids()),
        pick_project: Some(std::sync::Arc::new(|_| Picked::at_once(None))),
        find_projects: Some(std::sync::Arc::new(move |folders: Vec<std::path::PathBuf>, wake: Box<dyn Fn() + Send>| {
            seen.lock().unwrap().push(folders);
            let (tx, rx) = std::sync::mpsc::channel();
            waiting.lock().unwrap().push((tx, wake));
            rx
        })),
        ..Services::default()
    };
    let mut shell = Shell::new(services, NOTATIONS, &SCREENS);
    shell.state.pin(std::path::Path::new("/Users/robin/Work"));
    shell.state.remember("Shop", std::path::Path::new("/tmp/Shop.archforge"), 1);
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1120.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        shell,
    );
    h.run_steps(2);
    for _ in 0..3 {
        key(&mut h, egui::Key::K, egui::Modifiers::COMMAND);
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    }
    key(&mut h, egui::Key::K, egui::Modifiers::COMMAND);
    h.run_steps(2);
    assert_eq!(asked.lock().unwrap().as_slice(), [vec![std::path::PathBuf::from("/Users/robin/Work")]], "one search of the pinned folders");
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(h.state().home_search.highlight, 1);
    let (tx, wake) = pending.lock().unwrap().pop().unwrap();
    tx.send(vec![
        crate::FoundProject { path: "/Users/robin/Work/Client/Billing.archforge".into(), folder: 0, within: vec!["Client".into()] },
        crate::FoundProject { path: "/tmp/Shop.archforge".into(), folder: 0, within: vec![] },
    ])
    .unwrap();
    wake();
    h.run_steps(2);
    assert_eq!(h.state().home_search.highlight, 2, "Shop, Billing, then the pinned folder highlighted");
    let results = |h: &Harness<'static, Shell>| ids(h).iter().filter(|i| i.starts_with("home.header.search.result.")).count();
    h.event(egui::Event::Text("billing".into()));
    h.run_steps(2);
    assert_eq!(results(&h), 1, "{:?}", ids(&h));
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    key(&mut h, egui::Key::K, egui::Modifiers::COMMAND);
    h.run_steps(2);
    h.event(egui::Event::Text("shop".into()));
    h.run_steps(2);
    assert_eq!(results(&h), 1, "Shop once: {:?}", ids(&h));
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    key(&mut h, egui::Key::K, egui::Modifiers::COMMAND);
    h.run_steps(2);
    h.event(egui::Event::Text("client bill".into()));
    h.run_steps(2);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run_steps(2);
    let (path, _tx) = host.opens.lock().unwrap().pop().expect("Enter opened the project found");
    assert_eq!(path, std::path::PathBuf::from("/Users/robin/Work/Client/Billing.archforge"));
    assert_eq!(asked.lock().unwrap().len(), 2, "each opening after an answer searches again");
}

#[test]
fn homes_search_shows_the_whole_folders_of_a_project_as_far_as_the_window_goes() {
    crate::i18n::set_language("en");
    [false, true].into_iter().for_each(homes_search_cuts_folders_at_their_front);
}

fn homes_search_cuts_folders_at_their_front(recent: bool) {
    let within: Vec<String> =
        ["Clients of the northern region", "Libraries and archives", "Interlibrary loans", "Models of the year"].map(String::from).into();
    let found = crate::FoundProject { path: "/Users/robin/Work/a/b/c/d/Billing.archforge".into(), folder: 0, within: within.clone() };
    let services = Services {
        find_projects: Some(std::sync::Arc::new(move |_: Vec<std::path::PathBuf>, _: Box<dyn Fn() + Send>| {
            let (tx, rx) = std::sync::mpsc::channel();
            tx.send(vec![found.clone()]).unwrap();
            rx
        })),
        projects_folder: recent.then(|| crate::Folder {
            path: "/Users/robin/Work/a".into(),
            names: std::iter::once("Work".to_string()).chain(within.clone()).collect(),
        }),
        ..Services::default()
    };
    let mut shell = Shell::new(services, NOTATIONS, &SCREENS);
    if recent {
        shell.state.remember("Billing", std::path::Path::new("/Users/robin/Work/a/b/c/d/Billing.archforge"), 1);
    } else {
        shell.state.pin(std::path::Path::new("/Users/robin/Work"));
    }
    let mut h = harness_over(shell);
    h.set_size(egui::vec2(1280.0, 800.0));
    h.run_steps(2);
    key(&mut h, egui::Key::K, egui::Modifiers::COMMAND);
    h.run_steps(2);
    h.event(egui::Event::Text("billing".into()));
    h.run_steps(3);
    let whole = format!("Work / {}", within.join(" / "));
    let row = "home.header.search.result.0";
    let in_row = |h: &Harness<'static, Shell>| texts_in(h, rect_of(h, row)).into_iter().map(|(text, _)| text).collect::<Vec<_>>();
    assert!(in_row(&h).contains(&whole), "{:?}", in_row(&h));
    let (wide, field) = (rect_of(&h, row), rect_of(&h, "home.header.search"));
    assert!(wide.width() > 420.0 && (wide.right() + 4.0 - field.right()).abs() < 0.1, "{wide:?} under {field:?}");
    h.set_size(egui::vec2(640.0, 400.0));
    h.run_steps(3);
    let narrow = rect_of(&h, row);
    assert!(narrow.left() >= 12.0 && narrow.width() < wide.width(), "{narrow:?}");
    let texts = in_row(&h);
    assert!(!texts.contains(&whole) && texts.iter().any(|text| text.starts_with("… / ") && text.ends_with("Models of the year")), "{texts:?}");
    let before = painted_times(&h, &whole);
    h.event(egui::Event::PointerMoved(narrow.center()));
    (0..90).for_each(|_| h.step());
    assert_eq!(painted_times(&h, &whole), before + 1, "whole where the pointer rests: {:?}", painted(&h));
}

#[test]
fn the_app_icon_is_read_and_averaged_down_with_clean_clear_edges() {
    let src = [255, 0, 0, 255, 0, 0, 255, 255, 0, 255, 0, 0, 0, 255, 0, 0];
    assert_eq!(crate::ux::scale_rgba(&src, 2, 1), [128, 0, 128, 128], "colour and coverage kept, a clear pixel's colour left out");
    let mark = crate::ux::app_icon_rgba(56).expect("the picture built in reads");
    assert_eq!(mark.len(), 56 * 56 * 4);
    assert!(mark[(28 * 56 + 5) * 4 + 3] > 200, "the tile fills the mark's square");
    assert!(crate::ux::app_icon_rgba(4096).is_none(), "never scaled up");
}

#[test]
fn at_most_eight_projects_open_at_once() {
    let (mut h, host) = saving_harness(None, Some("/tmp/Ninth.archforge"));
    for i in 0..crate::MAX_TABS {
        h.state_mut().open_project(crate::Opened { name: format!("P{i}"), path: format!("/tmp/P{i}.archforge").into(), ..Default::default() });
    }
    h.run_steps(2);
    assert_eq!(h.state().tabs.len(), crate::MAX_TABS);
    assert!(!h.state().can_open_project(), "a ninth waits for a tab to close");
    h.state_mut().close_tab(3);
    assert!(!h.state().can_open_project(), "not before the project has closed");
    host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
    h.run_steps(2);
    assert!(h.state().can_open_project());
}

#[test]
fn a_save_of_the_project_open_before_never_marks_the_next_one_saved() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    add_schema(&mut h, "shop");
    h.state_mut().save();
    let late = host.saves.lock().unwrap().pop().unwrap();
    h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
    h.run_steps(2);
    assert!(!h.state().is_saving());
    add_schema(&mut h, "books");
    let _ = late.send(Ok(true));
    h.run_steps(2);
    assert!(dirty(&h), "the old project's save answers for it alone");
}

#[test]
fn every_ui_state_field_is_read() {
    let value = serde_json::to_value(UiState::default()).unwrap();
    let fields: Vec<&String> = value.as_object().unwrap().keys().collect();
    let mut sources = String::new();
    fn collect(dir: &std::path::Path, sources: &mut String) {
        for entry in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
            let path = entry.path();
            if path.is_dir() {
                collect(&path, sources);
            } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("state.rs") && !path.ends_with("tests.rs") {
                sources.push_str(&std::fs::read_to_string(path).unwrap());
            }
        }
    }
    collect(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut sources);
    let unread: Vec<_> = fields.iter().filter(|f| !sources.contains(&format!(".{f}"))).collect();
    assert!(unread.is_empty(), "UI state fields nothing reads: {unread:?}");
}

fn framed_context() -> egui::Context {
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(Default::default(), |_| {});
    out.textures_delta.clear();
    ctx
}

mod installed_fonts {
    use std::sync::Arc;
    use std::time::Duration;

    use super::*;
    use crate::fonts::{FontEntry, FontSource};
    use crate::i18n;

    fn bytes(key: &str) -> Vec<u8> {
        let defs = egui::FontDefinitions::default();
        match key {
            "broken" => (*defs.font_data["Hack"].font).as_ref()[..40].to_vec(),
            key => (*defs.font_data[key].font).as_ref().to_vec(),
        }
    }

    fn frame(s: &mut Shell, ctx: &egui::Context) -> Vec<egui::ViewportCommand> {
        let input =
            egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            s.logic(ui.ctx());
            s.ui(ui);
        });
        out.textures_delta.clear();
        out.viewport_output.remove(&egui::ViewportId::ROOT).map(|v| v.commands).unwrap_or_default()
    }

    struct Panicking;

    impl FontSource for Panicking {
        fn scan(&self, _cap: u64) -> Vec<FontEntry> {
            panic!("a scan that fails");
        }
        fn read(&self, _entry: &FontEntry, _cap: u64) -> Result<Vec<u8>, String> {
            Err("never read".into())
        }
    }

    #[test]
    fn a_scan_that_panics_leaves_nothing_to_wait_for() {
        let mut s = Shell::new(Services::default(), NOTATIONS, &SCREENS);
        s.services.fonts = Some(Arc::new(Panicking));
        let ctx = framed_context();
        frame(&mut s, &ctx);
        s.fonts.wait(&ctx, Duration::from_secs(5));
        assert!(s.fonts.fallback_order().is_empty());
        assert!(s.fonts.settled(&ctx), "the scan reported: nothing in flight");
    }

    struct Scripts(Vec<(&'static str, Vec<u8>)>);

    impl FontSource for Scripts {
        fn scan(&self, _cap: u64) -> Vec<FontEntry> {
            self.0
                .iter()
                .map(|(family, b)| FontEntry {
                    families: vec![family.to_string()],
                    post_script: String::new(),
                    weight: 400,
                    italic: false,
                    stretch: 5,
                    key: family.to_string(),
                    index: 0,
                    len: b.len() as u64,
                })
                .collect()
        }
        fn read(&self, entry: &FontEntry, _cap: u64) -> Result<Vec<u8>, String> {
            self.0.iter().find(|(f, _)| *f == entry.key).map(|(_, b)| b.clone()).ok_or_else(|| "gone".to_string())
        }
    }

    fn scripted(source: Scripts) -> (Shell, egui::Context) {
        let mut s = Shell::new(Services::default(), NOTATIONS, &SCREENS);
        s.services.fonts = Some(Arc::new(source));
        let ctx = framed_context();
        frame(&mut s, &ctx);
        s.fonts.wait(&ctx, Duration::from_secs(5));
        (s, ctx)
    }

    fn until(s: &mut Shell, ctx: &egui::Context, done: impl Fn(&Shell) -> bool) {
        for _ in 0..500 {
            frame(s, ctx);
            s.fonts.wait(ctx, Duration::from_millis(10));
            if done(s) {
                frame(s, ctx);
                return;
            }
        }
        panic!("the fallback fonts did not settle: {:?}", s.fonts.fallback_order());
    }

    fn proportional(ctx: &egui::Context) -> Vec<String> {
        ctx.fonts(|f| f.definitions().families[&egui::FontFamily::Proportional].clone())
    }

    #[test]
    fn an_installed_cjk_family_goes_behind_every_family_in_the_order_the_language_wants() {
        let hack = bytes("Hack");
        let (mut s, ctx) = scripted(Scripts(vec![("Hiragino Sans", hack.clone()), ("Noto Sans CJK SC", hack.clone()), ("Hack", hack)]));
        s.state.language = "en".into();
        i18n::set_language("en");
        until(&mut s, &ctx, |s| s.fonts.fallback_order().len() == 1);
        assert_eq!(s.fonts.fallback_order(), ["fallback:Noto Sans CJK SC"]);
        let chain = proportional(&ctx);
        assert_eq!(chain.last().map(String::as_str), Some("fallback:Noto Sans CJK SC"), "{chain:?}");
        assert_eq!(chain.first().map(String::as_str), Some("Ubuntu-Light"), "the bundled face still draws Latin text");
        assert_eq!(ctx.fonts(|f| f.definitions().families[&egui::FontFamily::Monospace].last().cloned()), Some("fallback:Noto Sans CJK SC".into()));
        s.state.language = "ja".into();
        i18n::set_language("ja");
        until(&mut s, &ctx, |s| s.fonts.fallback_order().len() == 2);
        assert_eq!(s.fonts.fallback_order(), ["fallback:Hiragino Sans", "fallback:Noto Sans CJK SC"]);
        let chain = proportional(&ctx);
        assert_eq!(chain[chain.len() - 2..], ["fallback:Hiragino Sans".to_string(), "fallback:Noto Sans CJK SC".to_string()], "{chain:?}");
        s.state.language = "zh-Hans".into();
        i18n::set_language("zh-Hans");
        until(&mut s, &ctx, |s| s.fonts.fallback_order().first().is_some_and(|k| k == "fallback:Noto Sans CJK SC"));
        assert_eq!(s.fonts.fallback_order(), ["fallback:Noto Sans CJK SC", "fallback:Hiragino Sans"]);
        assert_eq!(s.fonts.in_flight(), 0);
        let data = ctx.fonts(|f| f.definitions().font_data.clone());
        for family in ["Hiragino Sans", "Noto Sans CJK SC"] {
            assert_ne!(data[&format!("fallback:{family}")].tweak.y_offset_factor, 0.0, "{family} as a fallback sits on the bundled baseline");
            assert_eq!(data.keys().filter(|k| k.ends_with(family)).count(), 1, "{family} once: {:?}", data.keys());
        }
        let shift = crate::fonts::baseline_shift(&bytes("Hack"), 0, &bytes("Ubuntu-Light"), 0);
        assert_eq!(data["fallback:Hiragino Sans"].tweak.y_offset_factor, shift);
        assert_eq!(
            crate::fonts::baseline_shift(&bytes("Ubuntu-Light"), 0, &bytes("Ubuntu-Light"), 0),
            0.0,
            "a face on its own baseline moves nowhere"
        );
        assert_eq!(crate::fonts::baseline_shift(b"not a font", 0, &bytes("Ubuntu-Light"), 0), 0.0);
        assert_eq!((s.fonts.unserved("ja"), s.fonts.unserved("zh-Hans"), s.fonts.take_notice()), (None, None, None));
        s.state.language = "en".into();
        i18n::set_language("en");
    }

    #[test]
    fn without_an_installed_cjk_family_nothing_is_asked_for_and_the_fonts_settle() {
        let (mut s, ctx) = scripted(Scripts(vec![("Hack", bytes("Hack"))]));
        s.state.language = "ja".into();
        i18n::set_language("ja");
        for _ in 0..3 {
            frame(&mut s, &ctx);
        }
        assert!(s.fonts.fallback_order().is_empty());
        assert_eq!(s.fonts.in_flight(), 0);
        assert!(s.fonts.settled(&ctx), "a screenshot does not wait for a font that is not there");
        use crate::fonts::Unserved;
        assert_eq!(
            (s.fonts.unserved("ja"), s.fonts.unserved("zh-Hans"), s.fonts.unserved("de")),
            (Some(Unserved::NoneInstalled), Some(Unserved::NoneInstalled), None)
        );
        assert_eq!(s.font_notices, [crate::fonts::unserved_message("ja")]);
        assert!(s.font_notices[0].starts_with("日本語 (ja) needs a font"), "{}", s.font_notices[0]);
        frame(&mut s, &ctx);
        assert_eq!(s.font_notices.len(), 1, "once");
        let (mut s, ctx) = scripted(Scripts(vec![("Noto Sans CJK SC", bytes("broken"))]));
        until(&mut s, &ctx, |s| s.fonts.in_flight() == 0 && s.fonts.unserved("zh-Hans").is_some());
        assert_eq!(s.fonts.unserved("zh-Hans"), Some(Unserved::Refused));
        let mut web = Shell::new(Services::default(), NOTATIONS, &SCREENS);
        let ctx = framed_context();
        frame(&mut web, &ctx);
        assert_eq!(web.fonts.unserved("ja"), Some(Unserved::NoSource));
        let (mut s, ctx) = scripted(Scripts(vec![("PingFang SC", bytes("broken")), ("Hiragino Sans GB", bytes("Hack"))]));
        s.state.language = "en".into();
        i18n::set_language("en");
        until(&mut s, &ctx, |s| !s.fonts.fallback_order().is_empty());
        assert_eq!(s.fonts.fallback_order(), ["fallback:Hiragino Sans GB"]);
    }

    #[test]
    fn the_cjk_fallbacks_draw_every_character_of_the_japanese_and_chinese_catalogues() {
        let Some(dir) = std::env::var_os("CRAFT_FONTS_DIR").map(std::path::PathBuf::from) else {
            println!("CRAFT_FONTS_DIR is not set: the CJK glyph test is skipped");
            return;
        };
        let read = |rel: &str| std::fs::read(dir.join(rel));
        let (Ok(jp), Ok(sc)) = (read("fonts/biz-ud-pgothic/BIZUDPGothic-Regular.ttf"), read("fonts/noto-sans-cjk-sc/NotoSansCJKsc-Regular.otf"))
        else {
            println!("the fonts input lacks its Japanese or Chinese face: the CJK glyph test is skipped");
            return;
        };
        let (mut s, ctx) = scripted(Scripts(vec![("BIZ UDPGothic", jp), ("Noto Sans CJK SC", sc)]));
        for code in ["ja", "zh-Hans"] {
            i18n::set_language(code);
            until(&mut s, &ctx, |s| !s.fonts.fallback_order().is_empty());
            let text =
                [archforge_shell_api::i18n::CATALOGUES, i18n::CATALOGUES].map(|table| table.iter().find(|c| c.code == code).unwrap().text).concat();
            let mut wanted: std::collections::BTreeSet<char> = text
                .lines()
                .filter(|l| !l.starts_with('#'))
                .flat_map(|l| l.split('\t').nth(3).unwrap_or_default().chars().collect::<Vec<_>>())
                .collect();
            wanted.extend(i18n::LANGUAGES.iter().flat_map(|l| l.native_name.chars()));
            let missing: Vec<char> = ctx.fonts_mut(|f| {
                let covered = f.characters(&egui::FontFamily::Proportional).clone();
                wanted.iter().copied().filter(|c| !c.is_whitespace() && !covered.contains_key(c)).collect()
            });
            assert!(missing.is_empty(), "{code}: {} character(s) drawn as boxes: {missing:?}", missing.len());
        }
        s.state.language = "en".into();
        i18n::set_language("en");
    }
}

#[test]
fn the_bundled_faces_draw_every_character_of_the_latin_script_catalogues() {
    let ctx = framed_context();
    ctx.set_fonts(crate::fonts::definitions());
    let mut out = ctx.run_ui(Default::default(), |_| {});
    out.textures_delta.clear();
    for lang in crate::i18n::LANGUAGES.iter().filter(|l| !matches!(l.code, "ja" | "zh-Hans")) {
        let text = [archforge_shell_api::i18n::CATALOGUES, crate::i18n::CATALOGUES]
            .map(|table| table.iter().find(|c| c.code == lang.code).unwrap().text)
            .concat();
        let mut wanted: std::collections::BTreeSet<char> =
            text.lines().filter(|l| !l.starts_with('#')).flat_map(|l| l.split('\t').nth(3).unwrap_or_default().chars().collect::<Vec<_>>()).collect();
        wanted.extend(lang.native_name.chars());
        let missing: Vec<char> = ctx.fonts_mut(|f| {
            let covered = f.characters(&egui::FontFamily::Proportional).clone();
            wanted.iter().copied().filter(|c| !matches!(c, ' ' | '\u{202F}') && !covered.contains_key(c)).collect()
        });
        assert!(missing.is_empty(), "{}: {missing:?}", lang.code);
    }
}

fn workspace_harness(theme: ThemeKind, size: egui::Vec2) -> Harness<'static, Shell> {
    workspace_harness_checking(theme, size, only_what_every_kind_and_notation_is_asked)
}

fn workspace_harness_checking(theme: ThemeKind, size: egui::Vec2, check: fn()) -> Harness<'static, Shell> {
    crate::i18n::set_language("en");
    let mut shell = Shell::new(Services { ids: Some(test_ids()), ..Services::default() }, NOTATIONS, &SCREENS);
    shell.state.theme = theme;
    shell.open_project(crate::Opened { name: "Commerce platform".into(), path: "/tmp/Commerce platform.archforge".into(), ..Default::default() });
    let mut h = Harness::builder().with_size(size).with_step_dt(1.0 / 60.0).with_max_steps(32).build_ui_state(
        move |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
            check();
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

fn open_file_with(h: &mut Harness<'static, Shell>, key: egui::Key, modifiers: egui::Modifiers, pointer: bool) {
    let (at, primary, none) = (rect_of(h, "strip.menu.file").center(), egui::PointerButton::Primary, egui::Modifiers::NONE);
    let click = if pointer {
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: primary, pressed: true, modifiers: none });
        h.step();
        egui::Event::PointerButton { pos: at, button: primary, pressed: false, modifiers: none }
    } else {
        let (action, target_tree) = (egui::accesskit::Action::Click, egui::accesskit::TreeId::ROOT);
        let target_node = crate::widgets::egui_id("strip.menu.file").accesskit_id();
        egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest { action, target_tree, target_node, data: None })
    };
    let press = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
    h.input_mut().events.extend([click, press(true), press(false)]);
    h.step();
    assert_eq!(h.state().menu_bar.open, Some("file"), "the click opened the bar's File menu");
}

fn menu_ids(h: &Harness<'static, Shell>) -> Vec<String> {
    ids(h).into_iter().filter(|i| i.starts_with("strip.menu.")).collect()
}

#[test]
fn the_bar_is_drawn_when_told_and_opens_a_menu_at_the_designs_sizes() {
    for (theme, project) in [(ThemeKind::Light, false), (ThemeKind::Dark, false), (ThemeKind::Light, true), (ThemeKind::Dark, true)] {
        let mut h = menu_harness(theme, project);
        h.state_mut().in_window_menu = false;
        h.run();
        assert!(menu_ids(&h).is_empty(), "{theme:?}: no bar on macOS");
        h.state_mut().in_window_menu = true;
        h.run();
        let (file, help, mid) = (rect_of(&h, "strip.menu.file"), rect_of(&h, "strip.menu.help"), rect_of(&h, "strip.theme").center().y);
        assert_eq!(
            menu_ids(&h),
            ["strip.menu.file", "strip.menu.edit", "strip.menu.view", "strip.menu.model", "strip.menu.versions", "strip.menu.help"],
            "{theme:?}"
        );
        assert!(
            file.left() >= rect_of(&h, "strip.open-project").right() && file.height() == 24.0 && help.left() > file.right() && file.center().y == mid,
            "{theme:?}"
        );
        click_menu(&mut h, "strip.menu.file");
        let want = ["file.new", "file.open", "file.close", "file.save", "file.generate", "app.settings", "app.quit"]
            .map(|id| format!("strip.menu.row.{id}"));
        assert_eq!(menu_ids(&h)[6..], want, "{theme:?}");
        let rows = want.each_ref().map(|id| rect_of(&h, id));
        assert!(rows.iter().all(|r| r.width() == 292.0 && r.height() == 30.0 && r.left() == file.left() + 4.0), "{theme:?}");
        assert_eq!(rows[0].top(), mid + 16.0 + 4.0, "{theme:?}: under the strip, inside the padding");
        let gaps: Vec<f32> = rows.windows(2).map(|pair| pair[1].top() - pair[0].bottom()).collect();
        assert_eq!(gaps, [0.0, 0.0, 9.0, 9.0, 9.0, 9.0], "{theme:?}: one divider between groups");
    }
}

#[test]
fn the_bar_in_the_window_says_its_systems_words() {
    use egui_kittest::kittest::Queryable;
    in_both_appearances(|theme| {
        let mut h = menu_harness(theme, false);
        h.state_mut().state.language = "de".into();
        h.run();
        click_menu(&mut h, "strip.menu.file");
        assert_eq!(crate::actions::file_title(h.state()), "Datei", "{theme:?}");
        assert!(h.query_by_label("Datei").is_some() && h.query_by_label("Ablage").is_none(), "{theme:?}: the title");
        assert!(h.query_by_label("Beenden").is_some() && h.query_by_label("Archforge beenden").is_none(), "{theme:?}: Exit");
    });
}

fn underlines(h: &Harness<'static, Shell>, rects: &[egui::Rect]) -> usize {
    let inside = |left: f32, right: f32, y: f32| rects.iter().any(|r| r.contains(egui::pos2((left + right) / 2.0, y)));
    level_lines(h).into_iter().filter(|(left, right, y, ..)| right - left < 12.0 && inside(*left, *right, *y)).count()
}

#[test]
fn a_letter_cut_from_its_label_is_not_underlined() {
    let h = harness(ThemeKind::Light);
    let mut out = h.ctx.run_ui(egui::RawInput::default(), |ui| {
        let (paint, at) = (ui.painter(), egui::pos2(0.0, 0.0));
        let text = crate::ux::galley(paint, "Generate every diagram", crate::ux::types::SMALL, crate::ux::LIGHT.text, Some(60.0));
        let glyphs: Vec<char> = text.rows.iter().flat_map(|r| r.glyphs.iter().map(|g| g.chr)).collect();
        assert_eq!(glyphs.last(), Some(&'…'), "cut: {glyphs:?}");
        for index in [glyphs.len() - 1, glyphs.len() + 3, 0] {
            crate::ux::underline_char(paint, at, &text, index, crate::ux::types::SMALL, crate::ux::LIGHT.text);
        }
    });
    out.textures_delta.clear();
    let lines = out.shapes.iter().filter(|c| matches!(c.shape, egui::Shape::LineSegment { .. })).count();
    assert_eq!(lines, 1, "only the first character's");
}

#[test]
fn the_letters_are_underlined_while_alt_is_held_or_the_keys_walk_a_menu() {
    use egui::Modifiers;
    use egui_kittest::kittest::{NodeT, Queryable};
    in_both_appearances(|theme| {
        let mut h = menu_harness(theme, false);
        let titles =
            |h: &Harness<'static, Shell>| ["file", "edit", "view", "model", "versions", "help"].map(|g| rect_of(h, &format!("strip.menu.{g}")));
        let held = |h: &mut Harness<'static, Shell>, modifiers: Modifiers| {
            h.event(egui::Event::ModifiersChanged(modifiers));
            h.run();
            underlines(h, &titles(h))
        };
        assert_eq!(held(&mut h, Modifiers::NONE), 0, "{theme:?}: hidden until asked for");
        assert_eq!(held(&mut h, Modifiers::ALT), 6, "{theme:?}: Alt shows every title's");
        let alt_gr = Modifiers { alt: true, ctrl: true, command: true, ..Modifiers::NONE };
        assert_eq!(held(&mut h, alt_gr), 0, "{theme:?}: Ctrl+Alt, as AltGr comes, is not Alt");
        assert_eq!(held(&mut h, Modifiers::NONE), 0, "{theme:?}");
        key(&mut h, egui::Key::F10, Modifiers::NONE);
        let rows: Vec<egui::Rect> = menu_ids(&h).iter().filter(|i| i.starts_with("strip.menu.row.")).map(|i| rect_of(&h, i)).collect();
        assert_eq!((underlines(&h, &titles(&h)), underlines(&h, &rows)), (6, rows.len()), "{theme:?}: the keys walk File");
        let key_of = |name: &str| h.get_by_label(name).accesskit_node().data().access_key().map(str::to_string);
        assert_eq!([key_of("File"), key_of("Help"), key_of("Exit")], [Some("F".into()), Some("H".into()), Some("X".into())], "{theme:?}");
        for at in [rows[0].center(), rows[0].center() + egui::vec2(4.0, 0.0)] {
            h.event(egui::Event::PointerMoved(at));
        }
        h.run();
        assert_eq!(underlines(&h, &rows), 0, "{theme:?}: the pointer takes the menu, and the letters go");
    });
}

#[test]
fn the_letters_go_when_the_keys_menu_closes() {
    use egui::{Key, Modifiers};
    in_both_appearances(|theme| {
        let closes: [(&str, fn(&mut Harness<'static, Shell>)); 5] = [
            ("Esc", |h| key(h, Key::Escape, Modifiers::NONE)),
            ("F10", |h| key(h, Key::F10, Modifiers::NONE)),
            ("Enter on Help's About", |h| {
                key(h, Key::ArrowLeft, Modifiers::NONE);
                key(h, Key::Enter, Modifiers::NONE);
            }),
            ("a press elsewhere", |h| click(h, egui::pos2(800.0, 500.0))),
            ("the window losing the focus", |h| {
                h.event(egui::Event::WindowFocused(false));
                h.run();
            }),
        ];
        for (how, close) in closes {
            let mut h = menu_harness(theme, false);
            let titles = ["file", "edit", "view", "model", "versions", "help"].map(|g| rect_of(&h, &format!("strip.menu.{g}")));
            key(&mut h, Key::F10, Modifiers::NONE);
            key(&mut h, Key::ArrowDown, Modifiers::NONE);
            assert_eq!(underlines(&h, &titles), 6, "{theme:?}: the keys walk File");
            close(&mut h);
            h.run();
            assert!(h.state().menu_bar.open.is_none(), "{theme:?}: {how} closed the menu");
            assert_eq!(underlines(&h, &titles), 0, "{theme:?}: {how} took the letters away");
        }
    });
}

#[test]
fn a_row_runs_its_action_and_a_row_off_takes_no_click() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = menu_harness(theme, false);
        click_menu(&mut h, "strip.menu.file");
        click_menu(&mut h, "strip.menu.row.file.save");
        assert!(h.state().menu_bar.open.is_some() && h.state().settings.is_none(), "{theme:?}: Home has nothing to save");
        click_menu(&mut h, "strip.menu.row.app.settings");
        assert!(h.state().menu_bar.open.is_none() && h.state().settings.is_some(), "{theme:?}: it ran and closed");
    }
}

#[test]
fn a_chosen_close_closes_the_project_it_was_chosen_on() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = menu_harness(theme, true);
        let (answer, opening) = std::sync::mpsc::channel();
        answer.send(Ok(crate::Opened { name: "Other".into(), path: "/tmp/Other.archforge".into(), ..Default::default() })).unwrap();
        h.state_mut().menu_bar.chosen = Some(crate::actions::CLOSE);
        h.state_mut().opening = Some(opening);
        h.run();
        assert_eq!(h.state().tabs.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Other"], "{theme:?}");
    }
}

#[test]
fn a_click_moves_the_menu_or_closes_it() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = menu_harness(theme, true);
        click_menu(&mut h, "strip.menu.file");
        click_menu(&mut h, "strip.menu.help");
        assert_eq!((h.state().menu_bar.open, &menu_ids(&h)[6..]), (Some("help"), &["strip.menu.row.app.about".to_string()][..]), "{theme:?}");
        click_menu(&mut h, "strip.menu.help");
        assert_eq!(h.state().menu_bar.open, None, "{theme:?}");
    }
}

fn strip_row_in_sight(h: &Harness<'static, Shell>, id: &str) -> Option<f32> {
    let r = h.state().widgets().iter().find(|w| w.id == format!("strip.menu.row.{id}")).map(|w| (w.rect[1], w.rect[3]))?;
    let bottom = h.ctx.content_rect().bottom() - 8.0 - 4.0;
    (r.1 <= bottom && r.1 - r.0 >= crate::ux::types::SMALL.line && strip_row_said(h, id)).then_some(r.0)
}

fn strip_row_said(h: &Harness<'static, Shell>, id: &str) -> bool {
    use egui_kittest::kittest::{Queryable, by};
    let node = crate::widgets::egui_id(&format!("strip.menu.row.{id}")).accesskit_id();
    h.query_all(by().predicate(|n| n.locate().0 == node)).count() == 1
}

fn strip_rows_said_unseen(h: &Harness<'static, Shell>, top: f32) -> Vec<&'static str> {
    let bottom = h.ctx.content_rect().bottom() - 8.0 - 4.0;
    let shown = |id: &str| {
        let w = h.state().widgets().iter().find(|w| w.id == format!("strip.menu.row.{id}"));
        w.is_some_and(|w| w.rect[3].min(bottom) - w.rect[1].max(top) > 0.0)
    };
    crate::view_menu::VIEW_MENU.concat().into_iter().filter(|id| strip_row_said(h, id) && !shown(id)).collect()
}

fn strip_scroll(h: &Harness<'static, Shell>) -> Option<(String, f32)> {
    h.state().panels.menu_scroll.clone().filter(|(of, _)| of.starts_with("strip.menu."))
}

fn strip_wheel(h: &mut Harness<'static, Shell>, at: Option<egui::Pos2>, dy: f32, ticks: usize) {
    if let Some(at) = at {
        h.event(egui::Event::PointerMoved(at));
        h.run();
    }
    for _ in 0..ticks {
        let (unit, modifiers, phase, source) =
            (egui::MouseWheelUnit::Point, egui::Modifiers::NONE, egui::TouchPhase::Move, egui::MouseWheelSource::Wheel);
        h.event(egui::Event::MouseWheel { unit, delta: egui::vec2(0.0, dy), modifiers, phase, source });
        h.run_steps(30);
    }
}

#[test]
fn a_menu_longer_than_the_window_scrolls_to_every_row() {
    use egui::Key::{ArrowDown, ArrowUp, Enter};
    let (first, last) = ("view.find", "view.skills");
    let rows: Vec<&str> = crate::view_menu::VIEW_MENU.concat();
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(640.0, 240.0));
        h.state_mut().in_window_menu = true;
        h.run();
        click_menu(&mut h, "strip.menu.view");
        let top = strip_row_in_sight(&h, first).expect("the first row in sight");
        assert_eq!(top, rect_of(&h, "strip.menu.view").center().y + 16.0 + 4.0, "{theme:?}: under the strip");
        assert!(!strip_row_said(&h, last) && strip_scroll(&h).is_none(), "{theme:?}: the last row below, unsaid, nothing scrolled");
        let foot = egui::pos2(rect_of(&h, "strip.menu.view").left() + 40.0, h.ctx.content_rect().bottom() - 8.0 - 2.0);
        let cut = menu_ids(&h).into_iter().find(|id| id.starts_with("strip.menu.row.") && rect_of(&h, id).contains(foot));
        let cut = cut.and_then(|id| crate::view_menu::VIEW_MENU.concat().into_iter().find(|row| id.ends_with(row))).expect("a row cut by the foot");
        let before = crate::actions::ticked(h.state(), cut);
        click(&mut h, foot);
        assert_eq!((h.state().menu_bar.open, crate::actions::ticked(h.state(), cut)), (Some("view"), before), "{theme:?}: {cut} not picked");
        let over = rect_of(&h, &format!("strip.menu.row.{first}")).center();
        strip_wheel(&mut h, Some(over), -1200.0, 4);
        assert!(strip_row_in_sight(&h, last).is_some() && !strip_row_said(&h, first), "{theme:?}: scrolled to the last row");
        let ticked = crate::actions::ticked(h.state(), last);
        click_menu(&mut h, &format!("strip.menu.row.{last}"));
        h.run();
        assert_eq!((h.state().menu_bar.open, crate::actions::ticked(h.state(), last)), (None, ticked.map(|on| !on)), "{theme:?}: picked");
        assert_eq!(strip_scroll(&h), None, "{theme:?}: forgotten once closed");
        click_menu(&mut h, "strip.menu.view");
        assert_eq!(strip_row_in_sight(&h, first), Some(top), "{theme:?}: reopened at its top");
        strip_wheel(&mut h, Some(over), -1200.0, 4);
        click_menu(&mut h, "strip.menu.model");
        click_menu(&mut h, "strip.menu.view");
        assert_eq!(strip_row_in_sight(&h, first), Some(top), "{theme:?}: back from another menu at its top");
        h.event(egui::Event::PointerMoved(over));
        h.run();
        for _ in 0..rows.len() {
            if h.state().menu_bar.row == Some(last) {
                break;
            }
            menu_press(&mut h, ArrowDown);
            let row = h.state().menu_bar.row.expect("a row under the keys");
            assert!(strip_row_in_sight(&h, row).is_some(), "{theme:?}: {row} in sight");
            assert_eq!(strip_rows_said_unseen(&h, top), [""; 0], "{theme:?}: down to {row}, nothing said below the foot");
        }
        assert_eq!(h.state().menu_bar.row, Some(last), "{theme:?}");
        menu_press(&mut h, ArrowDown);
        assert_eq!((h.state().menu_bar.row, strip_row_in_sight(&h, first)), (Some(first), Some(top)), "{theme:?}: round to the first row");
        menu_press(&mut h, ArrowUp);
        assert!(h.state().menu_bar.row == Some(last) && strip_row_in_sight(&h, last).is_some(), "{theme:?}: back to the last");
        for _ in 1..rows.len() {
            menu_press(&mut h, ArrowUp);
            let row = h.state().menu_bar.row.expect("a row under the keys");
            assert!(strip_row_in_sight(&h, row).is_some(), "{theme:?}: {row} in sight");
            assert_eq!(strip_rows_said_unseen(&h, top), [""; 0], "{theme:?}: up to {row}, nothing said above the top");
        }
        assert_eq!(h.state().menu_bar.row, Some(first), "{theme:?}: up to the first row");
        menu_press(&mut h, ArrowUp);
        assert!(h.state().menu_bar.row == Some(last) && strip_row_in_sight(&h, last).is_some(), "{theme:?}: round to the last");
        strip_wheel(&mut h, None, 1200.0, 4);
        assert_eq!((strip_row_in_sight(&h, first), strip_scroll(&h)), (Some(top), None), "{theme:?}: the wheel back to the top");
        assert_eq!(h.state().menu_bar.row, Some(last), "{theme:?}: the keys still on the last row");
        menu_press(&mut h, Enter);
        h.run();
        assert_eq!((h.state().menu_bar.open, crate::actions::ticked(h.state(), last)), (None, ticked), "{theme:?}: picked by the keys");
        assert_eq!(strip_scroll(&h), None, "{theme:?}: forgotten once closed");
        let mut h = menu_harness(theme, true);
        click_menu(&mut h, "strip.menu.view");
        let at = rect_of(&h, &format!("strip.menu.row.{first}"));
        strip_wheel(&mut h, Some(at.center()), -1200.0, 4);
        assert_eq!((rect_of(&h, &format!("strip.menu.row.{first}")), strip_scroll(&h)), (at, None), "{theme:?}: a menu that fits");
    }
}

#[test]
fn an_open_menu_holds_the_keys_and_escape_a_press_or_a_dialog_close_it() {
    let press = |h: &mut Harness<'static, Shell>, key, modifiers| {
        h.event(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
        h.run();
    };
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = menu_harness(theme, false);
        for pointer in [true, false] {
            open_file_with(&mut h, egui::Key::Comma, egui::Modifiers::CTRL.plus(egui::Modifiers::COMMAND), pointer);
            assert!(h.state().settings.is_none(), "{theme:?}: nor the shortcuts in the frame of the click, by the pointer: {pointer}");
            menu_press(&mut h, egui::Key::Escape);
        }
        click_menu(&mut h, "strip.menu.file");
        press(&mut h, egui::Key::K, egui::Modifiers::COMMAND);
        assert!(!h.state().home_search.open, "{theme:?}: nothing behind reads it");
        press(&mut h, egui::Key::Comma, egui::Modifiers::COMMAND);
        assert!(h.state().settings.is_none(), "{theme:?}: nor the shortcuts");
        h.state_mut().home_search.open = true;
        press(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(h.state().menu_bar.open.is_none() && h.state().home_search.open, "{theme:?}: Esc stops at the menu");
        h.state_mut().home_search.open = false;
        click_menu(&mut h, "strip.menu.help");
        click(&mut h, egui::pos2(800.0, 600.0));
        assert_eq!(h.state().menu_bar.open, None, "{theme:?}: a press elsewhere");
        click_menu(&mut h, "strip.menu.help");
        crate::support::open(h.state_mut());
        h.run();
        assert_eq!(h.state().menu_bar.open, None, "{theme:?}: a dialog");
    }
}

fn menu_hold(h: &mut Harness<'static, Shell>, key: egui::Key, modifiers: egui::Modifiers) {
    h.event(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
    h.run();
}

fn menu_tap(h: &mut Harness<'static, Shell>, key: egui::Key, modifiers: egui::Modifiers) {
    h.event(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
    h.event(egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers });
    h.run();
}

fn menu_press(h: &mut Harness<'static, Shell>, key: egui::Key) {
    menu_tap(h, key, egui::Modifiers::NONE);
}

fn menu_at(h: &Harness<'static, Shell>) -> (Option<&'static str>, Option<&'static str>) {
    (h.state().menu_bar.open, h.state().menu_bar.row)
}

#[test]
fn only_bare_f10_opens_the_bar() {
    use crate::actions::SETTINGS;
    use egui::{Key::F10, Modifiers as M};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = menu_harness(theme, false);
        for modifiers in [M::SHIFT, M::ALT, M::CTRL] {
            menu_tap(&mut h, F10, modifiers);
            assert_eq!(menu_at(&h), (None, None), "{theme:?}: {modifiers:?}");
        }
        menu_press(&mut h, F10);
        assert_eq!(menu_at(&h), (Some("file"), Some(SETTINGS)), "{theme:?}");
        menu_press(&mut h, F10);
        assert_eq!(h.state().menu_bar.open, None, "{theme:?}: F10 again closes");
        menu_hold(&mut h, F10, M::NONE);
        assert_eq!(h.state().menu_bar.open, Some("file"), "{theme:?}: down");
        menu_hold(&mut h, F10, M::NONE);
        assert_eq!(h.state().menu_bar.open, Some("file"), "{theme:?}: a held key does not flicker");
        h.event(egui::Event::Key { key: F10, physical_key: None, pressed: false, repeat: false, modifiers: M::NONE });
        menu_press(&mut h, F10);
        assert_eq!(h.state().menu_bar.open, None, "{theme:?}");
        let down = egui::Event::Key { key: F10, physical_key: None, pressed: true, repeat: false, modifiers: M::NONE };
        crate::support::open(h.state_mut());
        h.run();
        h.event(down.clone());
        h.step();
        assert_eq!(h.state().menu_bar.open, None, "{theme:?}: not under a dialog");
        h.event(egui::Event::Key { key: F10, physical_key: None, pressed: false, repeat: false, modifiers: M::NONE });
        h.state_mut().about = None;
        h.state_mut().in_window_menu = false;
        h.run();
        h.event(down);
        h.step();
        assert_eq!(h.state().menu_bar.open, None, "{theme:?}: not where the system has the menu");
    }
}

#[test]
fn alt_and_a_titles_letter_opens_its_menu() {
    use egui::{Key, Modifiers as M};
    let typed = |h: &mut Harness<'static, Shell>, key, modifiers, text: &str| {
        let event = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
        h.input_mut().events.extend([event(true), egui::Event::Text(text.to_string()), event(false)]);
        h.run();
    };
    let query = |h: &Harness<'static, Shell>| h.state().home_search.query.clone();
    in_both_appearances(|theme| {
        let mut h = menu_harness(theme, false);
        menu_tap(&mut h, Key::K, M::COMMAND);
        typed(&mut h, Key::Q, M::NONE, "q");
        assert_eq!((menu_at(&h), query(&h)), ((None, None), "q".to_string()), "{theme:?}: a letter alone is text");
        typed(&mut h, Key::V, M::ALT, "v");
        assert_eq!((h.state().menu_bar.open, query(&h)), (Some("view"), "q".to_string()), "{theme:?}: Alt+V opens View");
        assert!(h.state().menu_bar.row.is_some(), "{theme:?}: on a row, as from F10");
        menu_press(&mut h, Key::Escape);
        typed(&mut h, Key::Q, M::ALT, "q");
        assert_eq!((h.state().menu_bar.open, query(&h)), (None, "q".to_string()), "{theme:?}: no title has Q");
        for (held, text) in [(M::CTRL | M::COMMAND | M::ALT, "€"), (M::SHIFT | M::ALT, "E")] {
            typed(&mut h, Key::E, held, text);
            assert_eq!(h.state().menu_bar.open, None, "{theme:?}: {held:?}");
        }
        h.state_mut().in_window_menu = false;
        typed(&mut h, Key::F, M::ALT, "ƒ");
        assert_eq!((h.state().menu_bar.open, query(&h)), (None, "q€Eƒ".to_string()), "{theme:?}: each typed its text");
    });
}

#[test]
fn a_rows_letter_runs_it_alone_or_with_alt() {
    use crate::actions::SETTINGS;
    use egui::{Key, Modifiers as M};
    in_both_appearances(|theme| {
        let mut h = menu_harness(theme, false);
        menu_press(&mut h, Key::F10);
        let nothing = [(Key::Z, M::NONE), (Key::N, M::NONE), (Key::G, M::ALT), (Key::E, M::SHIFT), (Key::E, M::CTRL | M::COMMAND), (Key::H, M::ALT)];
        for (key, held) in nothing {
            menu_tap(&mut h, key, held);
            assert_eq!((menu_at(&h), h.state().menu_bar.chosen), ((Some("file"), Some(SETTINGS)), None), "{theme:?}: {key:?} with {held:?}");
        }
        menu_press(&mut h, Key::E);
        assert!(h.state().menu_bar.open.is_none() && h.state().settings.is_some(), "{theme:?}: E runs Settings…");
        let mut h = menu_harness(theme, false);
        click_menu(&mut h, "strip.menu.help");
        menu_tap(&mut h, Key::A, M::ALT);
        assert!(h.state().menu_bar.open.is_none() && h.state().about.is_some(), "{theme:?}: Alt+A runs About under the pointer");
        let mut h = menu_harness(theme, false);
        menu_hold(&mut h, Key::E, M::NONE);
        menu_press(&mut h, Key::F10);
        menu_hold(&mut h, Key::E, M::NONE);
        assert_eq!((menu_at(&h).0, h.state().settings.is_some()), (Some("file"), false), "{theme:?}: E held from before");
    });
}

#[test]
fn up_and_down_walk_every_row_and_wrap() {
    use crate::actions::{CLOSE, GENERATE, NEW, OPEN, QUIT, SAVE, SETTINGS};
    use egui::Key::{ArrowDown, ArrowUp, F10};
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = menu_harness(theme, false);
        menu_press(&mut h, F10);
        let walk = [(ArrowDown, QUIT), (ArrowDown, NEW), (ArrowUp, QUIT), (ArrowUp, SETTINGS), (ArrowUp, GENERATE), (ArrowDown, SETTINGS)];
        for (key, row) in walk {
            menu_press(&mut h, key);
            assert_eq!(menu_at(&h), (Some("file"), Some(row)), "{theme:?}: {key:?}");
        }
        let selected = |h: &Harness<'static, Shell>, name: &str| h.get_by_label(name).accesskit_node().data().is_selected() == Some(true);
        assert!(selected(&h, "Settings…") && !selected(&h, "Exit"), "{theme:?}");
        menu_hold(&mut h, ArrowDown, egui::Modifiers::NONE);
        assert_eq!(menu_at(&h).1, Some(QUIT), "{theme:?}");
        menu_hold(&mut h, ArrowDown, egui::Modifiers::NONE);
        assert_eq!(menu_at(&h).1, Some(NEW), "{theme:?}: a held arrow goes on");
        h.event(egui::Event::Key { key: ArrowDown, physical_key: None, pressed: false, repeat: false, modifiers: egui::Modifiers::NONE });
        menu_tap(&mut h, ArrowDown, egui::Modifiers::SHIFT);
        assert_eq!(menu_at(&h).1, Some(NEW), "{theme:?}: only the bare arrow moves");
        let mut h = menu_harness(theme, true);
        menu_press(&mut h, F10);
        assert_eq!(menu_at(&h).1, Some(CLOSE), "{theme:?}");
        let walk = [
            (ArrowDown, SAVE),
            (ArrowDown, GENERATE),
            (ArrowUp, SAVE),
            (ArrowUp, CLOSE),
            (ArrowUp, OPEN),
            (ArrowUp, NEW),
            (ArrowUp, QUIT),
            (ArrowDown, NEW),
        ];
        for (key, row) in walk {
            menu_press(&mut h, key);
            assert_eq!(menu_at(&h).1, Some(row), "{theme:?}: {key:?} on a project");
        }
    }
}

#[test]
fn left_and_right_move_between_the_groups_and_wrap() {
    use crate::actions::{ABOUT, FIND, SAVE_VERSION, SETTINGS, UNDO};
    use egui::Key::{ArrowLeft, ArrowRight, F10};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = menu_harness(theme, false);
        menu_press(&mut h, F10);
        let (file, edit, model, help) = (("file", Some(SETTINGS)), ("edit", Some(UNDO)), ("model", Some("model.note")), ("help", Some(ABOUT)));
        let (versions, view, r, l) = (("versions", Some(SAVE_VERSION)), ("view", Some(FIND)), ArrowRight, ArrowLeft);
        let rights = [(r, edit), (r, view), (r, model), (r, versions), (r, help), (r, file)];
        let lefts = [(l, help), (l, versions), (l, model), (l, view), (l, edit), (l, file)];
        for (key, at) in rights.into_iter().chain(lefts) {
            menu_press(&mut h, key);
            assert_eq!(menu_at(&h), (Some(at.0), at.1), "{theme:?}: {key:?}");
        }
    }
}

#[test]
fn enter_and_space_run_the_row_while_it_can_act() {
    use egui::Key::{ArrowUp, Enter, F10, Space};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for key in [Enter, Space] {
            let mut h = menu_harness(theme, false);
            menu_press(&mut h, F10);
            assert!(h.state().settings.is_none(), "{theme:?}: {key:?}");
            menu_press(&mut h, key);
            assert!(h.state().menu_bar.open.is_none() && h.state().settings.is_some(), "{theme:?}: {key:?}");
            let mut h = menu_harness(theme, false);
            menu_press(&mut h, F10);
            h.state_mut().menu_bar.row = Some(crate::actions::NEW);
            menu_press(&mut h, key);
            assert!(h.state().menu_bar.open.is_some() && h.state().menu_bar.chosen.is_none(), "{theme:?}: {key:?} on a row gone off");
            let mut h = menu_harness(theme, false);
            click_menu(&mut h, "strip.menu.file");
            assert_eq!(menu_at(&h), (Some("file"), None), "{theme:?}");
            menu_press(&mut h, key);
            assert!(h.state().menu_bar.open.is_some() && h.state().settings.is_none(), "{theme:?}: {key:?} on no row");
        }
        let mut h = menu_harness(theme, false);
        click_menu(&mut h, "strip.menu.file");
        menu_press(&mut h, ArrowUp);
        assert_eq!(menu_at(&h).1, Some(crate::actions::QUIT), "{theme:?}: from no row, Up starts at the end");
    }
}

#[test]
fn a_row_chosen_from_the_keys_closes_at_once_and_runs_next_frame() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = menu_harness(theme, false);
        menu_press(&mut h, egui::Key::F10);
        h.event(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
        h.step();
        assert_eq!(h.state().menu_bar.chosen, Some(crate::actions::SETTINGS), "{theme:?}");
        assert!(h.state().menu_bar.open.is_none() && h.state().settings.is_none(), "{theme:?}");
        h.run();
        assert!(h.state().settings.is_some(), "{theme:?}");
    }
}

#[test]
fn the_pointer_and_a_reopened_menu_clear_the_keys_row() {
    use crate::actions::SETTINGS;
    use egui::Key::F10;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = menu_harness(theme, false);
        menu_press(&mut h, F10);
        assert_eq!(menu_at(&h).1, Some(SETTINGS), "{theme:?}");
        click_menu(&mut h, "strip.menu.help");
        assert_eq!(menu_at(&h), (Some("help"), None), "{theme:?}: a click moves the menu without the row");
        click_menu(&mut h, "strip.menu.help");
        menu_press(&mut h, F10);
        assert_eq!(menu_at(&h).1, Some(SETTINGS), "{theme:?}");
        let over = rect_of(&h, "strip.menu.row.app.quit").center();
        h.event(egui::Event::PointerMoved(over));
        h.run();
        assert_eq!(menu_at(&h), (Some("file"), None), "{theme:?}: the pointer has it now");
    }
}

#[test]
fn the_menus_keys_stay_from_the_window_behind_and_esc_returns_the_focus() {
    use egui::Key::{ArrowDown, Escape, F10, K, Space, Tab};
    let with_text = |h: &mut Harness<'static, Shell>, key, text: &str| {
        let event = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
        h.input_mut().events.extend([event(true), egui::Event::Text(text.to_string()), event(false)]);
        h.run();
    };
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = menu_harness(theme, false);
        menu_tap(&mut h, K, egui::Modifiers::COMMAND);
        let focus = |h: &Harness<'static, Shell>| h.ctx.memory(egui::Memory::focused);
        let field = focus(&h);
        assert!(field.is_some(), "{theme:?}: the search has the focus");
        with_text(&mut h, F10, "a");
        assert_eq!((h.state().menu_bar.open, h.state().home_search.query.as_str()), (Some("file"), ""), "{theme:?}: opening");
        for key in [ArrowDown, Tab] {
            menu_press(&mut h, key);
            assert_eq!(focus(&h), field, "{theme:?}: {key:?}");
        }
        with_text(&mut h, Escape, "b");
        assert_eq!((h.state().menu_bar.open, h.state().home_search.query.as_str()), (None, ""), "{theme:?}: closing");
        assert_eq!(focus(&h), field, "{theme:?}: Esc gives it back");
        assert!(h.state().home_search.open, "{theme:?}: and stops at the menu");
        menu_press(&mut h, F10);
        with_text(&mut h, Space, " ");
        assert_eq!(h.state().home_search.query, "", "{theme:?}: Space ran the row and typed nothing");
        assert!(h.state().settings.is_some(), "{theme:?}");
    }
}

#[test]
fn a_menu_closed_by_its_title_gives_the_keyboard_back() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = table_harness();
        (h.state_mut().state.theme, h.state_mut().in_window_menu) = (theme, true);
        h.run();
        click_id(&mut h, "workspace.properties.name");
        let field = h.ctx.memory(egui::Memory::focused);
        assert!(field.is_some() && h.ctx.text_edit_focused(), "{theme:?}");
        click_menu(&mut h, "strip.menu.view");
        assert_eq!(h.state().menu_bar.open, Some("view"), "{theme:?}");
        click_menu(&mut h, "strip.menu.view");
        assert_eq!((h.state().menu_bar.open, h.ctx.memory(egui::Memory::focused)), (None, field), "{theme:?}");
        assert!(h.ctx.text_edit_focused(), "{theme:?}: the field it was in is still being typed in");
        let mut h = menu_harness(theme, true);
        click_menu(&mut h, "strip.menu.view");
        click_menu(&mut h, "strip.menu.view");
        assert_eq!((h.state().menu_bar.open, h.ctx.memory(egui::Memory::focused)), (None, None), "{theme:?}");
    }
}

#[test]
fn rows_are_named_and_a_row_off_says_why_when_pointed_at() {
    use egui::accesskit::Role::MenuItem;
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = menu_harness(theme, false);
        h.state_mut().tabs = (0..crate::MAX_TABS).map(|_| crate::actions::tests::tab()).collect();
        click_menu(&mut h, "strip.menu.file");
        let off = "Close a project to open another";
        let data = h.get_by_label("New project…").accesskit_node().data().clone();
        assert!(data.is_disabled() && data.description() == Some(off), "{theme:?}");
        let said = |name: &str| h.get_by_label(name).accesskit_node().data().clone();
        let roles = ["File", "Help", "New project…", "Exit"].map(|name| said(name).role());
        assert_eq!(roles, [MenuItem; 4], "{theme:?}: titles and rows, on or off");
        assert_eq!((said("File").is_expanded(), said("Help").is_expanded()), (Some(true), Some(false)), "{theme:?}");
        assert!(!said("Exit").is_disabled(), "{theme:?}");
        assert!(h.get_by_label("Exit").accesskit_node().data().description().is_none(), "{theme:?}");
        assert!(
            h.query_by_label("File").is_some() && h.query_by_label("Help").is_some() && h.query_by_label(off).is_none(),
            "{theme:?}: shown only on hover"
        );
        h.event(egui::Event::PointerMoved(rect_of(&h, "strip.menu.row.file.new").center()));
        h.run();
        assert!(h.query_by_label(off).is_some(), "{theme:?}");
    }
}

#[test]
fn the_bar_is_a_menu_bar_and_the_open_menu_a_menu_of_its_rows_alone() {
    use egui::accesskit::Role::{Menu, MenuBar, MenuItem};
    use egui_kittest::kittest::{NodeT, Queryable, by};
    let away: Vec<_> = (0..4).map(|n| crate::widgets::egui_id(&format!("strip.menu.away.{n}")).accesskit_id()).collect();
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = menu_harness(theme, false);
        click_menu(&mut h, "strip.menu.file");
        let titles = ["File", "Edit", "View", "Model", "Versions", "Help"].map(|name| h.get_by_label(name).accesskit_node());
        let bar = titles[0].parent().unwrap();
        assert_eq!((bar.role(), bar.children().count()), (MenuBar, 6), "{theme:?}");
        assert!(titles.iter().all(|title| title.parent().map(|b| b.id()) == Some(bar.id())), "{theme:?}: one bar holds every title");
        let menu = h.get_by_label("Settings…").accesskit_node().parent().unwrap();
        assert_eq!((menu.role(), menu.parent().map(|title| title.id())), (Menu, Some(titles[0].id())), "{theme:?}: the menu is its title's");
        assert_eq!(menu.children().map(|row| row.role()).collect::<Vec<_>>(), [MenuItem; 7], "{theme:?}: the rows and nothing else");
        assert_eq!(h.query_all(by().predicate(|node| away.contains(&node.locate().0))).count(), 0, "{theme:?}: no part around the bar");
    }
}

#[test]
fn a_screen_readers_focus_follows_the_keys_and_the_keyboard_stays_put() {
    use egui::Key::{ArrowDown, ArrowRight, ArrowUp, Escape, F10, K};
    use egui_kittest::kittest::{NodeT, Queryable, by};
    let on = |h: &Harness<'static, Shell>, names: [&str; 2]| names.map(|name| h.get_by_label(name).accesskit_node().is_focused());
    for (theme, field) in [(ThemeKind::Light, false), (ThemeKind::Dark, false), (ThemeKind::Light, true), (ThemeKind::Dark, true)] {
        let mut h = menu_harness(theme, false);
        if field {
            menu_tap(&mut h, K, egui::Modifiers::COMMAND);
        }
        let held = h.ctx.memory(egui::Memory::focused);
        assert_eq!((held.is_some(), h.root().accesskit_node().is_focused()), (field, !field), "{theme:?}: before the menu");
        menu_press(&mut h, F10);
        assert_eq!(on(&h, ["Settings…", "Generate…"]), [true, false], "{theme:?} {field}: the row the menu opens on");
        menu_press(&mut h, ArrowUp);
        assert_eq!(on(&h, ["Settings…", "Generate…"]), [false, true], "{theme:?} {field}: a row off");
        menu_press(&mut h, ArrowRight);
        assert_eq!(on(&h, ["Undo", "Redo"]), [true, false], "{theme:?} {field}: every row off");
        assert_eq!(h.ctx.memory(egui::Memory::focused), held, "{theme:?} {field}: the keyboard never moved");
        for row in ["strip.menu.row.edit.undo", "strip.menu.row.edit.redo"] {
            h.event(egui::Event::PointerMoved(rect_of(&h, row).center()));
            h.run();
        }
        assert_eq!(on(&h, ["Undo", "Redo"]), [false, false], "{theme:?} {field}: the pointer's row is not the keys'");
        menu_press(&mut h, ArrowDown);
        assert_eq!(on(&h, ["Undo", "Redo"]), [true, false], "{theme:?} {field}: the keys again");
        menu_press(&mut h, Escape);
        assert_eq!((h.ctx.memory(egui::Memory::focused), h.root().accesskit_node().is_focused()), (held, !field), "{theme:?} {field}: closed");
        let named = h.query_all(by().predicate(|node| node.is_focused() && node.data().active_descendant().is_some())).count();
        assert_eq!(named, 0, "{theme:?} {field}: no row is named once the menu is gone");
        let unseen = egui::Id::unique("unseen");
        h.ctx.memory_mut(|m| m.request_focus(unseen));
        h.event(egui::Event::Key { key: F10, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
        h.step();
        let made_up = h.query_all(by().predicate(|node| node.locate().0 == unseen.accesskit_id())).count();
        assert_eq!((on(&h, ["Settings…", "Generate…"]), made_up), ([true, false], 0), "{theme:?} {field}: nothing drawn has the keyboard");
    }
}

#[test]
fn a_row_off_is_reached_by_the_keys_says_why_and_runs_nothing() {
    use egui::Key::{ArrowDown, ArrowUp, Enter, F10, Space};
    use egui_kittest::kittest::{NodeT, Queryable};
    let why = "Open or go back to a project first";
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = menu_harness(theme, false);
        menu_press(&mut h, F10);
        assert!(h.query_by_label(why).is_none(), "{theme:?}: no reason on a row that can act");
        menu_press(&mut h, ArrowUp);
        assert_eq!(menu_at(&h), (Some("file"), Some(crate::actions::GENERATE)), "{theme:?}");
        let row = h.get_by_label("Generate…").accesskit_node().data().clone();
        assert_eq!((row.is_disabled(), row.is_selected(), row.description()), (true, Some(true), Some(why)), "{theme:?}");
        assert!(h.query_by_label(why).is_some(), "{theme:?}: shown without the pointer");
        for key in [Enter, Space] {
            menu_press(&mut h, key);
            assert_eq!((menu_at(&h), h.state().menu_bar.chosen), ((Some("file"), Some(crate::actions::GENERATE)), None), "{theme:?}: {key:?}");
        }
        menu_press(&mut h, ArrowDown);
        assert!(h.query_by_label(why).is_none(), "{theme:?}: the reason left with the keys");
        let row = h.get_by_label("Generate…").accesskit_node().data().clone();
        assert_eq!((row.is_selected(), row.description()), (None, Some(why)), "{theme:?}: still said to a screen reader");
        menu_press(&mut h, ArrowUp);
        h.event(egui::Event::PointerMoved(rect_of(&h, "strip.menu.row.file.generate").center()));
        h.run();
        assert_eq!((menu_at(&h).1, h.query_all_by_label(why).count()), (Some(crate::actions::GENERATE), 1), "{theme:?}");
    }
}

#[test]
fn an_open_project_shows_the_workspace_with_its_session_and_every_control() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
        let shell = h.state();
        assert!(shell.session.is_some(), "the project's model opens with it");
        let found = ids(&h);
        for id in [
            "strip.home",
            "workspace.header.home",
            "workspace.header.project.0",
            "workspace.header.search",
            "workspace.header.help",
            "workspace.header.account",
            "workspace.explorers.models",
            "workspace.explorers.diagrams",
            "workspace.explorers.source-control",
            "workspace.explorer.add",
            "workspace.explorer.filter",
            "workspace.explorer.resize",
            "workspace.tabs.add",
            "workspace.properties.name",
            "workspace.panels.agent",
            "workspace.panels.appearance",
            "workspace.panels.properties",
            "workspace.panels.skills",
            "workspace.panel.collapse",
            "workspace.panel.resize",
        ] {
            assert!(found.iter().any(|i| i == id), "{theme:?}: {id} in {found:?}");
        }
        assert!(!found.iter().any(|i| i.starts_with("home.start.")), "Home is not drawn under the workspace");
    }
}

#[test]
fn the_open_rail_icon_and_the_collapse_button_fold_a_column_and_any_icon_opens_it_again() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1120.0));
    let rail = rect_of(&h, "workspace.panels.properties").left();
    let at = rect_of(&h, "workspace.panels.properties").center();
    click(&mut h, at);
    assert!(h.state().state.panel_collapsed);
    assert!(!ids(&h).iter().any(|i| i == "workspace.panel.collapse"), "the panel is gone");
    assert!(rect_of(&h, "workspace.panels.properties").left() > rail + 200.0);
    let at = rect_of(&h, "workspace.panels.skills").center();
    click(&mut h, at);
    assert!(!h.state().state.panel_collapsed);
    assert_eq!(h.state().state.panel, crate::state::Panel::Skills);
    let at = rect_of(&h, "workspace.panel.collapse").center();
    click(&mut h, at);
    assert!(h.state().state.panel_collapsed);
    let at = rect_of(&h, "workspace.panels.skills").center();
    click(&mut h, at);
    assert!(!h.state().state.panel_collapsed && h.state().state.panel == crate::state::Panel::Skills);
    let at = rect_of(&h, "workspace.explorers.models").center();
    click(&mut h, at);
    assert!(h.state().state.explorer_collapsed);
    assert!(!ids(&h).iter().any(|i| i == "workspace.explorer.add"), "the explorer is gone");
    let at = rect_of(&h, "workspace.explorers.diagrams").center();
    click(&mut h, at);
    assert!(!h.state().state.explorer_collapsed && h.state().state.explorer == crate::state::Explorer::Diagrams);
    h.state_mut().state.panel_collapsed = true;
    h.state_mut().state.show_panel(crate::state::Panel::Properties);
    assert!(!h.state().state.panel_collapsed);
}

#[test]
fn the_rails_switch_the_explorer_and_the_panel_and_home_closes_the_project() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1120.0));
    assert_eq!(h.state().state.panel, crate::state::Panel::Properties);
    let at = rect_of(&h, "workspace.panels.skills").center();
    click(&mut h, at);
    assert_eq!(h.state().state.panel, crate::state::Panel::Skills);
    assert_eq!(h.state().state.explorer, crate::state::Explorer::Models);
    let at = rect_of(&h, "workspace.explorers.diagrams").center();
    click(&mut h, at);
    assert_eq!(h.state().state.explorer, crate::state::Explorer::Diagrams);
    let at = rect_of(&h, "workspace.tabs.add").center();
    click(&mut h, at);
    assert!(h.state().diagrams.new.is_some());
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(h.state().diagrams.new.is_none());
    assert!(h.state().project.is_some());
    let at = rect_of(&h, "workspace.header.home").center();
    click(&mut h, at);
    assert!(h.state().project.is_none() && h.state().session.is_none(), "Home shows instead of the project");
    assert!(ids(&h).iter().any(|i| i == "home.start.open-project"), "Home is back");
    assert_eq!(h.state().tabs.len(), 1, "the project stays open in its tab");
}

#[test]
fn an_empty_models_explorer_says_the_model_holds_nothing_yet_in_the_language_shown() {
    in_both_appearances(|theme| {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
        crate::i18n::set_language("de");
        h.state_mut().state.language = "de".into();
        h.run();
        assert_eq!(h.state().state.explorer, crate::state::Explorer::Models);
        let shown = painted(&h);
        assert!(shown.iter().any(|t| t == "Noch nichts im Modell"), "{theme:?}: {shown:?}");
        assert!(!shown.iter().any(|t| t == "Noch keine Schemas" || t == "Nothing in the model yet"), "{theme:?}: {shown:?}");
        h.state_mut().explorer.filter = "kunde".into();
        h.run();
        let shown = painted(&h);
        assert!(shown.iter().any(|t| t == "Nichts passt zum Filter") && !shown.iter().any(|t| t == "Noch nichts im Modell"), "{theme:?}: {shown:?}");
        crate::i18n::set_language("en");
    });
}

#[test]
fn a_narrow_window_keeps_the_rails_and_narrows_the_columns_then_drops_the_panel_then_the_explorer() {
    let h = workspace_harness(ThemeKind::Light, egui::vec2(1024.0, 700.0));
    let found = ids(&h);
    assert!(found.iter().any(|i| i == "workspace.explorer.filter") && found.iter().any(|i| i == "workspace.panel.collapse"), "both show");
    let h = workspace_harness(ThemeKind::Light, egui::vec2(860.0, 700.0));
    let found = ids(&h);
    assert!(found.iter().any(|i| i == "workspace.explorer.filter"));
    assert!(!found.iter().any(|i| i == "workspace.panel.collapse"), "the panel gives way first");
    assert!(found.iter().any(|i| i == "workspace.panels.properties"), "the rail stays");
    let h = workspace_harness(ThemeKind::Dark, egui::vec2(480.0, 600.0));
    let found = ids(&h);
    assert!(!found.iter().any(|i| i == "workspace.explorer.filter"), "then the explorer");
    assert!(found.iter().any(|i| i == "workspace.explorers.models") && found.iter().any(|i| i == "workspace.tabs.add"));
}

#[test]
fn the_dividers_resize_within_their_ranges_and_the_state_keeps_the_widths() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1120.0));
    let before = h.state().state.explorer_width;
    let from = rect_of(&h, "workspace.explorer.resize").center();
    h.event(egui::Event::PointerMoved(from));
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run();
    let to = from + egui::vec2(60.0, 0.0);
    h.event(egui::Event::PointerMoved(to));
    h.run();
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run();
    let after = h.state().state.explorer_width;
    assert!(after > before, "{before} -> {after}");
    assert!(after <= 560.0);
    let json = serde_json::to_string(&h.state().state).unwrap();
    let back: crate::UiState = serde_json::from_str(&json).unwrap();
    assert_eq!(back.explorer_width, after);
}

#[test]
fn a_narrowed_column_drags_from_the_width_it_shows() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1024.0, 768.0));
    let divider = "workspace.explorer.resize";
    let edge = |h: &Harness<'static, Shell>| rect_of(h, divider).center().x;
    let drag = |h: &mut Harness<'static, Shell>, dx: f32| {
        let from = rect_of(h, divider).center();
        h.event(egui::Event::PointerMoved(from));
        h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run();
        let to = from + egui::vec2(dx, 0.0);
        h.event(egui::Event::PointerMoved(to));
        h.run();
        h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run();
    };
    assert!(ids(&h).iter().any(|i| i == "workspace.panel.collapse"), "the panel shows beside the explorer");
    let (before, kept) = (edge(&h), h.state().state.explorer_width);
    drag(&mut h, 20.0);
    assert_eq!((edge(&h), h.state().state.explorer_width), (before, kept), "no room to widen it; the width kept stays");
    drag(&mut h, -20.0);
    assert_eq!(edge(&h), before - 20.0, "narrowed at once");
    assert!(h.state().state.explorer_width < kept);
    h.set_size(egui::vec2(1600.0, 768.0));
    h.run();
    assert_eq!(edge(&h), before - 20.0, "the width kept is the one it showed");
}

#[test]
fn the_saved_state_names_each_explorer_and_panel_by_its_own_name() {
    use crate::state::{Explorer, Panel, UiState};
    for (explorer, name) in [(Explorer::Models, "Models"), (Explorer::Diagrams, "Diagrams"), (Explorer::SourceControl, "SourceControl")] {
        let state = UiState { explorer, ..UiState::default() };
        let saved = serde_json::to_string(&state).unwrap();
        assert!(saved.contains(&format!(r#""explorer":"{name}""#)), "{saved}");
        assert_eq!(serde_json::from_str::<UiState>(&saved).unwrap(), state);
    }
    for (panel, name) in [(Panel::Agent, "Agent"), (Panel::Appearance, "Appearance"), (Panel::Properties, "Properties"), (Panel::Skills, "Skills")] {
        let state = UiState { panel, ..UiState::default() };
        let saved = serde_json::to_string(&state).unwrap();
        assert!(saved.contains(&format!(r#""panel":"{name}""#)), "{saved}");
        assert_eq!(serde_json::from_str::<UiState>(&saved).unwrap(), state);
    }
}

#[test]
fn without_an_id_source_the_status_bar_says_the_model_could_not_open_once() {
    crate::i18n::set_language("en");
    let mut shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
    shell.open_project(crate::Opened { name: "Commerce platform".into(), path: "/tmp/Commerce platform.archforge".into(), ..Default::default() });
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1120.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        shell,
    );
    h.run();
    h.run();
    assert!(h.state().session.is_none());
    assert_eq!(h.state().session_error, Some(crate::SessionError::NoIdSource));
}

#[test]
fn a_long_project_name_keeps_the_chip_left_of_the_bar_controls_at_every_size_and_language() {
    for lang in crate::i18n::LANGUAGES {
        for (w, h_) in [(1600.0, 1120.0), (900.0, 700.0), (480.0, 600.0), (80.0, 80.0)] {
            crate::i18n::set_language(lang.code);
            let mut shell = Shell::new(Services { ids: Some(test_ids()), ..Services::default() }, NOTATIONS, &SCREENS);
            shell.open_project(crate::Opened {
                name: "A project with a very long name that goes on and on".into(),
                path: "/tmp/long.archforge".into(),
                ..Default::default()
            });
            let mut h = Harness::builder().with_size(egui::vec2(w, h_)).build_ui_state(
                |ui, shell: &mut Shell| {
                    shell.logic(ui.ctx());
                    shell.ui(ui);
                },
                shell,
            );
            h.run();
            for e in h.state().widgets() {
                assert!(e.rect.iter().all(|v| v.is_finite()), "{} at {w}x{h_}: {:?}", e.id, e.rect);
            }
            if w >= 480.0 {
                let chip = rect_of(&h, "workspace.header.project.0");
                let help = rect_of(&h, "workspace.header.help");
                assert!(chip.right() <= help.left(), "{}: chip {chip:?} runs under help {help:?} at {w}", lang.code);
            }
        }
    }
    crate::i18n::set_language("en");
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
    st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::PACKAGE)).map(|o| archforge_core::name_of(st, o)).collect()
}

#[test]
fn the_plus_adds_a_schema_named_in_place_and_enter_renames_it() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1120.0));
    let at = rect_of(&h, "workspace.explorer.add").center();
    click(&mut h, at);
    assert!(h.state().explorer.adding());
    let at = rect_of(&h, "workspace.explorer.add.package").center();
    click(&mut h, at);
    h.run();
    assert_eq!(schema_names(&h), ["Package 1"]);
    assert!(h.state().explorer.rename.is_some(), "the new schema's name is open for typing");
    assert!(ids(&h).iter().any(|i| i == "workspace.explorer.rename"));
    assert!(h.state().session.as_ref().unwrap().is_dirty());
    h.run();
    h.event(egui::Event::Text("Shop".into()));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(h.state().explorer.rename.is_none(), "{:?}", h.state().explorer.rename);
    assert_eq!(schema_names(&h), ["Shop"]);
    assert!(ids(&h).iter().any(|i| i.starts_with("workspace.explorer.row.")), "the schema has a row");
    key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(schema_names(&h), ["Package 1"]);
    key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT);
    assert_eq!(schema_names(&h), ["Shop"]);
}

#[test]
fn a_name_refused_in_place_keeps_the_keyboard_for_escape_or_a_correction() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for then in ["escape", "correct", "click"] {
            let mut h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
            h.state_mut().notation_uis = SKETCH_UIS;
            crate::explorer::add(h.state_mut(), "package");
            h.run();
            key(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
            key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
            let rename = h.state().explorer.rename.clone().unwrap_or_else(|| panic!("{theme:?}: the refused name stays open"));
            let said = crate::i18n::tr("A name can't be empty.");
            assert!(rename.text.is_empty() && rename.refused.as_deref() == Some(said.as_str()), "{theme:?}: {rename:?}");
            read_out(&h, &said, "workspace.explorer.rename.notice");
            assert!(h.ctx.memory(|m| m.has_focus(crate::widgets::egui_id("workspace.explorer.rename"))), "{theme:?}: the field kept the keyboard");
            if then == "correct" {
                h.event(egui::Event::Text("Shop".into()));
                h.run();
                key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
                assert!(h.state().explorer.rename.is_none(), "{theme:?}: {:?}", h.state().explorer.rename);
                assert_eq!(schema_names(&h), ["Shop"], "{theme:?}: the corrected name is applied");
            } else if then == "click" {
                let filter = rect_of(&h, "workspace.explorer.filter").center();
                click(&mut h, filter);
                h.event(egui::Event::Text("x".into()));
                h.run();
                assert_eq!(h.state().explorer.filter, "x", "{theme:?}: the filter has the keyboard, the refused name does not take it back");
            } else {
                key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
                assert!(h.state().explorer.rename.is_none(), "{theme:?}: Escape closes it: {:?}", h.state().explorer.rename);
                assert_eq!(schema_names(&h), ["Package 1"], "{theme:?}: the old name stays");
                key(&mut h, egui::Key::F2, egui::Modifiers::NONE);
                assert_eq!(h.state().explorer.rename.as_ref().map(|r| r.text.as_str()), Some("Package 1"), "{theme:?}: F2 reaches the tree");
            }
        }
    }
}

#[test]
fn a_name_refused_in_place_is_said_in_the_chosen_language() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
        h.state_mut().state.language = "de".into();
        h.run();
        crate::explorer::add(h.state_mut(), "package");
        h.run();
        key(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        let said = crate::i18n::tr("A name can't be empty.");
        assert_ne!(said, "A name can't be empty.", "{theme:?}: the catalogue has it in German");
        let refused = h.state().explorer.rename.as_ref().and_then(|r| r.refused.clone());
        assert_eq!(refused.as_deref(), Some(said.as_str()), "{theme:?}");
        read_out(&h, &said, "workspace.explorer.rename.notice");
    }
    crate::i18n::set_language("en");
}

#[test]
fn a_kind_word_refused_is_said_in_the_chosen_language() {
    use archforge_mof::Value;
    use serde_json::json;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        h.state_mut().state.language = "de".into();
        h.run();
        let refused =
            |h: &mut Harness<'static, Shell>, cmd: &str, p: serde_json::Value| crate::panels::run(h.state_mut(), cmd, p).err().unwrap_or_default();
        let plain = refused(&mut h, "diagram.add", json!({ "kind": "Klasse" }));
        assert_eq!(plain, "Verwenden Sie ein einfaches Wort: Kleinbuchstaben, Ziffern, _, - und ., beginnend mit einem Buchstaben.", "{theme:?}");
        let session = h.state().session.as_ref().unwrap();
        let kinds = archforge_diagram::DiagramView::kinds(session.view()).join(", ");
        let unknown = format!("toy ist keine Diagrammart. Die Arten sind {kinds}.");
        assert_eq!(refused(&mut h, "diagram.add", json!({ "kind": "toy" })), unknown, "{theme:?}");
        let d = h.state().canvas.active.unwrap().to_string();
        let st = h.state().session.as_ref().unwrap().doc();
        let commerce = st.container(st.by_uuid(named(&h, archforge_mof::toy::CLASS, "Order")).unwrap()).unwrap().unwrap().0;
        let p = json!({ "package": st.uuid(commerce).unwrap().to_string(), "name": "Shop" });
        let shop = crate::panels::run(h.state_mut(), "sketch.class.add", p).unwrap()["id"].as_str().unwrap().to_string();
        let role = json!({ "diagram": d, "element": shop, "x": 0, "y": 0, "kind": "Box" });
        assert_eq!(refused(&mut h, "diagram.place", role), plain, "{theme:?}");
        let st = h.state().session.as_ref().unwrap().doc();
        let lines = st.list(st.by_uuid(h.state().canvas.active.unwrap()).unwrap(), archforge_diagram::diagram::EDGE).unwrap();
        let line_of = |class| {
            let shows = |e: &archforge_mof::Obj| {
                st.get(*e, archforge_diagram::edge::ELEMENT).ok().and_then(|v| v.as_ref()).and_then(|el| st.class_of(el).ok())
            };
            st.uuid(lines.iter().filter_map(Value::as_ref).find(|e| shows(e) == Some(class)).unwrap()).unwrap().to_string()
        };
        let (association, generalization) = (line_of(archforge_mof::toy::ASSOCIATION), line_of(archforge_mof::toy::GENERALIZATION));
        let slots = archforge_diagram::Notation::text_slots(&archforge_notations::fake::Sketch, archforge_mof::toy::ASSOCIATION).join(", ");
        let lacks = format!("Diese Linie hat keinen Beschriftungstext kind. Sie hat {slots}.");
        assert_eq!(refused(&mut h, "diagram.label", json!({ "edge": association, "kind": "kind" })), lacks, "{theme:?}");
        let none = "Diese Linie hat keinen Beschriftungstext name. Sie hat keinen.";
        assert_eq!(refused(&mut h, "diagram.label", json!({ "edge": generalization, "kind": "name" })), none, "{theme:?}");
        assert_eq!(refused(&mut h, "diagram.style", json!({ "ids": [nodes["Order"]], "name": "Akzent" })), plain, "{theme:?}");
        let bare = archforge_engine::NotOneOf { what: archforge_engine::WordPlace::DiagramKind, word: "old.class".into(), known: Vec::new() };
        let no_notation = crate::panels::said(SCREENS.notation_uis(), &archforge_engine::Reason::NotOneOf(Box::new(bare)));
        let no_kind = "Dieses Projekt enthält keine Notation und kennt daher keine Diagrammart.";
        assert_eq!(no_notation.as_deref(), Some(no_kind), "{theme:?}");
    }
    crate::i18n::set_language("en");
}

#[test]
fn a_new_diagrams_element_refused_is_said_in_the_chosen_language() {
    use serde_json::json;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        h.state_mut().state.language = "de".into();
        h.run();
        let order = named(&h, archforge_mof::toy::CLASS, "Order").to_string();
        let mut refused = |element: &str| {
            let p = json!({ "kind": SKETCH, "element": element, "name": "Neu" });
            crate::panels::run(h.state_mut(), "diagram.add", p).err().unwrap_or_default()
        };
        assert_eq!(refused(""), "Es ist kein Element angegeben. Geben Sie seine ID an.", "{theme:?}");
        assert_eq!(refused("nope"), "Es gibt kein Element mit der ID nope.", "{theme:?}");
        assert_eq!(refused(&order), "Order kann kein Diagramm dieser Art haben.", "{theme:?}");
    }
    crate::i18n::set_language("en");
}

#[test]
fn a_node_list_refused_is_said_in_the_chosen_language() {
    use serde_json::json;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        h.state_mut().state.language = "de".into();
        h.run();
        let order = named(&h, archforge_mof::toy::CLASS, "Order").to_string();
        let card = nodes["Order"].clone();
        let mut refused = |cmd: &str, list: serde_json::Value| {
            let p = match cmd {
                "diagram.move" => json!({ "nodes": list, "dx": 1, "dy": 1 }),
                "diagram.unplace" => json!({ "nodes": list }),
                _ => json!({ "ids": list }),
            };
            crate::panels::run(h.state_mut(), cmd, p).err().unwrap_or_default()
        };
        assert_eq!(refused("diagram.move", json!([])), "Geben Sie mindestens einen Kasten an.", "{theme:?}");
        assert_eq!(refused("diagram.unplace", json!([7])), "Geben Sie die Kästen als Liste von IDs an.", "{theme:?}");
        assert_eq!(refused("diagram.move", json!([&order])), "Order ist kein Kasten in einem Diagramm.", "{theme:?}");
        let twice = "Ein Element ist zweimal genannt. Jedes Element nur einmal nennen.";
        assert_eq!(refused("diagram.unplace", json!([&card, &card])), twice, "{theme:?}");
        assert_eq!(refused("diagram.style", json!([])), "Geben Sie mindestens ein Diagramm, einen Kasten oder eine Linie an.", "{theme:?}");
        assert_eq!(refused("diagram.style", json!([7])), "Geben Sie die Diagramme, Kästen und Linien als Liste von IDs an.", "{theme:?}");
        let empty = "Es ist kein Diagramm, kein Kasten und keine Linie angegeben. Geben Sie die ID an.";
        assert_eq!(refused("diagram.style", json!([""])), empty, "{theme:?}");
        assert_eq!(refused("diagram.style", json!([&order])), "Order ist weder ein Diagramm noch ein Kasten noch eine Linie.", "{theme:?}");
        assert_eq!(refused("diagram.style", json!([&card, &card])), twice, "{theme:?}");
    }
    crate::i18n::set_language("en");
}

#[test]
fn elements_nested_too_deep_are_refused_in_the_chosen_language() {
    crate::i18n::set_language("de");
    let deep = archforge_engine::Reason::TooDeep { kind: archforge_mof::rows::NESTED, max: 256 };
    let said = archforge_shell_api::panels::said(&[], &deep);
    crate::i18n::set_language("en");
    assert_eq!(said.as_deref(), Some("Elemente lassen sich höchstens 256 Ebenen tief ineinander verschachteln."));
}

#[test]
fn a_style_colour_or_an_arrangement_refused_is_said_in_the_chosen_language() {
    use serde_json::json;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        h.state_mut().state.language = "de".into();
        h.run();
        let run = |h: &mut Harness<'static, Shell>, cmd: &str, p: serde_json::Value| crate::panels::run(h.state_mut(), cmd, p);
        let refused = |h: &mut Harness<'static, Shell>, cmd: &str, p: serde_json::Value| run(h, cmd, p).err().unwrap_or_default();
        let colour = |part: &str| json!({ "ids": [&nodes["Order"]], part: "red" });
        assert_eq!(refused(&mut h, "diagram.style", colour("fill")), "Geben Sie die Füllfarbe als #rrggbb an, etwa #3366cc.", "{theme:?}");
        let stroke = "Geben Sie die Rahmen- oder Linienfarbe als #rrggbb an, etwa #3366cc.";
        assert_eq!(refused(&mut h, "diagram.style", colour("stroke")), stroke, "{theme:?}");
        assert_eq!(refused(&mut h, "diagram.style", colour("text")), "Geben Sie die Textfarbe als #rrggbb an, etwa #3366cc.", "{theme:?}");
        let (order, customer) = (named(&h, archforge_mof::toy::CLASS, "Order"), named(&h, archforge_mof::toy::CLASS, "Customer"));
        let st = h.state().session.as_ref().unwrap().doc();
        let package = st.uuid(st.container(st.by_uuid(order).unwrap()).unwrap().unwrap().0).unwrap().to_string();
        let added = run(&mut h, "diagram.add", json!({ "kind": SKETCH, "element": package })).unwrap();
        let d = added["id"].as_str().unwrap().to_string();
        let none = "Dieses Diagramm zeigt keinen Kasten, der sich anordnen ließe.";
        assert_eq!(refused(&mut h, "diagram.arrange", json!({ "diagram": d })), none, "{theme:?}");
        for class in [order, customer] {
            let at_the_edge = json!({ "diagram": d, "element": class.to_string(), "x": 1_000_000, "y": 1_000_000 });
            run(&mut h, "diagram.place", at_the_edge).unwrap();
        }
        let far = "Angeordnet läge ein Kasten weiter als 1000000 vom Ursprung entfernt. Rücken Sie die Kästen zuerst näher an ihn heran.";
        assert_eq!(refused(&mut h, "diagram.arrange", json!({ "diagram": d })), far, "{theme:?}");
    }
    crate::i18n::set_language("en");
}

#[test]
fn an_element_not_removed_yet_is_said_in_the_chosen_language() {
    use serde_json::json;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        h.state_mut().state.language = "de".into();
        h.run();
        let order = named(&h, archforge_mof::toy::CLASS, "Order").to_string();
        let st = h.state().session.as_ref().unwrap().doc();
        let commerce = st.container(st.by_uuid(named(&h, archforge_mof::toy::CLASS, "Order")).unwrap()).unwrap().unwrap().0;
        let p = json!({ "package": st.uuid(commerce).unwrap().to_string(), "name": "Shop" });
        let mut run = |cmd: &str, p: serde_json::Value| crate::panels::run(h.state_mut(), cmd, p);
        let shop = run("sketch.class.add", p).unwrap()["id"].as_str().unwrap().to_string();
        let sells = run("sketch.association.add", json!({ "from": shop, "to": order, "from_role": "seller" })).unwrap();
        let (seller, unnamed) = (sells["ends"][0].as_str().unwrap().to_string(), sells["ends"][1].as_str().unwrap().to_string());
        let refused = run("element.remove", json!({ "ids": [seller] })).unwrap_err();
        assert_eq!(refused, "seller lässt sich noch nicht entfernen.", "{theme:?}");
        let refused = run("element.remove", json!({ "ids": [unnamed] })).unwrap_err();
        assert_eq!(refused, format!("{unnamed} lässt sich noch nicht entfernen."), "{theme:?}");
        h.run();
    }
    crate::i18n::set_language("en");
}

#[test]
fn the_engines_name_rules_are_said_in_the_chosen_language() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
        h.state_mut().state.language = "de".into();
        h.run();
        let id = |v: Result<serde_json::Value, String>| v.unwrap()["id"].as_str().unwrap().to_string();
        let schema = id(crate::panels::run(h.state_mut(), "sketch.package.add", serde_json::json!({ "name": "Shop" })));
        let diagram = id(crate::panels::run(h.state_mut(), "diagram.add", serde_json::json!({ "kind": SKETCH, "element": schema, "name": "Shop" })));
        h.run();
        let max = archforge_notations::fake::MAX_NAME;
        let too_long = crate::i18n::fmt(&crate::i18n::tr("It can't be longer than {max} characters."), &[("max", &max.to_string())]);
        for (cmd, params, said) in [
            ("sketch.class.add", serde_json::json!({ "package": schema, "name": "n".repeat(max + 1) }), too_long),
            (
                "sketch.class.add",
                serde_json::json!({ "package": schema, "name": "Auf\u{7}trag" }),
                crate::i18n::tr("It can't hold a control or hidden character."),
            ),
            (
                "sketch.class.add",
                serde_json::json!({ "package": schema, "name": "Auftrag " }),
                crate::i18n::tr("It can't start or end with a space."),
            ),
            ("diagram.note", serde_json::json!({ "diagram": diagram, "text": "", "x": 0, "y": 0 }), crate::i18n::tr("The text can't be empty.")),
        ] {
            assert!(
                !said.contains("character") && !said.contains("space") && !said.contains("text"),
                "{theme:?}: the catalogue has it in German: {said}"
            );
            assert_eq!(crate::panels::run(h.state_mut(), cmd, params).err(), Some(said), "{theme:?}: {cmd}");
        }
        h.run();
    }
    crate::i18n::set_language("en");
}

#[test]
fn the_filter_narrows_the_tree_and_the_keys_walk_it() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1120.0));
    for _ in 0..2 {
        crate::explorer::add(h.state_mut(), "package");
        h.run();
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
    }
    crate::explorer::add(h.state_mut(), "package");
    h.run();
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(schema_names(&h).len(), 3);
    h.state_mut().explorer.filter = "package 2".into();
    h.run();
    let rows = crate::explorer::rows(h.state().notation_uis, h.state().session.as_ref().unwrap().doc(), &h.state().explorer);
    assert_eq!(rows.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["Package 2"]);
    h.state_mut().explorer.filter.clear();
    h.run();
    h.state_mut().explorer.focused = true;
    key(&mut h, egui::Key::ArrowUp, egui::Modifiers::NONE);
    let selected = h.state().session.as_ref().unwrap().view().selection[0];
    assert_eq!(archforge_core::name_of(h.state().session.as_ref().unwrap().doc(), selected), "Package 2");
    key(&mut h, egui::Key::F2, egui::Modifiers::NONE);
    assert!(h.state().explorer.rename.as_ref().is_some_and(|r| r.text == "Package 2"));
}

#[test]
fn the_explorers_filters_ignore_capitals_and_accents() {
    in_both_appearances(|theme| {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
        for name in ["Bestellungen prüfen", "Straße"] {
            let s = h.state_mut().session.as_mut().unwrap();
            let schema = s.execute("sketch.package.add", &serde_json::json!({ "name": name })).unwrap().value["id"].as_str().unwrap().to_string();
            s.execute("diagram.add", &serde_json::json!({ "kind": SKETCH, "element": schema, "name": name })).unwrap();
        }
        let models = |h: &Harness<'static, Shell>| {
            let rows = crate::explorer::rows(h.state().notation_uis, h.state().session.as_ref().unwrap().doc(), &h.state().explorer);
            rows.into_iter().map(|r| r.label).collect::<Vec<_>>()
        };
        let diagrams = |h: &Harness<'static, Shell>| {
            let rows = crate::diagrams::rows(h.state().session.as_ref().unwrap().doc(), &h.state().diagrams, h.state().kinds).rows;
            rows.into_iter().filter(|r| r.kind == crate::diagrams::Kind::Diagram).map(|r| r.label).collect::<Vec<_>>()
        };
        let invisible = "\u{200B} PRUFEN \u{200B}";
        for (typed, found) in
            [("bestellung", "Bestellungen prüfen"), ("PRUFEN", "Bestellungen prüfen"), ("STRASSE", "Straße"), (invisible, "Bestellungen prüfen")]
        {
            h.state_mut().explorer.filter = typed.into();
            h.state_mut().diagrams.filter = typed.into();
            h.run();
            assert_eq!((models(&h), diagrams(&h)), (vec![found.to_string()], vec![found.to_string()]), "{theme:?}: {typed}");
        }
        h.state_mut().explorer.filter = "\u{200B}".into();
        h.run();
        let at = rect_of(&h, "workspace.explorer.fold-all").center();
        click(&mut h, at);
        assert!(!h.state().explorer.expanded.is_empty(), "{theme:?}");
    });
}

#[test]
fn the_models_tree_scrolls_and_follows_the_selection() {
    let (mut h, _) = table_harness();
    let (first, last) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let st = s.doc();
        let schema = st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::PACKAGE)).unwrap()).unwrap().to_string();
        let mut ids = Vec::new();
        for n in 0..60 {
            let out = s.execute("sketch.class.add", &serde_json::json!({ "package": schema, "name": format!("table_{n:02}") })).unwrap();
            ids.push(out.value["id"].as_str().unwrap().to_string());
        }
        s.execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
        (ids[0].clone(), ids[59].clone())
    };
    h.run();
    let row = |id: &str| format!("workspace.explorer.row.{id}");
    assert!(!ids(&h).contains(&row(&last)), "the last table is below the tree's foot");
    let tree = rect_of(&h, "workspace.explorer.filter").center() + egui::vec2(0.0, 300.0);
    h.event(egui::Event::PointerMoved(tree));
    for _ in 0..8 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -1200.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run_steps(30);
    }
    assert!(ids(&h).contains(&row(&last)), "scrolled to the end");
    assert!(h.state().explorer.scroll.offset > 0.0);
    for _ in 0..8 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, 1200.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run_steps(30);
    }
    assert_eq!(h.state().explorer.scroll.offset, 0.0, "and back to the top, never past it");
    h.event(egui::Event::PointerMoved(egui::pos2(900.0, 500.0)));
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [last] })).unwrap();
    h.run_steps(5);
    assert!(ids(&h).contains(&row(&last)), "the selected table's row is shown");
    let _ = first;
}

fn holds(h: &Harness<'static, Shell>, id: &str) -> bool {
    h.ctx.memory(|m| m.has_focus(crate::widgets::egui_id(id)))
}

fn within(h: &Harness<'static, Shell>, top: f32) -> (f32, f32) {
    (top, rect_of(h, "workspace.explorer.resize").bottom() - 17.0)
}

fn whole(h: &Harness<'static, Shell>, id: &str, (top, bottom): (f32, f32)) -> bool {
    has_id(h, id) && rect_of(h, id).top() >= top && rect_of(h, id).bottom() <= bottom
}

fn focus(h: &mut Harness<'static, Shell>, id: &str) {
    h.ctx.memory_mut(|m| m.request_focus(crate::widgets::egui_id(id)));
    h.run();
}

fn last_whole(h: &Harness<'static, Shell>, rows: &[String], bounds: (f32, f32)) -> usize {
    (0..rows.len()).take_while(|n| whole(h, &rows[*n], bounds)).last().unwrap()
}

fn walk(h: &mut Harness<'static, Shell>, order: &[String], bounds: (f32, f32), shown: impl Fn(&str) -> Option<String>) {
    assert!(!has_id(h, order.last().unwrap()), "the tree goes on below the fold");
    for back in [false, true] {
        let order: Vec<&String> = if back { order.iter().rev().collect() } else { order.iter().collect() };
        focus(h, order[0]);
        let mut landed = vec![order[0].clone()];
        while landed.len() < order.len() {
            key(h, egui::Key::Tab, if back { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE });
            let on = order.iter().find(|id| holds(h, id));
            landed.push(on.map_or_else(|| format!("{:?}", h.ctx.memory(|m| m.focused())), |id| (*id).clone()));
            if let Some(row) = on.and_then(|id| shown(id)) {
                assert!(whole(h, &row, bounds), "{row} in view, after {:?}", &landed[..landed.len() - 1]);
            }
        }
        assert_eq!(landed.iter().collect::<Vec<_>>(), order, "every control in turn, back {back}");
    }
}

fn cut_by_edge(h: &mut Harness<'static, Shell>, row: &str, up: bool, bounds: (f32, f32)) {
    let top = rect_of(h, row).top();
    let by = if up { top - (bounds.0 - 20.0) } else { top - (bounds.1 + 7.0) };
    let s = h.state_mut();
    let tree = if s.state.explorer == crate::state::Explorer::Diagrams { &mut s.diagrams.scroll } else { &mut s.explorer.scroll };
    tree.offset += by;
    h.run();
    assert!(has_id(h, row) && !whole(h, row, bounds), "{row} cut by the edge");
}

fn past_the_edge(h: &mut Harness<'static, Shell>, rows: &[String], (k, from): (usize, &str), (to, up): (&str, bool), bounds: (f32, f32)) {
    focus(h, from);
    cut_by_edge(h, &rows[k], up, bounds);
    assert!(holds(h, from), "{from} keeps the keyboard");
    key(h, egui::Key::Tab, if up { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE });
    let next = if up { k - 1 } else { k + 1 };
    assert!(holds(h, to) && whole(h, &rows[next], bounds), "on to {to}, in view");
}

fn pages(h: &mut Harness<'static, Shell>, rows: &[String], bounds: (f32, f32), on: impl Fn(&Harness<'static, Shell>, &str) -> bool) {
    let shown = last_whole(h, rows, bounds);
    let press = |h: &mut Harness<'static, Shell>, key_: egui::Key, to: usize| {
        key(h, key_, egui::Modifiers::NONE);
        assert!(on(h, &rows[to]) && whole(h, &rows[to], bounds), "{key_:?} to row {to}, in {bounds:?}");
    };
    press(h, egui::Key::PageDown, shown);
    press(h, egui::Key::PageDown, 2 * shown);
    press(h, egui::Key::End, rows.len() - 1);
    for key_ in [egui::Key::End, egui::Key::PageDown] {
        cut_by_edge(h, &rows[rows.len() - 1], false, bounds);
        press(h, key_, rows.len() - 1);
    }
    let first = (0..rows.len()).find(|n| whole(h, &rows[*n], bounds)).unwrap();
    assert!(first > 30, "End scrolled the tree to its end");
    press(h, egui::Key::PageUp, first);
    press(h, egui::Key::PageUp, first - shown);
    press(h, egui::Key::Home, 0);
    for key_ in [egui::Key::Home, egui::Key::PageUp] {
        cut_by_edge(h, &rows[0], true, bounds);
        press(h, key_, 0);
    }
}

fn many_diagrams(theme: ThemeKind) -> (Harness<'static, Shell>, Vec<String>) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    for n in 0..60 {
        let schema =
            crate::panels::run(h.state_mut(), "sketch.package.add", serde_json::json!({ "name": format!("s{n:02}") })).unwrap()["id"].clone();
        let made = serde_json::json!({ "kind": SKETCH, "element": schema, "name": format!("d{n:02}") });
        crate::panels::run(h.state_mut(), "diagram.add", made).unwrap();
    }
    h.state_mut().state.show_explorer(crate::state::Explorer::Diagrams);
    h.run();
    let shell = h.state();
    let tree = crate::diagrams::rows(shell.session.as_ref().unwrap().doc(), &shell.diagrams, shell.kinds);
    let add = |row: &crate::diagrams::Row| match row.kind {
        crate::diagrams::Kind::Group(kind) if shell.kinds.iter().any(|k| k.kind() == kind) => Some(crate::diagrams::add_id(kind)),
        _ => None,
    };
    let controls = tree.rows.iter().flat_map(|row| std::iter::once(crate::diagrams::row_id(row)).chain(add(row))).collect();
    (h, controls)
}

#[test]
fn diagrams_follows_the_keyboard() {
    in_both_appearances(|theme| {
        let (mut h, controls) = many_diagrams(theme);
        let bounds = within(&h, rect_of(&h, &controls[0]).top());
        let order = std::iter::once("workspace.diagrams.filter".to_string()).chain(controls.iter().cloned()).collect::<Vec<_>>();
        walk(&mut h, &order, bounds, |id| (!id.ends_with(".filter")).then(|| id.to_string()));
        assert_eq!(h.state().diagrams.scroll.offset, 0.0, "{theme:?}: Shift+Tab took the tree back to its top");
        let rows = controls.into_iter().filter(|id| !id.ends_with(".add")).collect::<Vec<_>>();
        let shown = last_whole(&h, &rows, bounds);
        focus(&mut h, &rows[shown]);
        h.key_down(egui::Key::Tab);
        h.step();
        h.key_up(egui::Key::Tab);
        h.step();
        let asked = h.ctx.repaint_causes().iter().any(|c| c.file.ends_with("explorer.rs"));
        h.run();
        assert!(asked && holds(&h, &rows[shown + 1]) && whole(&h, &rows[shown + 1], bounds), "{theme:?}: {:?}", h.ctx.repaint_causes());
        past_the_edge(&mut h, &rows, (30, &rows[30]), (&rows[29], true), bounds);
        past_the_edge(&mut h, &rows, (31, &rows[31]), (&rows[32], false), bounds);
        focus(&mut h, &rows[0]);
        pages(&mut h, &rows, bounds, holds);
        key(&mut h, egui::Key::PageDown, egui::Modifiers::CTRL.plus(egui::Modifiers::COMMAND));
        assert!(holds(&h, &rows[0]), "{theme:?}: not with the control key");
        h.state_mut().in_window_menu = true;
        key(&mut h, egui::Key::F10, egui::Modifiers::NONE);
        key(&mut h, egui::Key::PageDown, egui::Modifiers::NONE);
        assert!(h.state().menu_bar.open.is_some() && holds(&h, &rows[0]), "{theme:?}: with the menu bar open");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        open_file_with(&mut h, egui::Key::End, egui::Modifiers::NONE, true);
        let still = !holds(&h, &rows[rows.len() - 1]) && h.state().diagrams.scroll.offset == 0.0;
        assert!(still, "{theme:?}: with the click that opens the menu bar");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        h.set_size(egui::vec2(1600.0, 400.0));
        crate::canvas::open(h.state_mut(), rows[10].rsplit('.').next().and_then(archforge_mof::Uuid::parse).unwrap());
        focus(&mut h, &rows[10]);
        assert!(!whole(&h, &rows[10], (0.0, rect_of(&h, "workspace.explorer.resize").bottom() - 128.0)), "{theme:?}: no row shows whole");
        key(&mut h, egui::Key::PageDown, egui::Modifiers::NONE);
        assert!(holds(&h, &rows[11]), "{theme:?}: Page Down moved a row");
        key(&mut h, egui::Key::PageUp, egui::Modifiers::NONE);
        assert!(holds(&h, &rows[10]), "{theme:?}: Page Up moved a row");
    });
}

fn many_tables(theme: ThemeKind) -> (Harness<'static, Shell>, Vec<String>) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let schema = crate::panels::run(h.state_mut(), "sketch.package.add", serde_json::json!({ "name": "Shop" })).unwrap()["id"].clone();
    for n in 0..60 {
        crate::panels::run(h.state_mut(), "sketch.class.add", serde_json::json!({ "package": schema, "name": format!("t{n:02}") })).unwrap();
    }
    h.state_mut().explorer.expanded.insert(schema.as_str().and_then(archforge_mof::Uuid::parse).unwrap());
    crate::panels::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [] })).unwrap();
    h.state_mut().explorer.scroll = Default::default();
    h.state_mut().state.show_explorer(crate::state::Explorer::Models);
    h.run();
    let shell = h.state();
    let tree = crate::explorer::rows(shell.notation_uis, shell.session.as_ref().unwrap().doc(), &shell.explorer);
    let rows = tree.iter().map(|row| format!("workspace.explorer.row.{}", row.id)).collect::<Vec<_>>();
    assert_eq!(rows.len(), 61, "{theme:?}: {rows:?}");
    (h, rows)
}

fn selected(h: &Harness<'static, Shell>, id: &str) -> bool {
    let s = h.state().session.as_ref().unwrap();
    s.view().selection.first().and_then(|o| s.doc().uuid(*o).ok()).is_some_and(|u| id == format!("workspace.explorer.row.{u}"))
}

#[test]
fn models_follows_the_keyboard() {
    in_both_appearances(|theme| {
        let (mut h, rows) = many_tables(theme);
        let bounds = within(&h, rect_of(&h, &rows[0]).top());
        let head = ["workspace.explorer.filter".to_string(), "workspace.explorer.tree".into(), rows[0].clone(), format!("{}.fold", rows[0])];
        let order = head.into_iter().chain(rows[1..].iter().flat_map(|t| [format!("{t}.drag"), t.clone()])).collect::<Vec<_>>();
        walk(&mut h, &order, bounds, |id| {
            let row = id.trim_end_matches(".fold").trim_end_matches(".drag");
            row.starts_with("workspace.explorer.row.").then(|| row.to_string())
        });
        assert_eq!(h.state().explorer.scroll.offset, 0.0, "{theme:?}: Shift+Tab took the tree back to its top");
        past_the_edge(&mut h, &rows, (30, &format!("{}.drag", rows[30])), (&rows[29], true), bounds);
        past_the_edge(&mut h, &rows, (31, &rows[31]), (&format!("{}.drag", rows[32]), false), bounds);
        focus(&mut h, &rows[0]);
        pages(&mut h, &rows, bounds, holds);
        h.ctx.memory_mut(|m| m.surrender_focus(crate::widgets::egui_id(&rows[0])));
        let at = rect_of(&h, &rows[0]).center();
        click(&mut h, at);
        assert!(h.state().explorer.focused && selected(&h, &rows[0]), "{theme:?}: the tree has the keys");
        pages(&mut h, &rows, bounds, selected);
        key(&mut h, egui::Key::End, egui::Modifiers::CTRL.plus(egui::Modifiers::COMMAND));
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        assert!(selected(&h, &rows[1]) && h.state().explorer.scroll.offset == 0.0, "{theme:?}: not with the control key");
        h.state_mut().in_window_menu = true;
        h.run();
        open_file_with(&mut h, egui::Key::End, egui::Modifiers::NONE, false);
        assert!(selected(&h, &rows[1]) && h.state().explorer.scroll.offset == 0.0, "{theme:?}: with the click that opens the menu bar");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        for (key_, to) in [(egui::Key::End, 60), (egui::Key::Home, 0), (egui::Key::PageDown, 0), (egui::Key::End, 60), (egui::Key::PageUp, 0)] {
            crate::panels::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [] })).unwrap();
            key(&mut h, key_, egui::Modifiers::NONE);
            assert!(selected(&h, &rows[to]) && whole(&h, &rows[to], bounds), "{theme:?}: {key_:?} with nothing selected");
        }
        h.state_mut().explorer.filter = "none of them".into();
        crate::panels::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [] })).unwrap();
        key(&mut h, egui::Key::End, egui::Modifiers::NONE);
        assert!(h.state().session.as_ref().unwrap().view().selection.is_empty(), "{theme:?}: nothing selected in an empty tree");
    });
}

#[test]
fn models_works_out_its_rows_once_a_change_and_lays_out_what_shows() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let add = |h: &mut Harness<'static, Shell>, names: std::ops::Range<usize>| {
        for n in names {
            crate::panels::run(h.state_mut(), "sketch.package.add", serde_json::json!({ "name": format!("p{n:03}") })).unwrap();
        }
        h.run();
    };
    let laid_out = |h: &Harness<'static, Shell>| {
        ids(h).into_iter().filter(|id| id.strip_prefix("workspace.explorer.row.").is_some_and(|u| !u.contains('.'))).collect::<Vec<_>>()
    };
    let asked = |h: &mut Harness<'static, Shell>| {
        SKETCH_TREES.set(0);
        h.step();
        SKETCH_TREES.get()
    };
    add(&mut h, 0..100);
    let few = laid_out(&h).len();
    assert!(few < 40, "the rows that show, of 100: {few}");
    assert_eq!([asked(&mut h), asked(&mut h)], [0, 0], "a frame over the model as it was");
    add(&mut h, 100..300);
    let rows = laid_out(&h);
    let newest = crate::panels::run(h.state_mut(), "sketch.package.add", serde_json::json!({ "name": "p300" })).unwrap()["id"].clone();
    assert_eq!(asked(&mut h), 301, "a change to the model asks for each package's rows once");
    h.run();
    assert!(laid_out(&h).contains(&format!("workspace.explorer.row.{}", newest.as_str().unwrap())), "the new package's row, followed into view");
    assert_eq!((rows.len(), laid_out(&h).len()), (few, few), "as many rows of 300 as of 100");
    h.state_mut().explorer.filter = "p29".into();
    assert_eq!((asked(&mut h), asked(&mut h)), (301, 0), "a filter asks once");
    h.state_mut().explorer.filter.clear();
    crate::i18n::set_language("de");
    assert_eq!((asked(&mut h), asked(&mut h)), (301, 0), "a language asks once");
    crate::i18n::set_language("en");
    h.run();
    crate::panels::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [] })).unwrap();
    h.state_mut().explorer.scroll.offset = 0.0;
    h.run();
    let top = crate::explorer::rows(h.state().notation_uis, h.state().session.as_ref().unwrap().doc(), &h.state().explorer);
    let far = format!("workspace.explorer.row.{}", top[250].id);
    assert!(!laid_out(&h).contains(&far), "row 250 out of view");
    focus(&mut h, &far);
    assert!(holds(&h, &far) && laid_out(&h).contains(&far), "row 250 brought into view with the keyboard");
}

#[test]
fn a_row_folded_away_asks_for_no_rows_until_the_model_changes() {
    let (mut h, customer) = table_harness();
    let row = format!("workspace.explorer.row.{customer}");
    assert!(ids(&h).contains(&row));
    h.state_mut().explorer.expanded.clear();
    h.run();
    let folded = |h: &Harness<'static, Shell>| !ids(h).contains(&row) && crate::explorer::has_keys(h.state());
    let asked = |h: &mut Harness<'static, Shell>| {
        SKETCH_TREES.set(0);
        h.run_steps(3);
        SKETCH_TREES.get()
    };
    assert!(folded(&h), "its row is out of sight and Models has the keys");
    assert_eq!(asked(&mut h), 0, "frames over the model as it was");
    crate::panels::run(h.state_mut(), "element.describe", serde_json::json!({ "element": customer, "text": "Who buys" })).unwrap();
    assert_eq!(asked(&mut h), 2, "a change asks once for the rows and once for the row folded away");
    assert!(folded(&h));
    crate::panels::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [] })).unwrap();
    assert!(!crate::explorer::has_keys(h.state()), "nothing selected");
}

fn table_harness() -> (Harness<'static, Shell>, String) {
    table_harness_in(ThemeKind::Light)
}

fn table_harness_in(theme: ThemeKind) -> (Harness<'static, Shell>, String) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
    let (schema, customer) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let schema = id(s.execute("sketch.package.add", &serde_json::json!({ "name": "Shop" })).unwrap().value);
        let customer = id(s.execute("sketch.class.add", &serde_json::json!({ "package": schema, "name": "Customer" })).unwrap().value);
        s.execute("sketch.attribute.add", &serde_json::json!({ "class": customer, "name": "customer_id" })).unwrap();
        s.execute("sketch.attribute.add", &serde_json::json!({ "class": customer, "name": "email" })).unwrap();
        s.execute("view.select", &serde_json::json!({ "ids": [customer] })).unwrap();
        (schema, customer)
    };
    let _ = schema;
    h.run();
    (h, customer)
}

fn st_body(h: &Harness<'static, Shell>, id: archforge_mof::Uuid) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    st.get(st.by_uuid(id).unwrap(), archforge_core::skill::BODY).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

#[test]
fn the_skills_plus_makes_a_skill_and_opens_it_with_the_name_ready() {
    let (mut h, customer) = table_harness();
    {
        let s = h.state_mut().session.as_mut().unwrap();
        let st = s.doc();
        let schema = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::PACKAGE)).unwrap();
        let schema_id = st.uuid(schema).unwrap().to_string();
        s.execute("skill.add", &serde_json::json!({ "subject": schema_id, "name": "Class naming", "applies_to": "class", "triggers": ["naming"] }))
            .unwrap();
        s.execute("view.select", &serde_json::json!({ "ids": [customer] })).unwrap();
    }
    let at = rect_of(&h, "workspace.panels.skills").center();
    click(&mut h, at);
    let found = ids(&h);
    assert_eq!(found.iter().filter(|i| i.starts_with("workspace.skills.row.")).count(), 1, "the schema's skill is inherited: {found:?}");
    let at = rect_of(&h, "workspace.skills.add").center();
    click(&mut h, at);
    h.run();
    let skill = h.state().canvas.active.expect("the new skill's tab is active");
    let name_id = crate::widgets::egui_id("workspace.skill.name");
    assert!(h.ctx.memory(|m| m.has_focus(name_id)), "the name has the keyboard");
    let st = h.state().session.as_ref().unwrap().doc();
    let obj = st.by_uuid(skill).unwrap();
    assert_eq!(archforge_core::skills::name_of(st, obj), "Skill 1");
    let customer_obj = st.by_uuid(archforge_mof::Uuid::parse(&customer).unwrap()).unwrap();
    assert_eq!(archforge_core::skills::subject_of(st, obj), Some(customer_obj));
    h.event(egui::Event::Text("Customer naming".into()));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    let st = h.state().session.as_ref().unwrap().doc();
    assert_eq!(archforge_core::skills::name_of(st, st.by_uuid(skill).unwrap()), "Customer naming");
    h.run();
    let body = st_body(&h, skill);
    assert!(body.starts_with("---\nname: customer-naming\n") && body.contains("\n# Customer naming\n") && body.contains("## Rules"), "{body}");
    let at = rect_of(&h, &format!("workspace.skills.remove.{skill}")).center();
    click(&mut h, at);
    h.run();
    assert!(h.state().session.as_ref().unwrap().doc().by_uuid(skill).is_none_or(|o| !h.state().session.as_ref().unwrap().doc().is_alive(o)));
    assert!(!h.state().canvas.tabs.contains(&skill), "its tab went with it");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    crate::canvas::open(h.state_mut(), skill);
    h.run();
    let found = ids(&h);
    assert!(!found.iter().any(|i| i.starts_with("workspace.skill.when") || i == "workspace.skill.applies"), "{found:?}");
    let found = ids(&h);
    assert_eq!(found.iter().filter(|i| i.starts_with("workspace.skills.row.")).count(), 2, "own and inherited: {found:?}");
    let at = rect_of(&h, "workspace.skills.add").center();
    click(&mut h, at);
    h.run();
    h.event(egui::Event::Text("Customer naming".into()));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    let doc = h.state().canvas.skills.iter().find(|d| Some(d.skill) == h.state().canvas.active).unwrap();
    assert!(doc.settings_refused.is_some(), "{doc:?}");
    let second = h.state().canvas.active.unwrap();
    let at = rect_of(&h, "workspace.skill.remove").center();
    click(&mut h, at);
    h.run();
    assert!(!h.state().canvas.tabs.contains(&second));
}

#[test]
fn a_skill_name_refused_in_its_tab_says_why_in_plain_words() {
    for (language, theme) in [("en", ThemeKind::Light), ("en", ThemeKind::Dark), ("de", ThemeKind::Light), ("de", ThemeKind::Dark)] {
        let (mut h, customer) = table_harness();
        h.state_mut().state.theme = theme;
        h.state_mut().state.language = language.into();
        h.run();
        {
            let s = h.state_mut().session.as_mut().unwrap();
            s.execute("skill.add", &serde_json::json!({ "subject": customer, "name": "Customer naming" })).unwrap();
            s.execute("view.select", &serde_json::json!({ "ids": [customer] })).unwrap();
        }
        let at = rect_of(&h, "workspace.panels.skills").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.skills.add").center();
        click(&mut h, at);
        h.run();
        h.event(egui::Event::Text("Customer naming".into()));
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        h.run();
        let doc = h.state().canvas.skills.iter().find(|d| Some(d.skill) == h.state().canvas.active).unwrap();
        let refused = doc.settings_refused.clone().unwrap_or_else(|| panic!("{language} {theme:?}: refused"));
        let what = crate::i18n::tr_ctx("refusal", "a skill");
        if language == "de" {
            assert_ne!(what, "a skill", "{theme:?}: the catalogue has the kind in German");
        }
        let said = crate::i18n::fmt(&crate::i18n::tr("There is {what} named {name} already."), &[("what", &what), ("name", "Customer naming")]);
        assert_eq!(refused, said, "{language} {theme:?}: the kind and the other skill's name, in the chosen language");
    }
    crate::i18n::set_language("en");
}

#[test]
fn a_skill_opens_in_its_own_tab_and_keeps_its_markdown() {
    let (mut h, customer) = table_harness();
    let skill = {
        let s = h.state_mut().session.as_mut().unwrap();
        let out = s.execute("skill.add", &serde_json::json!({ "subject": customer, "name": "Customer naming", "body": "Use names." })).unwrap();
        s.execute("view.select", &serde_json::json!({ "ids": [customer] })).unwrap();
        out.value["id"].as_str().unwrap().to_string()
    };
    let uuid = archforge_mof::Uuid::parse(&skill).unwrap();
    let body = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        st.get(st.by_uuid(uuid).unwrap(), archforge_core::skill::BODY).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
    };
    let at = rect_of(&h, "workspace.panels.skills").center();
    click(&mut h, at);
    let at = rect_of(&h, &format!("workspace.skills.row.{skill}")).left_center() + egui::vec2(40.0, 0.0);
    click(&mut h, at);
    assert_eq!(h.state().canvas.active, Some(uuid));
    assert!(h.state().canvas.tabs.contains(&uuid));
    let found = ids(&h);
    for id in ["workspace.skill.text", "workspace.skill.format.bold", "workspace.skill.preview", &format!("workspace.tabs.{skill}")] {
        assert!(found.iter().any(|f| f == id), "{id} in {found:?}");
    }
    h.state_mut().canvas.skills[0].selection = Some((4, 9));
    let at = rect_of(&h, "workspace.skill.format.bold").center();
    click(&mut h, at);
    assert_eq!(h.state().canvas.skills[0].text, "Use **names**.");
    let at = rect_of(&h, "workspace.skill.preview").center();
    click(&mut h, at);
    assert!(h.state().canvas.skills[0].preview);
    assert_eq!(body(&h), "Use **names**.");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(h.state().canvas.skills[0].text, "Use names.");
    let at = rect_of(&h, "workspace.skill.preview").center();
    click(&mut h, at);
    h.state_mut().canvas.skills[0].link = Some("https://example.com/naming".into());
    h.run();
    assert!(ids(&h).iter().any(|i| i == "workspace.skill.link.open"));
    let at = rect_of(&h, "workspace.skill.link.cancel").center();
    click(&mut h, at);
    assert_eq!(h.state().canvas.skills[0].link, None);
    h.state_mut().canvas.skills[0].text = "Use\u{200B}names".into();
    let at = rect_of(&h, &format!("workspace.tabs.{skill}.close")).center();
    click(&mut h, at);
    assert_eq!(h.state().canvas.active, Some(uuid), "the refused text stays open");
    assert!(h.state().canvas.skills[0].refused.is_some());
    let project = h.state().active.unwrap();
    h.state_mut().close_tab(project);
    assert!(matches!(h.state().ask, Some(crate::close_ask::Ask::Unsaved { .. })));
    h.state_mut().ask = None;
    h.state_mut().save_and_close(project);
    h.run();
    assert_eq!(h.state().active, Some(project));
    assert!(h.state().tabs[project].close_error.is_some() && !h.state().tabs[project].closing());
    assert_eq!(h.state().canvas.active, Some(uuid));
    h.state_mut().canvas.skills[0].text = "# Naming".into();
    let at = rect_of(&h, &format!("workspace.tabs.{skill}.close")).center();
    click(&mut h, at);
    assert!(h.state().canvas.tabs.is_empty());
    assert_eq!(body(&h), "# Naming");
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
        let schema = st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::PACKAGE)).unwrap()).unwrap().to_string();
        let order = id(s.execute("sketch.class.add", &serde_json::json!({ "package": schema, "name": "Order" })).unwrap().value);
        s.execute("sketch.attribute.add", &serde_json::json!({ "class": order, "name": "order_id" })).unwrap();
        let places = id(s.execute("sketch.association.add", &serde_json::json!({ "from": customer, "to": order, "name": "places" })).unwrap().value);
        let diagram = id(s.execute("diagram.add", &serde_json::json!({ "kind": SKETCH, "element": schema, "name": "Shop schema" })).unwrap().value);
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
    crate::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&diagram).unwrap());
    h.run();
    (h, customer, diagram)
}

fn look(h: &Harness<'static, Shell>, o: archforge_mof::Obj) -> crate::canvas::Look {
    let st = h.state().session.as_ref().unwrap().doc();
    let prop = if st.class_of(o).ok() == Some(archforge_diagram::NODE) { archforge_diagram::node::STYLE } else { archforge_diagram::edge::STYLE };
    crate::canvas::look_of(st, o, prop)
}

#[test]
fn a_refused_appearance_change_is_read_out_as_a_status() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, customer, _) = diagram_harness();
        h.state_mut().state.theme = theme;
        let at = rect_of(&h, "workspace.panels.appearance").center();
        click(&mut h, at);
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [customer] })).unwrap();
        h.run();
        h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
        let at = rect_of(&h, "workspace.appearance.fill.2").center();
        click(&mut h, at);
        h.run();
        h.state_mut().session.as_mut().unwrap().set_read_only(false).unwrap();
        let notice = h.state().panels.notice.clone().unwrap_or_default();
        assert!(!notice.is_empty(), "{theme:?}: refused");
        let status = h.get_by_label(&notice).accesskit_node();
        assert_eq!((status.role(), status.live()), (egui::accesskit::Role::Status, egui::accesskit::Live::Polite), "{theme:?}: read out");
        assert!(rect_of(&h, "workspace.appearance.notice").top() > rect_of(&h, "workspace.appearance.defaults").bottom(), "{theme:?}");
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
        h.run();
        assert_eq!(h.state().panels.notice, None, "{theme:?}: gone with the selection");
        assert!(h.query_by_label(&notice).is_none(), "{theme:?}: and no longer read out");
    }
}

#[test]
fn a_refused_appearance_change_says_why_in_plain_words() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for control in ["workspace.appearance.fill.2", "workspace.appearance.defaults"] {
            let (mut h, customer, _) = diagram_harness();
            h.state_mut().state.theme = theme;
            let at = rect_of(&h, "workspace.panels.appearance").center();
            click(&mut h, at);
            h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [customer] })).unwrap();
            h.run();
            h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
            let at = rect_of(&h, control).center();
            click(&mut h, at);
            h.state_mut().session.as_mut().unwrap().set_read_only(false).unwrap();
            let notice = h.state().panels.notice.clone().unwrap_or_else(|| panic!("{theme:?}, {control}: refused"));
            assert_eq!(notice, crate::i18n::tr("The model cannot be changed at the moment; nothing was changed."), "{theme:?}, {control}");
        }
    }
}

fn read_out(h: &Harness<'static, Shell>, words: &str, id: &str) {
    use egui_kittest::kittest::{NodeT, Queryable};
    let status = h.get_by_label(words).accesskit_node();
    assert_eq!((status.role(), status.live()), (egui::accesskit::Role::Status, egui::accesskit::Live::Polite), "{words}: read out");
    assert!(ids(h).iter().any(|i| i == id), "{words}: recorded as {id}");
}

#[test]
fn appearance_styles_the_selection_on_this_diagram() {
    let (mut h, customer, diagram) = diagram_harness();
    let (node, edge, places) = {
        let st = h.state().session.as_ref().unwrap().doc();
        let customer = st.by_uuid(archforge_mof::Uuid::parse(&customer).unwrap()).unwrap();
        let d = st.by_uuid(archforge_mof::Uuid::parse(&diagram).unwrap()).unwrap();
        let first = |p| st.list(d, p).unwrap().iter().filter_map(archforge_mof::Value::as_ref).next().unwrap();
        let node = st
            .list(d, archforge_diagram::diagram::NODE)
            .unwrap()
            .iter()
            .filter_map(archforge_mof::Value::as_ref)
            .find(|n| st.get(*n, archforge_diagram::node::ELEMENT).ok().and_then(|v| v.as_ref()) == Some(customer))
            .unwrap();
        let edge = first(archforge_diagram::diagram::EDGE);
        let places = st.get(edge, archforge_diagram::edge::ELEMENT).unwrap().as_ref().unwrap();
        (node, edge, st.uuid(places).unwrap().to_string())
    };
    let at = rect_of(&h, "workspace.panels.appearance").center();
    click(&mut h, at);
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
    h.run();
    let shown: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with("workspace.appearance.")).collect();
    assert!(!shown.is_empty() && shown.iter().all(|i| i.starts_with("workspace.appearance.routing.")), "{shown:?}");
    let diagram_way = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        let e = st
            .list(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM)).unwrap(), archforge_diagram::diagram::EDGE)
            .unwrap()[0]
            .as_ref()
            .unwrap();
        archforge_diagram::route::way_of(st, e)
    };
    let at = rect_of(&h, "workspace.appearance.routing.right-angled").center();
    click(&mut h, at);
    h.run();
    assert_eq!(diagram_way(&h), archforge_diagram::Way::Avoiding, "right angles go around the tables at first");
    let at = rect_of(&h, "workspace.appearance.routing.avoid").center();
    click(&mut h, at);
    h.run();
    assert_eq!(diagram_way(&h), archforge_diagram::Way::RightAngled);
    let at = rect_of(&h, "workspace.appearance.routing.straight").center();
    click(&mut h, at);
    h.run();
    assert_eq!(diagram_way(&h), archforge_diagram::Way::Straight);
    assert!(!ids(&h).iter().any(|i| i == "workspace.appearance.routing.avoid"), "the switch is for right angles only");
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [customer] })).unwrap();
    h.run();
    let at = rect_of(&h, "workspace.appearance.fill.2").center();
    click(&mut h, at);
    assert_eq!(look(&h, node).fill, crate::canvas::colour("#EBF0FE"));
    let at = rect_of(&h, "workspace.appearance.border-width.3").center();
    click(&mut h, at);
    assert_eq!((look(&h, node).fill, look(&h, node).width), (crate::canvas::colour("#EBF0FE"), Some(3.0)));
    let at = rect_of(&h, "workspace.appearance.text.own").center();
    click(&mut h, at);
    assert!(h.state().panels.picker.is_some());
    h.state_mut().panels.picker.as_mut().unwrap().hsv = [0.0, 1.0, 0.8];
    h.run();
    assert_eq!(look(&h, node).text, None, "nothing changes before Apply");
    let at = rect_of(&h, "workspace.appearance.picker.apply").center();
    click(&mut h, at);
    assert!(h.state().panels.picker.is_none());
    assert_eq!(look(&h, node).text, crate::canvas::colour("#CC0000"));
    let at = rect_of(&h, "workspace.appearance.text.own").center();
    click(&mut h, at);
    let at = rect_of(&h, "workspace.appearance.picker.code").center();
    click(&mut h, at);
    key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
    h.event(egui::Event::Text("#00CC00".into()));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    assert!(h.state().panels.picker.is_none(), "applied");
    assert_eq!(look(&h, node).text, crate::canvas::colour("#00CC00"));
    let at = rect_of(&h, "workspace.appearance.text.diagram").center();
    click(&mut h, at);
    assert_eq!((look(&h, node).text, look(&h, node).fill), (None, crate::canvas::colour("#EBF0FE")));
    let at = rect_of(&h, "workspace.appearance.defaults").center();
    click(&mut h, at);
    assert_eq!(look(&h, node), crate::canvas::Look::default());
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(look(&h, node).width, Some(3.0));
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [places] })).unwrap();
    h.run();
    assert!(!ids(&h).iter().any(|i| i.starts_with("workspace.appearance.fill.")), "a line has no fill");
    let at = rect_of(&h, "workspace.appearance.line.1").center();
    click(&mut h, at);
    assert_eq!(look(&h, edge).stroke, crate::canvas::colour("#C25E0A"));
    let at = rect_of(&h, "workspace.appearance.line-width.2").center();
    click(&mut h, at);
    assert_eq!(look(&h, edge).width, Some(2.0));
    let at = rect_of(&h, "workspace.appearance.routing.curved").center();
    click(&mut h, at);
    assert_eq!(archforge_diagram::route::way_of(h.state().session.as_ref().unwrap().doc(), edge), archforge_diagram::Way::Curved);
    assert_eq!((look(&h, edge).stroke, look(&h, edge).width), (crate::canvas::colour("#C25E0A"), Some(2.0)));
    assert!(h.state().canvas.key_status);
    let at = rect_of(&h, "workspace.appearance.key-status").center();
    click(&mut h, at);
    assert!(!h.state().canvas.key_status, "the line colours show");
}

#[test]
fn the_control_channel_runs_commands_through_the_open_session() {
    use crate::control::answer;
    use serde_json::json;
    let mut home = harness(ThemeKind::Light);
    assert_eq!(answer(home.state_mut(), "document.inspect", &json!({})).unwrap()["open"], false);
    assert!(answer(home.state_mut(), "engine.commands", &json!({})).unwrap_err().contains("no project is open"));
    let (mut h, _) = table_harness();
    let schema = {
        let st = h.state().session.as_ref().unwrap().doc();
        st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::PACKAGE)).unwrap()).unwrap().to_string()
    };
    let count = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::CLASS)).count()
    };
    let before = count(&h);
    let listed = answer(h.state_mut(), "engine.commands", &json!({ "filter": "class" })).unwrap();
    assert!(listed["commands"].as_array().unwrap().iter().any(|c| c["id"] == "sketch.class.add"));
    let described = answer(h.state_mut(), "engine.describe", &json!({ "command": "sketch.class.add" })).unwrap();
    assert!(described["params"].as_array().unwrap().iter().any(|p| p["key"] == "name"));
    let out = answer(h.state_mut(), "engine.execute", &json!({ "command": "sketch.class.add", "params": { "package": schema, "name": "Invoice" } }))
        .unwrap();
    assert!(out["result"]["id"].is_string());
    assert_eq!(count(&h), before + 1);
    answer(h.state_mut(), "engine.undo", &json!({})).unwrap();
    assert_eq!(count(&h), before);
    let steps = json!([
        { "command": "sketch.class.add", "params": { "package": schema, "name": "Payment" } },
        { "command": "sketch.attribute.add", "params": { "class": "$0.id", "name": "payment_id" } },
    ]);
    let out = answer(h.state_mut(), "engine.batch", &json!({ "label": "Add payment", "steps": steps })).unwrap();
    assert_eq!(out["results"].as_array().unwrap().len(), 2);
    assert_eq!(count(&h), before + 1);
    let bad = json!([
        { "command": "sketch.class.add", "params": { "package": schema, "name": "Refund" } },
        { "command": "sketch.attribute.add", "params": { "class": "$5.id", "name": "x" } },
    ]);
    let why = answer(h.state_mut(), "engine.batch", &json!({ "steps": bad })).unwrap_err();
    assert!(why.contains("rolled back") && why.contains("step 1"), "{why}");
    assert_eq!(count(&h), before + 1, "nothing of the failed batch stays");
    assert!(answer(h.state_mut(), "engine.nope", &json!({})).unwrap_err().contains("engine.execute"));
    assert!(answer(h.state_mut(), "engine.execute", &json!({ "cmd": "x" })).unwrap_err().contains("command, params"));
    let inspected = answer(h.state_mut(), "document.inspect", &json!({})).unwrap();
    assert_eq!((inspected["open"].clone(), inspected["undo"].clone()), (json!(true), json!("Add payment")));
    assert!(answer(h.state_mut(), "ui.inspect", &json!({})).unwrap()["controls"].as_array().is_some_and(|c| !c.is_empty()));
}

fn drag_through(h: &mut Harness<'static, Shell>, points: &[egui::Pos2]) {
    h.event(egui::Event::PointerMoved(points[0]));
    h.event(egui::Event::PointerButton { pos: points[0], button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run();
    for p in &points[1..] {
        h.event(egui::Event::PointerMoved(*p));
        h.run();
    }
    let last = points[points.len() - 1];
    h.event(egui::Event::PointerButton { pos: last, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run();
}

#[test]
fn the_minimap_viewport_drags_the_view_without_the_map_rescaling_under_it() {
    let (mut h, _, _) = diagram_harness();
    let map = rect_of(&h, "workspace.minimap.view");
    let start = map.center();
    click(&mut h, start);
    let centred = h.state().canvas.pan;
    let to = start + egui::vec2(20.0, 8.0);
    drag_through(&mut h, &[start, to]);
    let one_step = h.state().canvas.pan;
    assert!(one_step.x < centred.x - 1.0 && one_step.y < centred.y - 1.0, "{centred:?} -> {one_step:?}");
    assert!(h.state().canvas.minimap_drag.is_none(), "letting go ends the drag");
    let (mut h, _, _) = diagram_harness();
    click(&mut h, start);
    drag_through(&mut h, &[start, start + egui::vec2(7.0, 3.0), start + egui::vec2(14.0, 5.0), to]);
    let stepped = h.state().canvas.pan;
    assert!((stepped - one_step).length() < 0.5, "{one_step:?} vs {stepped:?}");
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
    if st.class_of(o).ok() == Some(archforge_diagram::DIAGRAM) { crate::diagrams::diagram_name(st, o) } else { archforge_core::name_of(st, o) }
}

#[test]
fn enter_on_new_diagrams_focused_cancel_cancels_and_on_a_card_goes_on() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let before = h.state().session.as_ref().unwrap().doc().alive().count();
    let at = rect_of(&h, "workspace.tabs.add").center();
    click(&mut h, at);
    h.ctx.memory_mut(|m| m.request_focus(crate::widgets::egui_id("workspace.new-diagram.cancel")));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(h.state().diagrams.new.is_none(), "Cancel took Enter");
    assert_eq!(h.state().session.as_ref().unwrap().doc().alive().count(), before, "nothing made");
    let at = rect_of(&h, "workspace.tabs.add").center();
    a_while_later(&mut h);
    click(&mut h, at);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.step), Some(crate::diagrams::Step::Type));
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.step), Some(crate::diagrams::Step::Details));
}

fn node_ids(h: &Harness<'static, Shell>) -> Vec<String> {
    ids(h).iter().filter(|i| i.starts_with("workspace.canvas.node.")).cloned().collect()
}

fn node_bounds(h: &Harness<'static, Shell>, node: &str) -> archforge_diagram::Rect {
    let st = h.state().session.as_ref().unwrap().doc();
    let n = st.by_uuid(archforge_mof::Uuid::parse(node).unwrap()).unwrap();
    archforge_diagram::grid::bounds_of(st, n)
}

#[test]
fn dragging_moves_and_resizes_nodes_and_the_arrange_bar_aligns_two() {
    let (mut h, _customer, _diagram) = diagram_harness();
    let nodes = node_ids(&h);
    let customer_node = nodes.iter().min_by(|a, b| rect_of(&h, a).left().total_cmp(&rect_of(&h, b).left())).unwrap().clone();
    let order_node = nodes.iter().find(|n| **n != customer_node).unwrap().clone();
    let zoom = h.state().canvas.zoom;
    let before = node_bounds(&h, customer_node.trim_start_matches("workspace.canvas.node."));
    let from = rect_of(&h, &customer_node).center();
    drag(&mut h, from, from + egui::vec2(60.0, 30.0));
    let after = node_bounds(&h, customer_node.trim_start_matches("workspace.canvas.node."));
    assert!(((after.x - before.x) as f32 - 60.0 / zoom).abs() < 1.0, "{before:?} -> {after:?}");
    assert!(((after.y - before.y) as f32 - 30.0 / zoom).abs() < 1.0);
    assert!(h.state().canvas.gesture.is_none());
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute("edit.undo", &serde_json::Value::Null).unwrap();
    h.run();
    let back = node_bounds(&h, customer_node.trim_start_matches("workspace.canvas.node."));
    assert!((back.x - before.x).abs() < 0.01 && (back.y - before.y).abs() < 0.01, "one undo restores the place");
    let at = rect_of(&h, &customer_node).center();
    click(&mut h, at);
    let ring = rect_of(&h, &customer_node).expand(4.0);
    drag(&mut h, ring.right_bottom(), ring.right_bottom() + egui::vec2(40.0, 20.0));
    let sized = node_bounds(&h, customer_node.trim_start_matches("workspace.canvas.node."));
    assert!((sized.width as f32 - (before.width as f32 + 40.0 / zoom)).abs() < 1.0, "{sized:?}");
    assert!((sized.height as f32 - (before.height as f32 + 20.0 / zoom)).abs() < 1.0);
    let at = rect_of(&h, &order_node).center();
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event_modifiers(
            egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::SHIFT },
            egui::Modifiers::SHIFT,
        );
    }
    h.run();
    assert_eq!(h.state().session.as_ref().unwrap().view().selection.len(), 2);
    assert!(ids(&h).iter().any(|i| i == "workspace.canvas.arrange.left"), "{:?}", ids(&h));
    let at = rect_of(&h, "workspace.canvas.arrange.left").center();
    click(&mut h, at);
    let a = node_bounds(&h, customer_node.trim_start_matches("workspace.canvas.node."));
    let b = node_bounds(&h, order_node.trim_start_matches("workspace.canvas.node."));
    assert!((a.x - b.x).abs() < 0.01, "aligned left: {a:?} {b:?}");
    key(&mut h, egui::Key::ArrowRight, egui::Modifiers::NONE);
    let a2 = node_bounds(&h, customer_node.trim_start_matches("workspace.canvas.node."));
    assert!((a2.x - a.x - 1.0).abs() < 0.01, "{a:?} -> {a2:?}");
}

fn drag_by(h: &mut Harness<'static, Shell>, button: egui::PointerButton, from: egui::Pos2, to: egui::Pos2) {
    h.event(egui::Event::PointerMoved(from));
    h.event(egui::Event::PointerButton { pos: from, button, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run();
    h.event(egui::Event::PointerMoved(to));
    h.run();
    h.event(egui::Event::PointerButton { pos: to, button, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run();
}

#[test]
fn the_marquee_selects_what_it_crosses_and_a_middle_drag_only_pans() {
    let (mut h, _customer, _diagram) = diagram_harness();
    let nodes = node_ids(&h);
    let customer_node = nodes.iter().min_by(|a, b| rect_of(&h, a).left().total_cmp(&rect_of(&h, b).left())).unwrap().clone();
    let id = customer_node.trim_start_matches("workspace.canvas.node.").to_string();
    let before = node_bounds(&h, &id);
    let pan = h.state().canvas.pan;
    let from = rect_of(&h, &customer_node).center();
    drag_by(&mut h, egui::PointerButton::Middle, from, from + egui::vec2(30.0, 10.0));
    assert_eq!(node_bounds(&h, &id), before, "a middle drag moves no node");
    assert!(h.state().canvas.gesture.is_none());
    assert!((h.state().canvas.pan - pan - egui::vec2(30.0, 10.0)).length() < 1.0, "it panned");
    assert_eq!(selected_name(&h), "Shop schema", "the selection is untouched");
    let canvas = rect_of(&h, "workspace.canvas");
    let a = rect_of(&h, &customer_node);
    let other = nodes.iter().find(|n| **n != customer_node).map(|n| rect_of(&h, n)).unwrap();
    drag(&mut h, egui::pos2(canvas.left() + 10.0, a.top() - 10.0), egui::pos2(other.right() + 10.0, other.bottom() + 10.0));
    assert_eq!(h.state().session.as_ref().unwrap().view().selection.len(), 2, "both tables selected");
    let a0 = node_bounds(&h, &id);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert!((node_bounds(&h, &id).y - a0.y - 2.0).abs() < 0.01);
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute("edit.undo", &serde_json::Value::Null).unwrap();
    h.run();
    assert!((node_bounds(&h, &id).y - a0.y).abs() < 0.01, "one undo takes both nudges back");
}

#[test]
fn a_name_refused_on_the_canvas_says_why_in_plain_words() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _customer, _diagram) = diagram_harness();
        h.state_mut().state.theme = theme;
        h.state_mut().state.language = "de".into();
        h.run();
        let nodes = node_ids(&h);
        let customer = nodes.iter().min_by(|a, b| rect_of(&h, a).left().total_cmp(&rect_of(&h, b).left())).unwrap().clone();
        let at = rect_of(&h, &customer).left_top() + egui::vec2(60.0, 30.0);
        double_click(&mut h, at);
        h.state_mut().canvas.rename.as_mut().unwrap_or_else(|| panic!("{theme:?}: the name opened")).text = String::new();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        let said = crate::i18n::tr("A name can't be empty.");
        assert_ne!(said, "A name can't be empty.", "{theme:?}: the catalogue has it in German");
        let refused = h.state().canvas.rename.as_ref().and_then(|r| r.refused.clone());
        assert_eq!(refused.as_deref(), Some(said.as_str()), "{theme:?}");
    }
    crate::i18n::set_language("en");
}

fn with_a_refused_name(theme: ThemeKind) -> (Harness<'static, Shell>, String) {
    let (mut h, _customer, diagram) = diagram_harness();
    h.state_mut().state.theme = theme;
    let nodes = node_ids(&h);
    let customer = nodes.iter().min_by(|a, b| rect_of(&h, a).left().total_cmp(&rect_of(&h, b).left())).unwrap().clone();
    let at = rect_of(&h, &customer).left_top() + egui::vec2(60.0, 30.0);
    double_click(&mut h, at);
    h.state_mut().canvas.rename.as_mut().unwrap().text = String::new();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    (h, diagram)
}

#[test]
fn a_refused_text_on_the_canvas_takes_nothing_typed_in_a_dialog() {
    in_both_appearances(|theme| {
        for (note, dialog) in [false, true].into_iter().flat_map(|note| ["new", "about", "delete"].map(|dialog| (note, dialog))) {
            let (mut h, diagram) = with_a_refused_name(theme);
            if note {
                h.state_mut().canvas.rename = None;
                let s = h.state_mut().session.as_mut().unwrap();
                let made = s.execute("diagram.note", &serde_json::json!({ "diagram": diagram, "text": "Why", "x": 100, "y": 320 })).unwrap().value;
                h.run();
                let at = rect_of(&h, &format!("workspace.canvas.node.{}", made["id"].as_str().unwrap())).center();
                (0..2).for_each(|_| click(&mut h, at));
                h.state_mut().canvas.note_edit.as_mut().unwrap().text = String::new();
                key(&mut h, egui::Key::Enter, egui::Modifiers::COMMAND);
            }
            let id = if note { "workspace.canvas.note" } else { "workspace.canvas.rename" };
            let field = crate::widgets::egui_id(id);
            let open = |h: &Harness<'static, Shell>| {
                let c = &h.state().canvas;
                c.rename
                    .as_ref()
                    .map(|r| (r.text.clone(), r.refused.is_some()))
                    .or(c.note_edit.as_ref().map(|n| (n.text.clone(), n.refused.is_some())))
            };
            let refused = Some((String::new(), true));
            assert_eq!((open(&h), focused_on(&h, id)), (refused.clone(), true), "{theme:?}: {id}: refused on Enter, to be corrected");
            let before = h.state().session.as_ref().unwrap().token();
            match dialog {
                "new" => click_id(&mut h, "workspace.tabs.add"),
                "about" => click_id(&mut h, "workspace.header.help"),
                _ => {
                    crate::diagram_delete::open(h.state_mut(), archforge_mof::Uuid::parse(&diagram).unwrap());
                    h.run_steps(4);
                }
            }
            assert!(!crate::actions::free(h.state()), "{theme:?}: {dialog} opens");
            for typed in ["a", "b", "c", "d"] {
                h.event(egui::Event::Text(typed.into()));
                h.step();
                assert_ne!(h.ctx.memory(|m| m.focused()), Some(field), "{theme:?}: {id} behind {dialog}, at {typed}");
            }
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            h.run();
            assert!(crate::actions::free(h.state()), "{theme:?}: {dialog} closed");
            assert_eq!(open(&h), refused, "{theme:?}: {id} behind {dialog}: as it was");
            assert_eq!(h.state().session.as_ref().unwrap().token(), before, "{theme:?}: {id} behind {dialog}: nothing written");
        }
    });
}

#[test]
fn a_refused_name_stays_open_for_keys_that_are_not_its_own() {
    let press = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    let name = |h: &Harness<'static, Shell>| h.state().canvas.rename.as_ref().map(|r| r.text.clone());
    let (mut h, _) = with_a_refused_name(ThemeKind::Light);
    click_id(&mut h, "workspace.explorer.filter");
    h.event(egui::Event::Text("z".into()));
    h.step();
    assert!(focused_on(&h, "workspace.explorer.filter"));
    h.event(press(egui::Key::Escape));
    h.run();
    assert_eq!(name(&h).as_deref(), Some(""), "Escape in the filter");
    h.event(press(egui::Key::Escape));
    h.run();
    assert_eq!(name(&h), None, "Escape with no field holding the keyboard");

    for key in [egui::Key::Escape, egui::Key::Minus] {
        let (mut h, _) = with_a_refused_name(ThemeKind::Light);
        if key == egui::Key::Minus {
            h.state_mut().canvas.rename = None;
            h.state_mut().canvas.focused = true;
            h.run();
        }
        let (at, open, zoom) = (rect_of(&h, "workspace.tabs.add").center(), name(&h), h.state().canvas.zoom);
        let button =
            |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        h.event(egui::Event::PointerMoved(at));
        h.step();
        h.event(button(true));
        h.step();
        h.input_mut().events.extend([button(false), press(key)]);
        h.step();
        h.run();
        assert_eq!((name(&h), h.state().canvas.zoom), (open, zoom), "{key:?} as + is let go");
    }
}

#[test]
fn a_refused_name_leaves_the_keyboard_where_it_went() {
    for search in [false, true] {
        let (mut h, _) = with_a_refused_name(ThemeKind::Light);
        if search {
            click_id(&mut h, "workspace.header.search");
        } else {
            click_id(&mut h, "workspace.tabs.add");
            while h.state().diagrams.new.as_ref().unwrap().step != crate::diagrams::Step::Details {
                click_id(&mut h, "workspace.new-diagram.continue");
            }
            click_id(&mut h, "workspace.new-diagram.create");
            assert!(h.state().diagrams.new.is_none(), "made");
        }
        h.run();
        let before = h.state().session.as_ref().unwrap().token();
        for typed in ["a", "b", "c", "d"] {
            h.event(egui::Event::Text(typed.into()));
            h.step();
        }
        if search {
            assert_eq!(h.state().home_search.query, "abcd", "the search has it");
        } else {
            key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        }
        if search {
            let name = h.state().canvas.rename.as_ref().map(|r| r.text.as_str());
            assert_eq!(name, Some(""), "the name does not, and is still open");
        }
        assert_eq!(h.state().session.as_ref().unwrap().token(), before, "search {search}: nothing written");
    }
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
        let schema = st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::PACKAGE)).unwrap()).unwrap().to_string();
        let order = id(s.execute("sketch.class.add", &serde_json::json!({ "package": schema, "name": "Order" })).unwrap().value);
        s.execute("sketch.attribute.add", &serde_json::json!({ "class": order, "name": "order_id" })).unwrap();
        let diagram = id(s.execute("diagram.add", &serde_json::json!({ "kind": SKETCH, "element": schema, "name": "Shop schema" })).unwrap().value);
        s.execute("diagram.place", &serde_json::json!({ "diagram": diagram, "element": customer, "x": 100, "y": 100, "width": 240, "height": 166 }))
            .unwrap();
        s.execute("diagram.place", &serde_json::json!({ "diagram": diagram, "element": order, "x": 500, "y": 100, "width": 240, "height": 166 }))
            .unwrap();
        (order, diagram)
    };
    crate::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&diagram).unwrap());
    h.run();
    (h, customer, order)
}

#[test]
fn a_note_commits_on_its_own_chord_alone() {
    in_both_appearances(|theme| {
        let (mut h, _customer, diagram) = diagram_harness();
        h.state_mut().state.theme = theme;
        let s = h.state_mut().session.as_mut().unwrap();
        let note = s.execute("diagram.note", &serde_json::json!({ "diagram": diagram, "text": "Why", "x": 100, "y": 320 })).unwrap().value;
        let note = archforge_mof::Uuid::parse(note["id"].as_str().unwrap()).unwrap();
        h.run();
        let (mac, shift, alt) = (egui::Modifiers::MAC_CMD | egui::Modifiers::COMMAND, egui::Modifiers::SHIFT, egui::Modifiers::ALT);
        for (shape, extras, typed) in
            [(mac, vec![shift, alt, egui::Modifiers::CTRL], "Later"), (egui::Modifiers::CTRL | egui::Modifiers::COMMAND, vec![shift, alt], "Sooner")]
        {
            let at = rect_of(&h, &format!("workspace.canvas.node.{note}")).center();
            (0..2).for_each(|_| click(&mut h, at));
            h.state_mut().canvas.note_edit.as_mut().expect("its text is open").text = typed.into();
            for more in extras {
                key(&mut h, egui::Key::Enter, shape | more);
                assert_eq!(h.state().canvas.note_edit.as_ref().map(|n| n.text.as_str()), Some(typed), "{theme:?}: {:?}", shape | more);
            }
            key(&mut h, egui::Key::Enter, shape);
            assert!(h.state().canvas.note_edit.is_none(), "{theme:?}: {shape:?} commits");
            let st = h.state().session.as_ref().unwrap().doc();
            assert_eq!(st.get(st.by_uuid(note).unwrap(), archforge_diagram::node::TEXT).unwrap().as_str(), Some(typed), "{theme:?}");
        }
    });
}

#[test]
fn a_description_draft_left_by_clicking_another_row_stays_on_its_own() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, customer) = table_harness();
        h.state_mut().state.theme = theme;
        let (order, schema) = {
            let s = h.state_mut().session.as_mut().unwrap();
            let st = s.doc();
            let schema = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::PACKAGE)).unwrap();
            let schema = st.uuid(schema).unwrap();
            let out = s.execute("sketch.class.add", &serde_json::json!({ "package": schema.to_string(), "name": "Order" })).unwrap();
            (archforge_mof::Uuid::parse(out.value["id"].as_str().unwrap()).unwrap(), schema)
        };
        h.state_mut().explorer.expanded.insert(schema);
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [customer] })).unwrap();
        h.state_mut().state.show_panel(crate::state::Panel::Properties);
        h.run();
        let at = rect_of(&h, "workspace.properties.description").center();
        click(&mut h, at);
        h.event(egui::Event::Text("People who buy.".into()));
        h.run();
        let at = rect_of(&h, &format!("workspace.explorer.row.{order}")).center();
        click(&mut h, at);
        h.run();
        let s = h.state().session.as_ref().unwrap();
        let st = s.doc();
        let (customer, order) = (st.by_uuid(archforge_mof::Uuid::parse(&customer).unwrap()).unwrap(), st.by_uuid(order).unwrap());
        assert_eq!(s.view().selection, vec![order], "the row selected Order");
        let described = |o| s.view().of_element(st, o).map(|n| n.description(st, o)).unwrap_or_default();
        assert_eq!(described(customer), "People who buy.");
        assert_eq!(described(order), "", "Order is unchanged");
        assert!(h.state().panels.description.is_none(), "the draft is spent");
    }
}

#[test]
fn the_link_note_tool_drags_a_link_from_a_note_to_a_table_and_hands_back_to_select() {
    let (mut h, _customer, _order) = two_tables_harness();
    let nodes = node_ids(&h);
    let order_node = nodes.iter().max_by(|a, b| rect_of(&h, a).left().total_cmp(&rect_of(&h, b).left())).unwrap().clone();
    let note = {
        let s = h.state_mut().session.as_mut().unwrap();
        let d = s.view().open_diagram.unwrap();
        let d = s.doc().uuid(d).unwrap().to_string();
        let out = s.execute("diagram.note", &serde_json::json!({ "diagram": d, "text": "Why", "x": 380, "y": 400 })).unwrap();
        out.value["id"].as_str().unwrap().to_string()
    };
    h.run_steps(2);
    let note_node = format!("workspace.canvas.node.{note}");
    let at = rect_of(&h, "workspace.tools.link").center();
    click(&mut h, at);
    assert_eq!(h.state().canvas.tool, crate::canvas::Tool::Link);
    let (from, onto) = (rect_of(&h, &order_node).center(), rect_of(&h, &note_node).center());
    drag(&mut h, onto + egui::vec2(0.0, 200.0), from);
    assert_eq!(h.state().canvas.tool, crate::canvas::Tool::Link, "nothing linked, the tool stays");
    drag(&mut h, onto, from);
    let st = h.state().session.as_ref().unwrap().doc();
    let note_obj = st.by_uuid(archforge_mof::Uuid::parse(&note).unwrap());
    let links = st
        .alive()
        .filter(|o| {
            st.class_of(*o).ok() == Some(archforge_diagram::EDGE) && st.get(*o, archforge_diagram::edge::SOURCE).unwrap().as_ref() == note_obj
        })
        .count();
    assert_eq!(links, 1, "{:?}", h.state().canvas.notice);
    assert_eq!(h.state().canvas.tool, crate::canvas::Tool::Select, "the tool hands back to Select");
}

#[test]
fn the_models_tree_starts_folded_and_opens_all_at_once() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let (schema, entity, column) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let schema = id(s.execute("sketch.package.add", &serde_json::json!({ "name": "shop" })).unwrap().value);
        let entity = id(s.execute("sketch.class.add", &serde_json::json!({ "package": schema, "name": "Customer" })).unwrap().value);
        let column = id(s.execute("sketch.attribute.add", &serde_json::json!({ "class": entity, "name": "email" })).unwrap().value);
        s.execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
        (schema, entity, column)
    };
    h.run();
    let row = |id: &str| format!("workspace.explorer.row.{id}");
    let shows = |h: &Harness<'static, Shell>, id: &str| ids(h).iter().any(|i| *i == row(id));
    assert!(shows(&h, &schema) && !shows(&h, &entity), "only the schema shows: {:?}", ids(&h));
    let at = rect_of(&h, "workspace.explorer.fold-all").center();
    click(&mut h, at);
    h.run();
    assert!(shows(&h, &entity) && shows(&h, &column));
    click(&mut h, at);
    h.run();
    assert!(shows(&h, &schema) && !shows(&h, &entity));
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [column] })).unwrap();
    h.run();
    assert!(shows(&h, &column), "the selected column's row shows");
    h.state_mut().explorer.expanded.remove(&archforge_mof::Uuid::parse(&entity).unwrap());
    h.run();
    assert!(!shows(&h, &column), "folded again, its table stays folded");
}

#[test]
fn a_recent_project_comes_off_the_list_through_its_menu() {
    let (mut h, host) = saving_harness(None, None);
    h.state_mut().state.remember("Shop", std::path::Path::new("/tmp/Shop.archforge"), 2);
    h.state_mut().state.remember("Billing", std::path::Path::new("/tmp/Billing.archforge"), 3);
    h.run_steps(2);
    let row = rect_of(&h, "home.recent.0").center();
    h.event(egui::Event::PointerMoved(row));
    h.run_steps(2);
    let at = rect_of(&h, "home.recent.0.more").center();
    click(&mut h, at);
    h.run_steps(2);
    assert!(host.opens.lock().unwrap().is_empty(), "the menu button opens nothing");
    let at = rect_of(&h, "home.recent.0.menu.1").center();
    click(&mut h, at);
    h.run_steps(2);
    let left: Vec<String> = h.state().state.recent.iter().map(|r| r.name.clone()).collect();
    assert_eq!(left, ["Shop"], "Billing, opened last and listed first, is gone");
    assert!(host.opens.lock().unwrap().is_empty());
    h.event(egui::Event::PointerMoved(rect_of(&h, "home.recent.0").center()));
    h.run_steps(2);
    let at = rect_of(&h, "home.recent.0.more").center();
    click(&mut h, at);
    h.run_steps(2);
    let at = rect_of(&h, "home.recent.0.menu.0").center();
    click(&mut h, at);
    h.run_steps(2);
    assert_eq!(host.opens.lock().unwrap().len(), 1);
}

fn related_tables(order_at: (f64, f64)) -> (Harness<'static, Shell>, archforge_mof::Obj, archforge_mof::Obj, archforge_mof::Obj, archforge_mof::Obj) {
    let (mut h, customer, order) = two_tables_harness();
    {
        let s = h.state_mut().session.as_mut().unwrap();
        s.execute("sketch.association.add", &serde_json::json!({ "from": customer, "to": order, "name": "places" })).unwrap();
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

#[test]
fn arrange_diagram_lays_the_tables_out_along_their_line_as_one_step() {
    let (mut h, _d, _e, customer, order) = related_tables((120.0, 120.0));
    let at = rect_of(&h, "workspace.tools.arrange").center();
    click(&mut h, at);
    h.run();
    let st = h.state().session.as_ref().unwrap().doc();
    let (c, o) = (archforge_diagram::grid::bounds_of(st, customer), archforge_diagram::grid::bounds_of(st, order));
    assert!(c.y + c.height <= o.y, "Customer, where the line starts, above Order: {c:?} {o:?}");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    let st = h.state().session.as_ref().unwrap().doc();
    assert_eq!(archforge_diagram::grid::bounds_of(st, order).x, 120.0);
}

#[test]
fn a_right_angled_lines_segment_slides_and_a_double_click_routes_it_anew() {
    let (mut h, d, e, ..) = related_tables((600.0, 500.0));
    let route = |h: &Harness<'static, Shell>| archforge_diagram::Grid::build(h.state().session.as_ref().unwrap().doc(), d).line(e).unwrap().to_vec();
    let before = route(&h);
    assert!(before.len() >= 3, "{before:?}");
    let level = (before[1].1 - before[2].1).abs() < 1e-6;
    let shift = if level { egui::vec2(0.0, -40.0) } else { egui::vec2(-40.0, 0.0) };
    let view = crate::canvas::View { origin: rect_of(&h, "workspace.canvas").min, pan: h.state().canvas.pan, zoom: h.state().canvas.zoom };
    let middle = view.to_screen((before[1].0 + before[2].0) / 2.0, (before[1].1 + before[2].1) / 2.0);
    drag(&mut h, middle, middle + shift * view.zoom);
    let after = route(&h);
    let moved = if level { (after[1].1 - (before[1].1 - 40.0)).abs() < 1.0 } else { (after[1].0 - (before[1].0 - 40.0)).abs() < 1.0 };
    assert!(moved && after.windows(2).all(|w| (w[0].0 - w[1].0).abs() < 1e-6 || (w[0].1 - w[1].1).abs() < 1e-6), "{before:?} → {after:?}");
    let waypoints = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().doc().list(e, archforge_diagram::edge::WAYPOINT).unwrap().len();
    assert_eq!(waypoints(&h), before.len() - 2);
    let at = view.to_screen((after[1].0 + after[2].0) / 2.0, (after[1].1 + after[2].1) / 2.0);
    click(&mut h, at);
    click(&mut h, at);
    h.run();
    assert_eq!(waypoints(&h), 0, "the route is worked out anew");
}

#[test]
fn the_top_bars_search_finds_a_projects_tables_and_diagrams() {
    let (mut h, _d, _e, _customer, order_node) = related_tables((900.0, 700.0));
    h.state_mut().notation_uis = SKETCH_UIS;
    let results = |h: &Harness<'static, Shell>| ids(h).into_iter().filter(|i| i.starts_with("workspace.header.search.result.")).collect::<Vec<_>>();
    h.event(egui::Event::Key { key: egui::Key::K, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.run();
    assert!(h.state().home_search.open, "the search opens");
    h.event(egui::Event::Text("order".into()));
    h.run();
    assert!(!results(&h).is_empty());
    h.event(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run();
    h.run();
    assert_eq!(selected_name(&h), "Order");
    assert!(!h.state().home_search.open, "the list closes");
    let node = rect_of(&h, &format!("workspace.canvas.node.{}", h.state().session.as_ref().unwrap().doc().uuid(order_node).unwrap()));
    let canvas = rect_of(&h, "workspace.canvas");
    assert!((node.center() - canvas.center()).length() < 4.0, "brought into view: {node:?} in {canvas:?}");
    let at = rect_of(&h, "workspace.header.search").center();
    click(&mut h, at);
    h.event(egui::Event::Text("shop schema".into()));
    h.run();
    let first = rect_of(&h, "workspace.header.search.result.0").center();
    click(&mut h, first);
    h.run();
    assert_eq!(selected_name(&h), "Shop schema", "the diagram is open and selected");
    let at = rect_of(&h, "workspace.header.search").center();
    click(&mut h, at);
    h.event(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run();
    assert!(!h.state().home_search.open);
}

#[test]
fn the_avatar_shows_the_initials_of_the_name_entered_in_settings() {
    let mut h = harness(ThemeKind::Light);
    let initials = |h: &Harness<'static, Shell>| crate::settings::avatar_initials(h.state());
    assert_eq!(initials(&h), "JD", "without a name: John Doe");
    let at = rect_of(&h, "home.header.account").center();
    click(&mut h, at);
    assert!(h.state().settings.is_some());
    h.event(egui::Event::Text("Ada Lovelace".into()));
    h.run();
    assert_eq!(initials(&h), "AL");
    let at = rect_of(&h, "settings.done").center();
    click(&mut h, at);
    assert!(h.state().settings.is_none());
    assert_eq!(h.state().state.user_name, "Ada Lovelace", "kept in the preferences");
    h.event(egui::Event::Key { key: egui::Key::Comma, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.run();
    assert!(h.state().settings.is_some());
    h.state_mut().state.user_name.clear();
    h.event(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run();
    assert!(h.state().settings.is_none());
    assert_eq!(initials(&h), "JD");
    let mut state: crate::state::UiState = serde_json::from_str(r#"{"user_name":"  Grace Hopper\n"}"#).unwrap();
    state.sanitize();
    assert_eq!(state.user_name, "Grace Hopper");
}

pub(crate) const SKETCH: &str = archforge_notations::fake::KIND;

fn label_colours(h: &Harness<'static, Shell>, label: &str, within: egui::Rect) -> Vec<egui::Color32> {
    fn walk(s: &egui::Shape, label: &str, within: egui::Rect, out: &mut Vec<egui::Color32>) {
        match s {
            egui::Shape::Text(t) if t.galley.text() == label && within.contains(t.pos) => {
                out.extend(t.galley.job.sections.iter().map(|section| section.format.color));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, label, within, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, label, within, &mut out));
    out
}

fn texts_in(h: &Harness<'static, Shell>, r: egui::Rect) -> Vec<(String, usize)> {
    fn walk(s: &egui::Shape, r: egui::Rect, out: &mut Vec<(String, usize)>) {
        match s {
            egui::Shape::Text(t) if r.contains(t.pos) => {
                out.push((t.galley.text().to_string(), t.galley.rows.iter().map(|row| row.glyphs.len()).sum()))
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, r, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, r, &mut out));
    out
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

fn sketch_harness() -> (Harness<'static, Shell>, String, String, String, String) {
    OTHER_ASKED.with_borrow_mut(std::collections::BTreeSet::clear);
    WORDS_ASKED.with_borrow_mut(std::collections::BTreeSet::clear);
    let mut h = workspace_harness_checking(ThemeKind::Light, egui::vec2(1600.0, 1000.0), only_what_every_kind_and_notation_is_asked);
    h.state_mut().kinds = SKETCH_KINDS;
    h.state_mut().notation_uis = SKETCH_UIS;
    let (d, a, b, e) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let pkg = run("sketch.package.add", serde_json::json!({ "name": "sales" }));
        let party = run("sketch.class.add", serde_json::json!({ "package": pkg, "name": "Party" }));
        run("sketch.attribute.add", serde_json::json!({ "class": party, "name": "partyId" }));
        run("sketch.operation.add", serde_json::json!({ "class": party, "name": "rename" }));
        let customer = run("sketch.class.add", serde_json::json!({ "package": pkg, "name": "Customer" }));
        run("sketch.attribute.add", serde_json::json!({ "class": customer, "name": "since" }));
        let g = run("sketch.inherit.add", serde_json::json!({ "specific": customer, "general": party }));
        let d = run("diagram.add", serde_json::json!({ "kind": SKETCH, "element": pkg }));
        let a = run("diagram.place", serde_json::json!({ "diagram": d, "element": party, "x": 100, "y": 100, "width": 240, "height": 166 }));
        let b = run("diagram.place", serde_json::json!({ "diagram": d, "element": customer, "x": 600, "y": 100, "width": 240, "height": 166 }));
        let e = run("diagram.connect", serde_json::json!({ "diagram": d, "element": g, "source": b, "target": a }));
        run("view.select", serde_json::json!({ "ids": [] }));
        (d, a, b, e)
    };
    crate::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&d).unwrap());
    h.run();
    (h, d, a, b, e)
}

fn drawn_alone(
    session: &archforge_notations::Session,
    d: &str,
    kind: Option<&'static dyn crate::kinds::DiagramKind>,
    dark: bool,
    width: f32,
    overrides: &std::collections::BTreeMap<archforge_mof::Uuid, egui::Rect>,
    problems: &std::collections::BTreeMap<archforge_mof::Obj, Vec<String>>,
) -> (Vec<String>, Vec<String>, usize) {
    let (texts, recorded, badges) = drawn_alone_at(session, d, (kind, SCREENS.kinds()), dark, width, overrides, problems);
    (texts, recorded.into_iter().map(|(id, _)| id).collect(), badges)
}

fn drawn_alone_at(
    session: &archforge_notations::Session,
    d: &str,
    (kind, kinds): (Option<&'static dyn crate::kinds::DiagramKind>, &'static [&'static dyn crate::kinds::DiagramKind]),
    dark: bool,
    width: f32,
    overrides: &std::collections::BTreeMap<archforge_mof::Uuid, egui::Rect>,
    problems: &std::collections::BTreeMap<archforge_mof::Obj, Vec<String>>,
) -> (Vec<String>, Vec<(String, egui::Rect)>, usize) {
    let store = session.doc();
    let diagram = store.by_uuid(archforge_mof::Uuid::parse(d).unwrap()).unwrap();
    let grid = archforge_diagram::Grid::build(store, diagram);
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 700.0));
    let view = crate::canvas::View { origin: area.min, pan: egui::Vec2::ZERO, zoom: 1.0 };
    let badges = std::cell::Cell::new(0);
    let recorded = std::cell::RefCell::new(crate::widgets::Registry::default());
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
    let texts = painted(&h);
    drop(h);
    let at = |r: [f32; 4]| egui::Rect::from_min_max(egui::pos2(r[0], r[1]), egui::pos2(r[2], r[3]));
    let ids = recorded.borrow().entries().iter().map(|e| (e.id.clone(), at(e.rect))).collect();
    (texts, ids, badges.get())
}

#[test]
fn a_stores_diagram_draws_with_no_shell() {
    let (mut h, d, a, b, e) = sketch_harness();
    let session = h.state_mut().session.take().unwrap();
    drop(h);
    let none = std::collections::BTreeMap::new();
    let clean = std::collections::BTreeMap::new();
    let store = session.doc();
    let line = store.by_uuid(archforge_mof::Uuid::parse(&e).unwrap()).unwrap();
    let element = crate::canvas::element_of(store, line, archforge_diagram::edge::ELEMENT).unwrap();
    let flagged = [(element, vec!["A problem".to_string()])].into_iter().collect();
    for dark in [false, true] {
        let (texts, ids, badges) = drawn_alone(&session, &d, Some(&SketchKind(SKETCH)), dark, 1000.0, &none, &clean);
        assert_eq!(badges, 0);
        for t in ["CLASS", "Party", "partyId", "rename", "Customer", "since", "specific"] {
            assert!(texts.iter().any(|x| x == t), "{t} is drawn: {texts:?}");
        }
        let at = |t: &str| texts.iter().position(|x| x == t).unwrap();
        assert!(at("specific") < at("Party") && at("specific") < at("Customer"), "the line is under the cards: {texts:?}");
        for id in [format!("workspace.canvas.node.{a}"), format!("workspace.canvas.node.{b}"), format!("workspace.canvas.edge.{e}")] {
            assert!(ids.contains(&id), "{id}: {ids:?}");
        }
        let (.., badges) = drawn_alone(&session, &d, Some(&SketchKind(SKETCH)), dark, 1000.0, &none, &flagged);
        assert_eq!(badges, 1, "the line's badge");
        let (texts, ..) = drawn_alone(&session, &d, Some(&SketchKind(SKETCH)), dark, 400.0, &none, &clean);
        assert!(texts.iter().any(|x| x == "Party") && !texts.iter().any(|x| x == "Customer"), "out of view: {texts:?}");
        let dragged = [(archforge_mof::Uuid::parse(&b).unwrap(), egui::Rect::from_min_size(egui::pos2(20.0, 300.0), egui::vec2(240.0, 166.0)))];
        let (texts, ..) = drawn_alone(&session, &d, Some(&SketchKind(SKETCH)), dark, 400.0, &dragged.into_iter().collect(), &clean);
        assert!(texts.iter().any(|x| x == "Customer"), "a drag brought it into view: {texts:?}");
    }
}

#[test]
fn a_nested_card_dragged_into_view_is_drawn() {
    let (mut h, d, _, b, _) = sketch_harness();
    let note = {
        let s = h.state_mut().session.as_mut().unwrap();
        let made = s.execute("diagram.note", &serde_json::json!({ "diagram": d, "text": "Later", "parent": b, "x": 620, "y": 120 })).unwrap();
        archforge_mof::Uuid::parse(made.value["id"].as_str().unwrap()).unwrap()
    };
    let session = h.state_mut().session.take().unwrap();
    drop(h);
    let (none, clean) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
    let (texts, ..) = drawn_alone(&session, &d, Some(&SketchKind(SKETCH)), false, 400.0, &none, &clean);
    assert!(!texts.iter().any(|x| x == "Later"), "out of view: {texts:?}");
    let dragged = [(note, egui::Rect::from_min_size(egui::pos2(20.0, 300.0), egui::vec2(160.0, 80.0)))];
    let (texts, ..) = drawn_alone(&session, &d, Some(&SketchKind(SKETCH)), false, 400.0, &dragged.into_iter().collect(), &clean);
    assert!(texts.iter().any(|x| x == "Later"), "a drag brought it into view: {texts:?}");
}

fn in_both_appearances(check: impl Fn(ThemeKind)) {
    [ThemeKind::Light, ThemeKind::Dark].into_iter().for_each(check);
}

fn versions_panel(theme: ThemeKind) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>) {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    h.state_mut().state.theme = theme;
    h.state_mut().services.projects = None;
    h.state_mut().versions = Default::default();
    host.version_reads.lock().unwrap().clear();
    let at = rect_of(&h, "workspace.explorers.source-control").center();
    click(&mut h, at);
    h.state_mut().services.projects = Some(host.clone());
    h.run_steps(2);
    (h, host)
}

fn versions_answer(h: &mut Harness<'static, Shell>, host: &SavingHost, answer: Result<crate::VersionsPage, String>) {
    h.run_steps(2);
    let reply = host.version_reads.lock().unwrap().pop().expect("a read was asked for");
    reply.send(answer).unwrap();
    h.run_steps(2);
}

fn two_versions() -> crate::VersionsPage {
    let date = "2026-11-08T15:30:00Z".to_string();
    let aa = crate::VersionEntry {
        hash: "aa".into(),
        description: Some("Add order status".into()),
        author: None,
        by_agent: false,
        date,
        previous: None,
        shared: false,
    };
    let bb = crate::VersionEntry { hash: "bb".into(), description: None, ..aa.clone() };
    crate::VersionsPage { versions: vec![aa, bb], more: false }
}

fn has_id(h: &Harness<'static, Shell>, id: &str) -> bool {
    ids(h).iter().any(|i| i == id)
}

#[test]
fn the_versions_panel_says_it_is_loading_failed_or_empty() {
    in_both_appearances(|theme| {
        let (mut h, host) = versions_panel(theme);
        let texts = painted(&h);
        assert!(["VERSIONS", "Branches", "Working changes", "History"].iter().all(|t| texts.iter().any(|x| x == t)), "{theme:?}: {texts:?}");
        assert!(has_id(&h, "workspace.versions.loading") && !has_id(&h, "workspace.versions.retry"), "{theme:?}");
        assert!(!painted(&h).iter().any(|t| t == "No versions yet."), "not said before it is known");
        drop(host.version_reads.lock().unwrap().pop());
        h.run_steps(2);
        assert!(painted(&h).iter().any(|t| t == "The versions couldn't be read.") && !has_id(&h, "workspace.versions.loading"), "{theme:?}");
        let at = rect_of(&h, "workspace.versions.retry").center();
        click(&mut h, at);
        assert!(has_id(&h, "workspace.versions.loading") && !has_id(&h, "workspace.versions.failed"), "{theme:?}: Retry reads again");
        versions_answer(&mut h, &host, Ok(crate::VersionsPage::default()));
        let texts = painted(&h);
        assert!(texts.iter().any(|t| t == "No versions yet."), "{texts:?}");
        assert!(texts.iter().any(|t| t == "No versions yet. Save version records your first one."), "{texts:?}");
        assert!(!has_id(&h, "workspace.versions.failed"), "{theme:?}");
    });
}

#[test]
fn saving_an_untouched_new_project_makes_no_version() {
    in_both_appearances(|theme| {
        let (mut h, host) = versions_panel(theme);
        versions_answer(&mut h, &host, Ok(crate::VersionsPage::default()));
        assert!(!dirty(&h) && !h.state().shown_unsaved(), "{theme:?}: the status bar says Saved");
        h.event(egui::Event::Key { key: egui::Key::S, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
        h.run_steps(2);
        h.state_mut().save();
        h.run_steps(2);
        assert!(host.saves.lock().unwrap().is_empty() && !h.state().is_saving(), "{theme:?}: no version was asked for");
        assert!(host.version_reads.lock().unwrap().is_empty(), "{theme:?}: History has nothing new to read");
        assert!(painted(&h).iter().any(|t| t == "No versions yet. Save version records your first one."), "{theme:?}: {:?}", painted(&h));
        h.state_mut().save_as(crate::SavedBy::Agent(None), Some("Start".into()));
        assert_eq!(host.saves.lock().unwrap().len(), 1, "{theme:?}: a described save goes to the host");
        host.saves.lock().unwrap().pop().unwrap().send(Ok(false)).unwrap();
        h.run_steps(2);
        h.state_mut().save_error = Some("the disk is full".into());
        h.state_mut().save();
        assert_eq!(host.saves.lock().unwrap().len(), 1, "{theme:?}: after a failed save");
        host.saves.lock().unwrap().pop().unwrap().send(Ok(false)).unwrap();
        h.run_steps(2);
        *host.write_error.lock().unwrap() = Some("the disk is full".into());
        h.state_mut().save();
        assert_eq!(host.saves.lock().unwrap().len(), 1, "{theme:?}: after a failed write");
    });
}

#[test]
fn the_versions_panel_lists_keeps_and_reads_again() {
    in_both_appearances(|theme| {
        let (mut h, host) = versions_panel(theme);
        let (first, second) = ("workspace.versions.row.aa", "workspace.versions.row.bb");
        versions_answer(&mut h, &host, Ok(two_versions()));
        assert!(has_id(&h, first) && has_id(&h, second), "{theme:?}");
        assert!(painted(&h).iter().any(|t| t == "Add order status") && painted(&h).iter().any(|t| t == "2"), "{:?}", painted(&h));
        add_schema(&mut h, "crm");
        h.state_mut().save();
        host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
        versions_answer(&mut h, &host, Err("the server stopped".into()));
        assert!(has_id(&h, first) && has_id(&h, "workspace.versions.failed"), "{theme:?}: what was shown stays");
    });
}

#[test]
fn the_versions_panel_reads_only_for_what_it_is_about() {
    type Step = fn(&mut Shell);
    let no_host: Step = |s| s.services.projects = None;
    let first_draw: Step = |s| s.versions = Default::default();
    let project: Step = |s| s.project.as_mut().unwrap().path = "/tmp/Other.archforge".into();
    let session: Step = |s| s.session_replaced();
    let failed: Step = |s| s.finished_save(0, crate::SaveState::Failed("no".into()));
    let unknown: Step = |s| s.finished_save(0, crate::SaveState::Unknown);
    let cases: [(&str, &[Step], usize, bool); 9] = [
        ("nothing", &[], 0, true),
        ("first draw, host", &[first_draw], 1, false),
        ("first draw, no host", &[no_host, first_draw], 0, false),
        ("project, host", &[project], 1, false),
        ("project, no host", &[no_host, project], 0, false),
        ("session, host", &[session], 1, false),
        ("session, no host", &[no_host, session], 0, false),
        ("save failed, host", &[failed], 1, true),
        ("save unknown, no host", &[no_host, unknown], 0, true),
    ];
    let (first, list) = ("workspace.versions.row.aa", || Ok(two_versions()));
    let waiting = |host: &SavingHost| host.version_reads.lock().unwrap().len();
    in_both_appearances(|theme| {
        for (what, steps, reads, stays) in cases {
            let (mut h, host) = versions_panel(theme);
            versions_answer(&mut h, &host, list());
            steps.iter().for_each(|step| step(h.state_mut()));
            h.run_steps(2);
            assert_eq!((waiting(&host), has_id(&h, first)), (reads, stays), "{theme:?}: {what}");
        }
        let (mut h, host) = versions_panel(theme);
        unknown(h.state_mut());
        h.run_steps(2);
        assert_eq!(waiting(&host), 1, "{theme:?}: a save waits for the read on its way");
        versions_answer(&mut h, &host, list());
        assert_eq!(waiting(&host), 1, "{theme:?}: then reads");
        let left = host.version_reads.lock().unwrap().pop().unwrap();
        project(h.state_mut());
        h.run_steps(2);
        assert!(left.send(list()).is_err() && !has_id(&h, first), "{theme:?}: the old answer is dropped");
        versions_answer(&mut h, &host, Err("no".into()));
        no_host(h.state_mut());
        session(h.state_mut());
        h.run_steps(2);
        assert!(!has_id(&h, "workspace.versions.failed"), "{theme:?}: nor is its error kept");
    });
}

fn versions_listed(theme: ThemeKind, versions: Vec<crate::VersionEntry>) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>) {
    let (mut h, host) = versions_panel(theme);
    let now = crate::chat_words::seconds_of("2026-11-09T12:00:00Z").unwrap();
    h.state_mut().services.clock = Some(std::sync::Arc::new(move || crate::chat_words::Clock { now, offset: Some(3600) }));
    versions_answer(&mut h, &host, Ok(crate::VersionsPage { versions, more: false }));
    h.run_steps(2);
    assert!(h.ctx.has_requested_repaint(), "{theme:?}: the window looks again for the last version's rows");
    let rows = rows_now(&h);
    answer_read(&mut h, &host, Ok(rows));
    compared(&mut h);
    (h, host)
}

fn version_row(hash: &str, description: Option<&str>, by: (Option<&str>, bool), date: &str) -> crate::VersionEntry {
    let (description, author) = (description.map(str::to_string), by.0.map(str::to_string));
    crate::VersionEntry { hash: hash.into(), description, author, by_agent: by.1, date: date.into(), previous: None, shared: false }
}

#[test]
fn a_versions_row_says_what_it_holds_and_when() {
    let shown = |theme| {
        let dejan = (Some("Dejan"), false);
        let agent = (Some("Chat 3"), true);
        let (h, host) = versions_listed(
            theme,
            vec![
                version_row("a", Some("Add order status"), dejan, "2026-11-08T15:30:00Z"),
                version_row("b", None, dejan, "2026-11-06T16:05:00Z"),
                version_row("c", None, agent, "2026-11-08T11:40:00Z"),
                version_row("d", Some("By hand"), agent, "2026-11-07T10:00:00Z"),
                version_row("e", Some("Last year"), (None, false), "2025-03-02T08:00:00Z"),
                version_row("f", Some("Odd"), dejan, "yesterday"),
                version_row("g", Some("   "), dejan, "2026-11-05T09:00:00Z"),
            ],
        );
        (h, host)
    };
    in_both_appearances(|theme| {
        let (mut h, _host) = shown(theme);
        let texts = painted(&h);
        for t in [
            "Add order status",
            "8 Nov 16:30 · Dejan",
            "6 Nov 17:05",
            "No description",
            "8 Nov 12:40",
            "Saved by an agent",
            "By hand",
            "7 Nov 11:00 · Saved by an agent",
            "2 Mar 2025 09:00",
            "Date not known · Dejan",
            "5 Nov 10:00",
        ] {
            assert!(texts.iter().any(|x| x == t), "{theme:?}: {t}: {texts:?}");
        }
        assert!(!texts.iter().any(|t| t.contains("T15:30") || t == "yesterday"), "{theme:?}: {texts:?}");
        h.state_mut().state.language = "de".to_string();
        h.run_steps(2);
        let german =
            crate::chat_words::date_and_time(crate::chat_words::seconds_of("2026-11-06T16:05:00Z").unwrap(), crate::chat_panel::clock(h.state()));
        assert!(german.starts_with("6.") && painted(&h).contains(&german), "{german}: {:?}", painted(&h));
        h.state_mut().state.language = "en".to_string();
        h.run_steps(2);
    });
}

#[test]
fn an_earlier_restores_kept_work_shows_its_time_as_the_list_says_it() {
    let earlier = "Before restoring 2026-11-07T16:15:00Z";
    let named = |hash, d| version_row(hash, Some(d), (None, false), "2026-11-07T16:15:00Z");
    in_both_appearances(|theme| {
        let kept = [
            "Before restoring 9 Nov 12:59",
            "Before restoring 2026-11-07",
            "Before restoring 2026/11/07 16:15:00X",
            "Before restoring 2026-02-31T10:00:00Z",
        ];
        let listed = [named("a", earlier)].into_iter().chain(kept.iter().zip(["b", "c", "d", "e"]).map(|(d, hash)| named(hash, d))).collect();
        let (h, _host) = versions_listed(theme, listed);
        let texts = painted(&h);
        for t in ["Before restoring 7 Nov 17:15"].iter().chain(&kept) {
            assert!(texts.iter().any(|x| x == t), "{theme:?}: {t}: {texts:?}");
        }
        assert!(!texts.iter().any(|t| t == earlier), "{theme:?}: {texts:?}");
        assert_eq!(h.state().versions.page.as_ref().unwrap().versions[0].description.as_deref(), Some(earlier), "{theme:?}: as stored");
    });
}

#[test]
fn history_marks_where_a_branch_shares_its_versions_with_main() {
    use egui_kittest::kittest::Queryable;
    let words = "Shared with main up to here";
    let row = |hash: &str, shared| crate::VersionEntry { shared, ..version_row(hash, Some(hash), (None, false), "2026-11-08T15:30:00Z") };
    in_both_appearances(|theme| {
        let (mut h, host) = versions_listed(theme, vec![row("a", false), row("b", false)]);
        assert!(!has_id(&h, "workspace.versions.shared") && !painted(&h).iter().any(|t| t == words), "{theme:?}: not on this page");
        h.state_mut().versions.page.as_mut().unwrap().more = true;
        h.run_steps(2);
        let at = rect_of(&h, "workspace.versions.more").center();
        click(&mut h, at);
        versions_answer(&mut h, &host, Ok(crate::VersionsPage { versions: vec![row("c", true), row("d", true)], more: false }));
        let [b, c, d, divider] = ["row.b", "row.c", "row.d", "shared"].map(|id| rect_of(&h, &format!("workspace.versions.{id}")));
        assert!(b.bottom() < divider.top() && divider.bottom() < c.top(), "{theme:?}: {b:?} {divider:?} {c:?}");
        assert_eq!((c.top() - b.top(), d.top() - c.top()), (68.0, 50.0), "{theme:?}: only the rows under it move");
        assert_eq!(painted(&h).iter().filter(|t| *t == words).count(), 1, "{theme:?}");
        assert_eq!(h.query_all_by_label(words).count(), 1, "{theme:?}: read out whole");

        let (h, _host) = versions_listed(theme, vec![row("e", true)]);
        let (divider, e) = (rect_of(&h, "workspace.versions.shared"), rect_of(&h, "workspace.versions.row.e"));
        assert!(divider.bottom() < e.top(), "{theme:?}: over the newest");
    });
}

#[test]
fn an_unavailable_version_says_so_and_why() {
    use egui_kittest::kittest::Queryable;
    in_both_appearances(|theme| {
        let (mut h, _host) = versions_listed(theme, vec![version_row("a", Some("Add order status"), (None, false), "2026-11-08T15:30:00Z")]);
        let why = "its tables are damaged";
        h.state_mut().versions.unavailable.insert("a".to_string(), Some(why.to_string()));
        h.run_steps(2);
        let texts = painted(&h);
        assert!(texts.iter().any(|t| t == "This version can't be shown") && !texts.iter().any(|t| t == "Add order status"), "{texts:?}");
        assert_eq!(h.query_all_by_label_contains(why).count(), 2, "{theme:?}: the row and its Why?");
        let at = rect_of(&h, "workspace.versions.row.a.why").center();
        h.event(egui::Event::PointerMoved(at));
        h.run_steps(4);
        assert!(painted(&h).iter().any(|t| t == why), "{theme:?}: on hover");
        h.state_mut().versions.unavailable.insert("a".to_string(), None);
        h.run_steps(2);
        let texts = painted(&h);
        assert!(texts.iter().any(|t| t == "Made with a newer Archforge.") && !has_id(&h, "workspace.versions.row.a.why"), "{theme:?}: {texts:?}");
        assert!(texts.iter().any(|t| t == "8 Nov 16:30") && !texts.iter().any(|t| t.ends_with('·')), "{theme:?}: its date alone: {texts:?}");
        h.state_mut().session_replaced();
        h.run_steps(2);
        assert_eq!(h.state().versions.unavailable.len(), 1, "{theme:?}: showing a version moves the session, not the reason");
        h.state_mut().project.as_mut().unwrap().path = "/elsewhere".into();
        h.run_steps(2);
        assert!(h.state().versions.unavailable.is_empty(), "{theme:?}: it was about the project left");
    });
}

#[test]
fn the_rail_counts_changes_sections_fold_and_rows_fit() {
    use egui_kittest::kittest::Queryable;
    in_both_appearances(|theme| {
        let many = (0..30).map(|i| version_row(&format!("v{i}"), Some("A version"), (None, false), "2026-11-08T15:30:00Z")).collect();
        let (mut h, _host) = versions_listed(theme, many);
        let badge = "workspace.explorers.source-control.badge";
        assert!(!has_id(&h, badge) && h.query_by_label("Versions").is_some(), "{theme:?}");
        for (working, shows, says) in [(5, "5", "Versions · 5 changes"), (1, "1", "Versions · 1 change"), (150, "99+", "Versions · 150 changes")] {
            h.state_mut().versions.working = working;
            h.run_steps(2);
            assert!(has_id(&h, badge) && painted(&h).iter().any(|t| t == shows) && h.query_by_label(says).is_some(), "{theme:?}: {says}");
        }
        assert!(!painted(&h).iter().any(|t| t == "No changes since the last version."), "{theme:?}: never beside a count");
        h.state_mut().versions.working = 0;
        h.run_steps(2);
        assert!(!has_id(&h, badge), "{theme:?}: none at zero");
        assert!(!has_id(&h, "workspace.versions.row.v29"), "{theme:?}: below the column");
        h.event(egui::Event::PointerMoved(rect_of(&h, "workspace.versions.row.v0").center()));
        for _ in 0..8 {
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -1200.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            });
            h.run_steps(2);
        }
        assert!(has_id(&h, "workspace.versions.row.v29"), "{theme:?}: scrolled to");
        assert!(!has_id(&h, "workspace.versions.row.v0"), "{theme:?}: scrolled past");
        let folds = |h: &mut Harness<'static, Shell>, id: &str| {
            let at = rect_of(h, id).center();
            click(h, at);
        };
        folds(&mut h, "workspace.versions.history");
        assert!(!has_id(&h, "workspace.versions.row.v29"), "{theme:?}: History folds");
        folds(&mut h, "workspace.versions.history");
        assert!(has_id(&h, "workspace.versions.row.v29"), "{theme:?}: and opens");
        let no_changes = |h: &Harness<'static, Shell>| painted(h).iter().any(|t| t == "No changes since the last version.");
        assert!(no_changes(&h), "{theme:?}");
        folds(&mut h, "workspace.versions.working");
        assert!(!no_changes(&h), "{theme:?}: Working changes folds");
        h.state_mut().state.explorer_width = 240.0;
        h.set_size(egui::vec2(760.0, 860.0));
        h.run_steps(3);
        let shown = ids(&h).into_iter().find(|i| i.starts_with("workspace.versions.row.")).expect("rows in the narrowest column");
        assert!(rect_of(&h, &shown).right() <= 52.0 + 240.0 + 8.0, "{theme:?}: the narrowest column");
        h.state_mut().versions.working = 5;
        h.state_mut().session_replaced();
        h.run_steps(2);
        assert!(!has_id(&h, badge), "{theme:?}: the count ended with the session");
    });
}

fn compared(h: &mut Harness<'static, Shell>) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    h.run_steps(2);
    while h.state().versions.comparing.is_some() {
        assert!(std::time::Instant::now() < until, "the comparison answered");
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.run_steps(1);
    }
    h.run_steps(2);
}

fn changes_panel(theme: ThemeKind) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>) {
    versions_listed(theme, vec![version_row("c1", Some("First"), (None, false), "2026-11-08T15:30:00Z")])
}

fn no_changes_said(h: &Harness<'static, Shell>) -> bool {
    painted(h).iter().any(|t| t == "No changes since the last version.")
}

#[test]
fn two_rows_of_one_element_have_ids_of_their_own() {
    in_both_appearances(|theme| {
        let (mut h, _host) = changes_panel(theme);
        add_schema(&mut h, "crm");
        compared(&mut h);
        let (row, key) = (h.state().versions.changes[0].clone(), h.state().versions.compared.clone().unwrap());
        let moved = archforge_notations::differences::Difference { class: archforge_mof::toy::CLASS, ..row.clone() };
        let id = |d: &archforge_notations::differences::Difference| format!("workspace.versions.change.{}.{}", d.id, d.class.0);
        let wanted = [id(&row), id(&moved)];
        crate::versions::settle_changes(h.state_mut(), key, Ok(vec![row, moved]));
        h.run_steps(2);
        assert!(wanted.iter().all(|i| has_id(&h, i)), "{theme:?}: {:?}", ids(&h));
        assert_ne!(wanted[0], wanted[1], "{theme:?}");
    });
}

#[test]
fn working_changes_list_what_a_save_would_write() {
    let row_count = |h: &Harness<'static, Shell>| ids(h).iter().filter(|i| i.starts_with("workspace.versions.change.")).count();
    in_both_appearances(|theme| {
        let (mut h, _host) = changes_panel(theme);
        assert!(no_changes_said(&h) && h.state().versions.working == 0, "{theme:?}: {:?}", painted(&h));
        let (_tx, rx) = std::sync::mpsc::channel();
        let key = h.state().versions.compared.clone().unwrap();
        h.state_mut().versions.comparing = Some((key, rx));
        h.run_steps(2);
        assert!(!crate::versions::settled(h.state()) && !no_changes_said(&h), "{theme:?}: not before it has said");
        h.state_mut().versions.comparing = None;
        add_schema(&mut h, "crm");
        compared(&mut h);
        assert_eq!((row_count(&h), h.state().versions.working), (1, 1), "{theme:?}");
        let texts = painted(&h);
        assert!(!no_changes_said(&h) && ["MODEL ELEMENTS", "crm", "A", "1"].iter().all(|t| texts.iter().any(|x| x == t)), "{theme:?}: {texts:?}");
        assert!(h.state_mut().session.as_mut().unwrap().execute("edit.undo", &serde_json::Value::Null).is_ok());
        compared(&mut h);
        assert_eq!(row_count(&h), 0, "{theme:?}: undone");
        h.state_mut().session.as_mut().unwrap().mark_unsaved();
        h.run_steps(2);
        assert!(!no_changes_said(&h) && row_count(&h) == 0, "{theme:?}: only a save's own tables differ");
    });
}

#[test]
fn skill_text_waiting_to_be_kept_is_no_no_changes() {
    in_both_appearances(|theme| {
        let (mut h, host) = versions_panel(theme);
        let made = crate::panels::run(h.state_mut(), "skill.add", serde_json::json!({ "name": "DDL", "body": "Old." })).unwrap();
        let skill = made["id"].as_str().and_then(archforge_mof::Uuid::parse).unwrap();
        h.state_mut().session.as_mut().unwrap().mark_saved().unwrap();
        versions_answer(
            &mut h,
            &host,
            Ok(crate::VersionsPage { versions: vec![version_row("c1", None, (None, false), "2026-11-08T15:30:00Z")], more: false }),
        );
        h.run_steps(2);
        let rows = rows_now(&h);
        answer_read(&mut h, &host, Ok(rows));
        crate::skill_tab::open(h.state_mut(), skill);
        compared(&mut h);
        let unsaved = |h: &Harness<'static, Shell>| painted(h).iter().any(|t| t.starts_with("Unsaved changes"));
        let off = |h: &Harness<'static, Shell>| crate::save_version::off_because(h.state());
        let none = Some("No changes since the last version.".to_string());
        assert!(no_changes_said(&h) && off(&h) == none && !unsaved(&h) && !h.state().shown_unsaved(), "{theme:?}: {:?}", painted(&h));
        let doc = h.state_mut().canvas.skills.iter_mut().find(|d| d.skill == skill).unwrap();
        (doc.text, doc.changed_at) = ("New.".to_string(), f64::MAX);
        h.run_steps(2);
        assert!(crate::skill_tab::waiting(h.state()) && h.state().versions.working == 0, "{theme:?}: still waiting");
        assert!(!no_changes_said(&h), "{theme:?}: {:?}", painted(&h));
        assert!(off(&h).is_some() && off(&h) != none && off(&h).as_deref() != Some("Loading"), "{theme:?}: {:?}", off(&h));
        assert!(unsaved(&h), "{theme:?}: the status bar: {:?}", painted(&h));
        assert!(h.state().shown_unsaved(), "{theme:?}: the chip and the close question");
        h.state_mut().canvas.skills.iter_mut().find(|d| d.skill == skill).unwrap().changed_at = 0.0;
        compared(&mut h);
        assert!(!crate::skill_tab::waiting(h.state()) && h.state().versions.working == 1 && off(&h).is_none(), "{theme:?}: kept and listed");
    });
}

#[test]
fn a_refused_skill_text_is_unsaved_shown_or_parked() {
    for parked in [false, true] {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        let made = crate::panels::run(h.state_mut(), "skill.add", serde_json::json!({ "name": "DDL", "body": "Old." })).unwrap();
        let skill = made["id"].as_str().and_then(archforge_mof::Uuid::parse).unwrap();
        crate::skill_tab::open(h.state_mut(), skill);
        h.state_mut().session.as_mut().unwrap().mark_saved().unwrap();
        h.run_steps(2);
        let first = h.state().active.unwrap();
        assert!(!h.state().tab_unsaved(first), "{parked}: nothing unsaved yet");
        let doc = h.state_mut().canvas.skills.iter_mut().find(|d| d.skill == skill).unwrap();
        (doc.text, doc.changed_at) = ("x".repeat(16_001), f64::MIN);
        h.run_steps(2);
        let doc = h.state().canvas.skills.iter().find(|d| d.skill == skill).unwrap();
        assert!(doc.refused.is_some() && !h.state().session.as_ref().unwrap().is_dirty(), "{parked}: refused, the model untouched");
        if parked {
            h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
            h.run_steps(3);
            assert!(h.state().active != Some(first) && h.state().tabs[first].parked.is_some(), "parked");
        }
        assert!(h.state().tab_unsaved(first), "{parked}: the refused text is unsaved");
        if !parked {
            h.state_mut().save();
            assert_eq!(host.saves.lock().unwrap().len(), 1, "Save asks the host");
            host.saves.lock().unwrap().pop().unwrap().send(Ok(false)).unwrap();
            h.run_steps(2);
        }
        h.state_mut().request_quit();
        h.run_steps(3);
        assert!(!h.state().quit_confirmed(), "{parked}: the window stays");
        assert_eq!(h.state().ask, asked_unsaved(COMMERCE), "{parked}: quitting asks about it");
    }
}

#[test]
fn the_title_marks_text_typed_and_not_yet_kept() {
    in_both_appearances(|theme| {
        let (mut h, _host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        let made = crate::panels::run(h.state_mut(), "skill.add", serde_json::json!({ "name": "DDL", "body": "Old." })).unwrap();
        let skill = made["id"].as_str().and_then(archforge_mof::Uuid::parse).unwrap();
        crate::skill_tab::open(h.state_mut(), skill);
        h.state_mut().session.as_mut().unwrap().mark_saved().unwrap();
        h.run_steps(2);
        let (clean, marked) = ("Commerce platform — Archforge", "• Commerce platform — Archforge");
        assert_eq!(h.state().title(), clean, "{theme:?}: nothing unsaved");
        h.state_mut().panels.description = Some(crate::panels::DescriptionDraft { target: skill, text: "Typing".into(), refused: false });
        assert_eq!(h.state().title(), marked, "{theme:?}: a description being typed");
        h.state_mut().panels.description = None;
        let doc = h.state_mut().canvas.skills.iter_mut().find(|d| d.skill == skill).unwrap();
        (doc.text, doc.changed_at) = ("New.".to_string(), f64::MAX);
        h.run_steps(2);
        assert_eq!(h.state().title(), marked, "{theme:?}: a skill's text before the pause");
        let doc = h.state_mut().canvas.skills.iter_mut().find(|d| d.skill == skill).unwrap();
        (doc.text, doc.changed_at) = ("x".repeat(16_001), f64::MIN);
        h.run_steps(2);
        let refused = h.state().canvas.skills.iter().any(|d| d.skill == skill && d.refused.is_some());
        assert!(refused && !h.state().session.as_ref().unwrap().is_dirty(), "{theme:?}: refused, the model untouched");
        assert_eq!(h.state().title(), marked, "{theme:?}: a refused skill text");
    });
}

#[test]
fn working_changes_filter_a_long_list() {
    use egui_kittest::kittest::Queryable;
    in_both_appearances(|theme| {
        let (mut h, _host) = changes_panel(theme);
        (0..13).for_each(|i| add_schema(&mut h, &format!("Schéma{i}")));
        compared(&mut h);
        assert!(has_id(&h, "workspace.versions.filter") && h.state().versions.working == 13, "{theme:?}");
        h.state_mut().versions.filter = "schema7".to_string();
        h.run_steps(2);
        let shown = |h: &Harness<'static, Shell>| ids(h).iter().filter(|i| i.starts_with("workspace.versions.change.")).count();
        assert_eq!((shown(&h), h.state().versions.working), (1, 13), "{theme:?}");
        h.state_mut().versions.filter = "SCHEMA７".to_string();
        h.run_steps(2);
        assert_eq!(shown(&h), 1, "{theme:?}");
        use archforge_notations::differences::{Area, ChangeKind, Difference};
        let item = |n: u8, area, kind| Difference {
            id: archforge_mof::Uuid([n; 16]),
            class: archforge_core::SKILL,
            area,
            kind,
            name: Some(format!("item{n}")),
            path: vec![],
            converted: None,
            retyped: None,
            value_types: None,
        };
        let found = vec![item(1, Area::Model, ChangeKind::Changed), item(2, Area::Diagram, ChangeKind::Removed)];
        let (current, (tx, rx)) = (h.state().versions.compared.clone().expect("compared"), std::sync::mpsc::channel());
        h.state_mut().versions.comparing = Some((current, rx));
        tx.send(Ok(found)).unwrap();
        h.run_steps(1);
        assert!(h.query_by_label("Versions · 2 changes").is_some() && painted(&h).iter().any(|t| t == "2"), "{theme:?}");
        h.run_steps(1);
        let texts = painted(&h);
        assert!(["MODEL ELEMENTS", "DIAGRAMS", "item1", "item2", "C", "R"].iter().all(|t| texts.iter().any(|x| x == t)), "{theme:?}: {texts:?}");
        h.state_mut().versions.filter = "nothing has this".to_string();
        h.run_steps(2);
        let rows = ids(&h).iter().filter(|i| i.starts_with("workspace.versions.change.")).count();
        assert_eq!(rows, 2, "{theme:?}: a filter left from a longer list hides nothing, as nothing could clear it");
        h.state_mut().versions.filter = "gone with the session".to_string();
        h.state_mut().session_replaced();
        h.run_steps(2);
        assert!(h.state().versions.filter.is_empty(), "{theme:?}");
    });
}

#[test]
fn a_skill_is_listed_and_counted_on_its_own() {
    use archforge_notations::differences::{Area, ChangeKind, Difference};
    use egui_kittest::kittest::Queryable;
    let summary = |h: &Harness<'static, Shell>| painted(h).into_iter().find(|t| t.contains("changed since")).unwrap_or_default();
    in_both_appearances(|theme| {
        let (mut h, _host) = changes_panel(theme);
        h.state_mut().session.as_mut().unwrap().execute("skill.add", &serde_json::json!({ "name": "Naming", "body": "Singular." })).unwrap();
        compared(&mut h);
        let areas: Vec<_> = h.state().versions.changes.iter().map(|d| (d.class, d.area)).collect();
        assert_eq!(areas, [(archforge_core::SKILL, Area::Skill)], "{theme:?}");
        let texts = painted(&h);
        assert!(texts.iter().any(|t| t == "SKILLS") && !texts.iter().any(|t| t == "MODEL ELEMENTS"), "{theme:?}: {texts:?}");
        assert!(h.query_by_label("Naming, Skills, Added").is_some(), "{theme:?}: the row's path is Skills");
        let row = h.state().versions.changes[0].clone();
        click_id(&mut h, &format!("workspace.versions.change.{}.{}", row.id, row.class.0));
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while !painted(&h).iter().any(|t| t == "Singular.") {
            assert!(h.state().versions.element.is_some() && std::time::Instant::now() < until, "{theme:?}: the card: {:?}", painted(&h));
            std::thread::sleep(std::time::Duration::from_millis(5));
            h.run_steps(1);
        }
        let said = ["Naming, Skills, Added, selected", "Naming, Skills, Added"].map(|l| h.query_all_by_label(l).count());
        assert_eq!(said, [1, 1], "{theme:?}: the row, selected, and the centre's title");
        click_id(&mut h, "workspace.versions.save");
        assert!(summary(&h).starts_with("1 skill changed since"), "{theme:?}: {}", summary(&h));
        click_id(&mut h, "workspace.versions.dialog.cancel");
        add_schema(&mut h, "crm");
        compared(&mut h);
        click_id(&mut h, "workspace.versions.save");
        assert!(summary(&h).starts_with("1 model element and 1 skill changed since"), "{theme:?}: {}", summary(&h));
        click_id(&mut h, "workspace.versions.dialog.cancel");
        let item = |n: u8, area| Difference {
            id: archforge_mof::Uuid([n; 16]),
            class: archforge_core::SKILL,
            area,
            kind: ChangeKind::Changed,
            name: Some(format!("item{n}")),
            path: vec![],
            converted: None,
            retyped: None,
            value_types: None,
        };
        let found = [Area::Skill, Area::Model, Area::Diagram, Area::Model, Area::Model].into_iter().zip(1..).map(|(a, n)| item(n, a)).collect();
        let key_now = h.state().versions.compared.clone().expect("compared");
        crate::versions::settle_changes(h.state_mut(), key_now, Ok(found));
        h.run_steps(2);
        click_id(&mut h, "workspace.versions.save");
        assert!(summary(&h).starts_with("3 model elements, 1 diagram and 1 skill changed since"), "{theme:?}: {}", summary(&h));
    });
}

fn pressed_until(h: &mut Harness<'static, Shell>, key: egui::Key, done: impl Fn(&Harness<'static, Shell>) -> bool, what: &str) {
    h.key_down(key);
    h.step();
    let pressed = done(h);
    h.key_up(key);
    for _ in 0..200 {
        h.run_steps(1);
        if pressed || done(h) {
            return;
        }
    }
    panic!("{what}: not within 200 frames");
}

#[test]
fn the_keys_reach_every_working_change() {
    use archforge_notations::differences::{Area, ChangeKind, Difference};
    let item = |n: u8| Difference {
        id: archforge_mof::Uuid([n; 16]),
        class: archforge_core::SKILL,
        area: [Area::Model, Area::Diagram, Area::Skill][usize::from(n / 7)],
        kind: ChangeKind::Changed,
        name: Some(format!("item{n}")),
        path: vec![],
        converted: None,
        retyped: None,
        value_types: None,
    };
    let id = |n: u8| format!("workspace.versions.change.{}.{}", item(n).id, item(n).class.0);
    in_both_appearances(|theme| {
        let (mut h, _host) = changes_panel(theme);
        let key_now = h.state().versions.compared.clone().expect("compared");
        crate::versions::settle_changes(h.state_mut(), key_now, Ok((0..20).map(item).collect()));
        h.run_steps(2);
        assert!(!has_id(&h, &id(19)), "{theme:?}: the last change starts out of view");
        let (field, history) = (rect_of(&h, "workspace.versions.filter").bottom(), rect_of(&h, "workspace.versions.history").top());
        let whole = |h: &Harness<'static, Shell>, n: u8| {
            let row = rect_of(h, &id(n));
            h.ctx.memory(|m| m.has_focus(crate::widgets::egui_id(&id(n)))) && row.top() >= field && row.bottom() <= history - 8.0
        };
        h.ctx.memory_mut(|m| m.request_focus(crate::widgets::egui_id(&id(0))));
        h.run_steps(1);
        for n in 1..20 {
            key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
            assert!(whole(&h, n), "{theme:?}: ↓ reached change {n}");
        }
        for n in (0..19).rev() {
            key(&mut h, egui::Key::ArrowUp, egui::Modifiers::NONE);
            assert!(whole(&h, n), "{theme:?}: ↑ reached change {n}");
        }
        let heading = text_boxes(&h).into_iter().find(|(t, _)| t == "MODEL ELEMENTS").map(|(_, b)| b.top());
        assert!(heading.is_some_and(|top| top >= field), "{theme:?}: the heading came back with the first row: {heading:?}");
        (0..16).for_each(|_| key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE));
        let opened = |h: &Harness<'static, Shell>| h.state().versions.element.as_ref().map(|o| o.row.id) == Some(item(16).id);
        pressed_until(&mut h, egui::Key::Enter, opened, &format!("{theme:?}: Enter opened the skill reached"));
    });
}

#[test]
fn working_changes_belong_to_the_rows_compared() {
    in_both_appearances(|theme| {
        let (mut h, host) = changes_panel(theme);
        let revision = h.state().session.as_ref().unwrap().revision();
        add_schema(&mut h, "crm");
        compared(&mut h);
        let (tx, rx) = std::sync::mpsc::channel();
        h.state_mut().versions.comparing = Some(((Some("c1".to_string()), revision), rx));
        h.state_mut().session.as_mut().unwrap().execute("sketch.package.add", &serde_json::json!({ "name": "more" })).unwrap();
        h.run_steps(2);
        assert_eq!(h.state().versions.comparing.as_ref().map(|(key, _)| key.1), Some(revision), "{theme:?}: one at a time");
        tx.send(Ok(Vec::new())).unwrap();
        h.run_steps(1);
        assert_eq!(h.state().versions.working, 0, "{theme:?}: what that answer read, shown until the newest rows are compared");
        compared(&mut h);
        assert_eq!(h.state().versions.working, 2, "{theme:?}: the newest rows compared");
        h.state_mut().session.as_mut().unwrap().begin_interaction("sketch.package.add").unwrap();
        h.state_mut().versions.compared = Some((Some("older".to_string()), 0));
        h.run_steps(2);
        assert!(h.state().versions.comparing.is_none() && !crate::versions::settled(h.state()), "{theme:?}: not during a gesture");
        h.state_mut().session.as_mut().unwrap().cancel().unwrap();
        start_viewing(&mut h, "c1");
        let earlier = rows_now(&h);
        answer_read(&mut h, &host, Ok(earlier));
        versions_answer(&mut h, &host, Ok(two_versions()));
        let v = &h.state().versions;
        assert!(v.comparing.is_none() && v.working == 0 && host.reads.lock().unwrap().is_empty(), "{theme:?}: a version in view is not current work");
        assert!(!painted(&h).iter().any(|t| t == "Loading"), "{theme:?}: nor waited for");
        let (mut h, host) = versions_panel(theme);
        let last = version_row("c1", None, (None, false), "2026-11-08T15:30:00Z");
        versions_answer(&mut h, &host, Ok(crate::VersionsPage { versions: vec![last], more: false }));
        h.run_steps(2);
        answer_read(&mut h, &host, Err("unreadable".to_string().into()));
        h.run_steps(2);
        assert!(has_id(&h, "workspace.versions.changes.failed") && !no_changes_said(&h), "{theme:?}");
        assert!(host.reads.lock().unwrap().is_empty(), "{theme:?}: not asked again every frame");
    });
}

fn agent_adds(h: &mut Harness<'static, Shell>, name: &str) {
    let add = accepted(h, "engine.execute", serde_json::json!({ "command": "sketch.package.add", "params": { "name": name } }), false);
    assert!(crate::control::answer_request(h.state_mut(), &add).is_ok(), "{name}");
}

fn revisions(h: &Harness<'static, Shell>) -> (u64, Option<u64>) {
    (h.state().session.as_ref().unwrap().revision(), h.state().versions.comparing.as_ref().map(|(key, _)| key.1))
}

fn found(n: u8) -> archforge_notations::differences::Difference {
    use archforge_notations::differences::{Area, ChangeKind, Difference};
    Difference {
        id: archforge_mof::Uuid([n; 16]),
        class: archforge_core::SKILL,
        area: Area::Model,
        kind: ChangeKind::Changed,
        name: None,
        path: vec![],
        converted: None,
        retyped: None,
        value_types: None,
    }
}

#[test]
fn working_changes_keep_up_while_an_agent_edits() {
    in_both_appearances(|theme| {
        let (mut h, _host) = changes_panel(theme);
        let ((first, _), (tx, rx)) = (revisions(&h), std::sync::mpsc::channel());
        h.state_mut().versions.comparing = Some(((Some("c1".to_string()), first), rx));
        agent_adds(&mut h, "crm");
        h.run_steps(2);
        assert_eq!(revisions(&h).1, Some(first), "{theme:?}: one at a time, whatever the agent does");
        tx.send(Ok(vec![found(1), found(2), found(3)])).unwrap();
        h.run_steps(1);
        assert_eq!(h.state().versions.working, 3, "{theme:?}: what it read lands, though the rows moved on");
        assert_eq!(h.state().versions.compared, Some((Some("c1".to_string()), first)), "{theme:?}: pinned to the rows it read");
        assert!(!crate::versions::settled(h.state()), "{theme:?}: and it is not called current");
        let (now, comparing) = revisions(&h);
        assert_eq!(comparing, Some(now), "{theme:?}: the newest rows are next, in that same frame");
        assert_ne!(now, first, "{theme:?}");
        compared(&mut h);
        assert!(h.state().versions.working == 1 && crate::versions::settled(h.state()), "{theme:?}: crm");

        let (behind, (tx, rx)) = (revisions(&h).0, std::sync::mpsc::channel());
        h.state_mut().versions.comparing = Some(((Some("c1".to_string()), behind), rx));
        agent_adds(&mut h, "more");
        tx.send(Err("the comparison stopped".to_string())).unwrap();
        h.run_steps(1);
        assert!(!has_id(&h, "workspace.versions.changes.failed"), "{theme:?}: a failure for rows that moved on says nothing of the newest");
        compared(&mut h);
        assert!(h.state().versions.working == 2 && crate::versions::settled(h.state()), "{theme:?}: crm and more");

        let (now, (tx, rx)) = (revisions(&h).0, std::sync::mpsc::channel());
        h.state_mut().versions.comparing = Some(((Some("older".to_string()), now), rx));
        tx.send(Ok(vec![found(9)])).unwrap();
        h.run_steps(1);
        assert_eq!(h.state().versions.working, 2, "{theme:?}: against a version no longer the last it says nothing");
    });
}

fn page_with(newest: &str) -> crate::VersionsPage {
    let row = |hash: &str| version_row(hash, None, (None, false), "2026-11-08T15:30:00Z");
    crate::VersionsPage { versions: vec![row(newest), row("c1")], more: false }
}

fn saved(h: &mut Harness<'static, Shell>, host: &SavingHost) {
    h.state_mut().save();
    host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
}

fn comparison_ends(h: &mut Harness<'static, Shell>, last: &str, revision: u64) {
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().versions.comparing = Some(((Some(last.to_string()), revision), rx));
    tx.send(Ok(vec![found(1), found(2), found(3)])).unwrap();
    h.run_steps(1);
}

#[test]
fn working_changes_wait_for_the_version_a_save_made() {
    in_both_appearances(|theme| {
        let (mut h, host) = changes_panel(theme);
        agent_adds(&mut h, "crm");
        compared(&mut h);
        let (behind, shown) = (revisions(&h).0, h.state().versions.compared.clone());
        agent_adds(&mut h, "more");
        saved(&mut h, &host);
        h.run_steps(2);
        assert!(h.state().versions.comparing.is_none(), "{theme:?}: none starts against the page kept meanwhile");
        comparison_ends(&mut h, "c1", behind);
        assert_eq!((h.state().versions.working, &h.state().versions.compared), (1, &shown), "{theme:?}: nor does one land");
        assert!(!crate::versions::settled(h.state()), "{theme:?}");
        versions_answer(&mut h, &host, Ok(page_with("c2")));
        let rows = rows_now(&h);
        answer_read(&mut h, &host, Ok(rows));
        compared(&mut h);
        let v = &h.state().versions;
        assert_eq!(v.compared.as_ref().map(|key| key.0.as_deref()), Some(Some("c2")), "{theme:?}");
        assert!(v.working == 0 && crate::versions::settled(h.state()), "{theme:?}: what was saved is no working change");
    });
}

#[test]
fn working_changes_say_so_when_the_read_after_a_save_fails() {
    in_both_appearances(|theme| {
        let (mut h, host) = changes_panel(theme);
        agent_adds(&mut h, "crm");
        compared(&mut h);
        saved(&mut h, &host);
        versions_answer(&mut h, &host, Err("the server stopped".to_string()));
        h.run_steps(1);
        let failed = "workspace.versions.changes.failed";
        assert!(has_id(&h, failed) && !no_changes_said(&h) && h.state().versions.working == 0, "{theme:?}: {:?}", painted(&h));
        assert!(h.state().versions.compared.is_none() && !crate::versions::settled(h.state()), "{theme:?}");
        let off = crate::save_version::off_because(h.state());
        assert_eq!(off, Some(crate::i18n::tr("The changes couldn't be compared.")), "{theme:?}: Save version says why it is off, not Loading");
        let now = revisions(&h).0;
        comparison_ends(&mut h, "c1", now);
        assert_eq!(h.state().versions.working, 0, "{theme:?}: the kept page is no last version to count against");
        click_id(&mut h, "workspace.versions.retry");
        versions_answer(&mut h, &host, Ok(page_with("c2")));
        let rows = rows_now(&h);
        answer_read(&mut h, &host, Ok(rows));
        compared(&mut h);
        assert!(!has_id(&h, failed) && h.state().versions.working == 0 && crate::versions::settled(h.state()), "{theme:?}");
    });
}

#[test]
fn a_read_from_before_a_save_ended_is_not_the_last_word() {
    in_both_appearances(|theme| {
        let (mut h, host) = changes_panel(theme);
        h.state_mut().versions.stale = true;
        h.run_steps(2);
        h.state_mut().versions.stale = true;
        let reply = host.version_reads.lock().unwrap().pop().expect("a read was asked for");
        reply.send(Ok(page_with("c1"))).unwrap();
        h.run_steps(1);
        assert!(!crate::versions::settled(h.state()), "{theme:?}");
        assert_eq!(host.version_reads.lock().unwrap().len(), 1, "{theme:?}: read again at once");
        versions_answer(&mut h, &host, Ok(page_with("c1")));
        assert!(crate::versions::settled(h.state()), "{theme:?}: a save that made no version leaves the comparison good");
    });
}

#[test]
fn a_restore_that_ends_without_replacing_reads_the_versions_again() {
    use crate::replace::JobFailure;
    type Ending = fn(RestoreEnds);
    let endings: [Ending; 3] = [
        |(answer, _)| answer.send(Err(JobFailure::WorkSaved("told".into()))).unwrap(),
        |(answer, reading)| {
            answer.send(Err(JobFailure::Unclear)).unwrap();
            reading.send(Ok(false)).unwrap();
        },
        |(answer, reading)| {
            answer.send(Err(JobFailure::Unclear)).unwrap();
            drop(reading);
        },
    ];
    for (ending, theme) in endings.into_iter().flat_map(|e| [(e, ThemeKind::Light), (e, ThemeKind::Dark)]) {
        let (mut h, host, earlier) = work_and_earlier();
        h.state_mut().state.theme = theme;
        versions_answer(&mut h, &host, Ok(page_with("c1")));
        answer_read(&mut h, &host, Ok(earlier.clone()));
        ending(restore_under_way(&mut h, &host, earlier));
        h.run_steps(6);
        assert_eq!(host.version_reads.lock().unwrap().len(), 1, "{theme:?}: {:?}", h.state().save_error);
    }
}

#[test]
fn before_the_first_version_everything_is_added_but_the_root() {
    in_both_appearances(|theme| {
        let (mut h, host) = versions_panel(theme);
        add_schema(&mut h, "crm");
        versions_answer(&mut h, &host, Ok(crate::VersionsPage::default()));
        compared(&mut h);
        assert_eq!(h.state().versions.working, 1, "{theme:?}: the schema");
    });
}

fn long_page(from: usize, to: usize, more: bool) -> crate::VersionsPage {
    let entry = |i: usize| version_row(&format!("v{i}"), i.is_multiple_of(2).then_some("Described"), (None, false), "2026-11-08T15:30:00Z");
    crate::VersionsPage { versions: (from..to).map(entry).collect(), more }
}

fn long_history(theme: ThemeKind) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>) {
    let (mut h, host) = versions_panel(theme);
    versions_answer(&mut h, &host, Ok(long_page(0, 50, true)));
    (h, host)
}

fn click_id(h: &mut Harness<'static, Shell>, id: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
}

#[test]
fn show_more_adds_the_next_page() {
    in_both_appearances(|theme| {
        let (mut h, host) = long_history(theme);
        let (more, all) = ("workspace.versions.more", "workspace.versions.all");
        assert!(has_id(&h, all) && painted(&h).iter().any(|t| t == "50+"), "{theme:?}: {:?}", painted(&h));
        h.state_mut().versions.selected = Some("v0".to_string());
        scrolled_to_end(&mut h);
        assert!(has_id(&h, "workspace.versions.row.v49"), "{theme:?}");
        click_id(&mut h, more);
        assert!(h.ctx.has_requested_repaint(), "{theme:?}: the window looks again for it");
        assert_eq!(host.version_asks.lock().unwrap().last().unwrap().as_deref(), Some("v49"), "{theme:?}");
        click_id(&mut h, more);
        assert_eq!(host.version_reads.lock().unwrap().len(), 1, "{theme:?}: one at a time");
        versions_answer(&mut h, &host, Ok(long_page(50, 60, false)));
        assert!(painted(&h).iter().any(|t| t == "60") && !has_id(&h, more), "{theme:?}: {:?}", painted(&h));
        assert_eq!(h.state().versions.selected.as_deref(), Some("v0"), "{theme:?}: the selection held as the list grew");
        let (mut h, host) = versions_panel(theme);
        versions_answer(&mut h, &host, Ok(two_versions()));
        assert!(!has_id(&h, all) && !has_id(&h, more), "{theme:?}: a short list");
    });
}

#[test]
fn a_next_page_belongs_to_the_list_it_was_asked_for() {
    in_both_appearances(|theme| {
        let (mut h, host) = long_history(theme);
        let more_id = "workspace.versions.more";
        for change in [|s: &mut Shell| s.versions.stale = true, |s: &mut Shell| s.session_replaced()] {
            click_id_when_shown(&mut h, more_id);
            let next = host.version_reads.lock().unwrap().pop().unwrap();
            change(h.state_mut());
            h.run_steps(2);
            assert!(next.send(Ok(long_page(50, 60, false))).is_err(), "{theme:?}: its answer has nowhere to land");
            versions_answer(&mut h, &host, Ok(long_page(0, 50, true)));
            assert!(painted(&h).iter().any(|t| t == "50+"), "{theme:?}");
        }
        click_id_when_shown(&mut h, more_id);
        versions_answer(&mut h, &host, Err("the server stopped".to_string()));
        assert!(painted(&h).iter().any(|t| t == "50+") && !has_id(&h, "workspace.versions.failed"), "{theme:?}: the list stays");
        scrolled_to_end(&mut h);
        click_id(&mut h, "workspace.versions.more.retry");
        assert_eq!(host.version_asks.lock().unwrap().last().unwrap().as_deref(), Some("v49"), "{theme:?}: that page only");
        versions_answer(&mut h, &host, Ok(long_page(50, 52, true)));
        assert!(painted(&h).iter().any(|t| t == "52+"), "{theme:?}");
        click_id_when_shown(&mut h, more_id);
        let next = host.version_reads.lock().unwrap().pop().unwrap();
        h.state_mut().services.projects = None;
        h.state_mut().session_replaced();
        h.run_steps(2);
        assert!(next.send(Ok(long_page(60, 61, false))).is_err(), "{theme:?}: with no host to read again too");
    });
}

#[test]
fn the_keys_reach_every_history_row() {
    let row = |i: usize| format!("workspace.versions.row.v{i}");
    in_both_appearances(|theme| {
        let (mut h, host) = versions_panel(theme);
        let mut page = long_page(0, 50, true);
        page.versions.iter_mut().skip(20).for_each(|v| v.shared = true);
        versions_answer(&mut h, &host, Ok(page));
        assert!(!has_id(&h, &row(30)), "{theme:?}: out of view");
        let (top, bottom) = (rect_of(&h, "workspace.versions.all").bottom(), rect_of(&h, "workspace.explorer.resize").bottom());
        let whole = |h: &Harness<'static, Shell>, i: usize| {
            let at = rect_of(h, &row(i));
            h.ctx.memory(|m| m.has_focus(crate::widgets::egui_id(&row(i)))) && at.top() >= top && at.bottom() <= bottom - 8.0
        };
        h.ctx.memory_mut(|m| m.request_focus(crate::widgets::egui_id(&row(0))));
        h.run_steps(1);
        for i in 1..=30 {
            key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
            assert!(whole(&h, i), "{theme:?}: ↓ reached v{i}");
        }
        assert!(rect_of(&h, "workspace.versions.shared").bottom() <= rect_of(&h, &row(20)).top(), "{theme:?}: a divider over v20");
        let before = rect_of(&h, &row(30));
        crate::support::open(h.state_mut());
        h.run_steps(1);
        assert!(h.ctx.memory(|m| m.has_focus(crate::widgets::egui_id(&row(30)))), "{theme:?}: the row has the focus behind About");
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        assert!(has_id(&h, &row(30)) && rect_of(&h, &row(30)) == before, "{theme:?}: behind About the keys are the dialog's");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        h.run_steps(2);
        assert!(h.state().about.is_none() && rect_of(&h, &row(30)) == before, "{theme:?}: About closed");
        h.ctx.memory_mut(|m| m.request_focus(crate::widgets::egui_id(&row(30))));
        h.run_steps(1);
        for i in (5..30).rev() {
            key(&mut h, egui::Key::ArrowUp, egui::Modifiers::NONE);
            assert!(whole(&h, i), "{theme:?}: ↑ reached v{i}");
        }
        h.ctx.memory_mut(|m| m.request_focus(crate::widgets::egui_id(&row(5))));
        h.run_steps(1);
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        assert!(whole(&h, 6), "{theme:?}: and with it gone they move again");
        let opened = |h: &Harness<'static, Shell>| h.state().versions.selected.as_deref() == Some("v6");
        pressed_until(&mut h, egui::Key::Enter, opened, &format!("{theme:?}: Enter opened the one reached"));
    });
}

fn scrolled_to_end(h: &mut Harness<'static, Shell>) {
    let at = rect_of(h, "workspace.versions.history").center() + egui::vec2(0.0, 200.0);
    h.event(egui::Event::PointerMoved(at));
    for _ in 0..12 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -1200.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run_steps(2);
    }
}

fn click_id_when_shown(h: &mut Harness<'static, Shell>, id: &str) {
    scrolled_to_end(h);
    click_id(h, id);
}

#[test]
fn a_selection_is_held_by_its_hash() {
    use egui_kittest::kittest::Queryable;
    in_both_appearances(|theme| {
        let (mut h, host) = long_history(theme);
        let (hidden, described) = ("workspace.versions.row.v1", "workspace.versions.described");
        click_id(&mut h, hidden);
        assert_eq!(h.state().versions.selected.as_deref(), Some("v1"), "{theme:?}");
        assert!(h.query_by_label_contains(", selected").is_some(), "{theme:?}: read out");
        click_id(&mut h, described);
        assert!(!has_id(&h, hidden) && has_id(&h, "workspace.versions.row.v0"), "{theme:?}: filtered");
        assert_eq!(h.state().versions.selected.as_deref(), Some("v1"), "{theme:?}: still chosen, nothing else is");
        h.state_mut().versions.stale = true;
        h.run_steps(2);
        versions_answer(&mut h, &host, Ok(long_page(0, 50, true)));
        assert_eq!(h.state().versions.selected.as_deref(), Some("v1"), "{theme:?}: through a read again");
        click_id(&mut h, "workspace.versions.all");
        assert!(has_id(&h, hidden) && h.query_by_label_contains(", selected").is_some(), "{theme:?}: and shown again");
        click_id(&mut h, described);
        h.state_mut().session_replaced();
        h.run_steps(2);
        versions_answer(&mut h, &host, Ok(long_page(0, 50, true)));
        assert!(h.state().versions.selected.is_none() && has_id(&h, hidden), "{theme:?}: a new session lets go of both");
        click_id(&mut h, described);
        versions_answer_none(&mut h, &host);
        assert!(painted(&h).iter().any(|t| t == "None of these versions has a description."), "{theme:?}");
    });
}

fn versions_answer_none(h: &mut Harness<'static, Shell>, host: &SavingHost) {
    h.state_mut().versions.stale = true;
    let odd = (0..3).map(|i| version_row(&format!("o{i}"), None, (None, false), "2026-11-08T15:30:00Z")).collect();
    h.run_steps(2);
    versions_answer(h, host, Ok(crate::VersionsPage { versions: odd, more: true }));
}

fn save_dialog(theme: ThemeKind) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>) {
    let (mut h, host) = changes_panel(theme);
    add_schema(&mut h, "crm");
    compared(&mut h);
    click_id(&mut h, "workspace.versions.save");
    assert!(dialog_open(&h), "{theme:?}: it opens");
    (h, host)
}

fn dialog_open(h: &Harness<'static, Shell>) -> bool {
    h.state().versions.dialog.is_some()
}

fn focused_on(h: &Harness<'static, Shell>, id: &str) -> bool {
    h.ctx.memory(|m| m.has_focus(crate::widgets::egui_id(id)))
}

#[test]
fn save_version_saves_what_was_reviewed_once() {
    let save = "workspace.versions.dialog.save";
    in_both_appearances(|theme| {
        let (mut h, host) = save_dialog(theme);
        assert!(focused_on(&h, "workspace.versions.dialog.description"), "{theme:?}: the keyboard starts in the field");
        assert!(painted(&h).iter().any(|t| t.starts_with("1 model element changed since")), "{:?}", painted(&h));
        click_id(&mut h, save);
        assert!(host.saves.lock().unwrap().is_empty(), "{theme:?}: a description is needed");
        click_id(&mut h, "workspace.versions.dialog.description");
        h.event(egui::Event::Text("Added crm".into()));
        click_id(&mut h, save);
        click_id(&mut h, save);
        assert_eq!(host.saves.lock().unwrap().len(), 1, "{theme:?}: once");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(dialog_open(&h), "{theme:?}: a save under way is not called off");
        assert_eq!(*host.descriptions.lock().unwrap(), [Some("Added crm".to_string())], "{theme:?}");
        let rows = rows_now(&h);
        host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
        h.run_steps(3);
        assert!(!dialog_open(&h) && h.state().versions.focus_save, "{theme:?}: done, the keyboard waiting for the read after the save");
        add_schema(&mut h, "later");
        versions_answer(&mut h, &host, Ok(page_with("c2")));
        answer_read(&mut h, &host, Ok(rows));
        compared(&mut h);
        assert!(focused_on(&h, "workspace.versions.save"), "{theme:?}: and back on the button once it is on");
    });
}

#[test]
fn save_version_lets_go_of_the_keyboard_when_nothing_is_left() {
    in_both_appearances(|theme| {
        let (mut h, host) = save_dialog(theme);
        h.event(egui::Event::Text("Added crm".into()));
        h.run_steps(1);
        click_id(&mut h, "workspace.versions.dialog.save");
        let rows = rows_now(&h);
        host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
        h.run_steps(3);
        versions_answer(&mut h, &host, Ok(page_with("c2")));
        answer_read(&mut h, &host, Ok(rows));
        compared(&mut h);
        assert!(!dialog_open(&h) && !h.state().versions.focus_save && h.state().versions.working == 0, "{theme:?}");
    });
}

#[test]
fn save_version_says_when_the_model_moved_and_waits_for_the_summary() {
    let (save, warning) = ("workspace.versions.dialog.save", "workspace.versions.dialog.warning");
    in_both_appearances(|theme| {
        let (mut h, host) = save_dialog(theme);
        h.event(egui::Event::Text("Two schemas".into()));
        let (_tx, rx) = std::sync::mpsc::channel();
        let key = h.state().versions.compared.clone().unwrap();
        h.state_mut().versions.comparing = Some((key, rx));
        add_schema(&mut h, "billing");
        click_id(&mut h, save);
        assert!(host.saves.lock().unwrap().is_empty() && !has_id(&h, warning), "{theme:?}: not before the summary is of the new rows");
        h.state_mut().versions.comparing = None;
        compared(&mut h);
        assert!(has_id(&h, warning) && painted(&h).iter().any(|t| t.starts_with("2 model elements changed")), "{theme:?}: {:?}", painted(&h));
        click_id(&mut h, save);
        assert_eq!(host.saves.lock().unwrap().len(), 1, "{theme:?}: now it can");
    });
}

#[test]
fn a_dialog_whose_changes_are_undone_has_nothing_to_save() {
    in_both_appearances(|theme| {
        let (mut h, host) = save_dialog(theme);
        h.event(egui::Event::Text("Gone".into()));
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        compared(&mut h);
        assert!(no_changes_said(&h) && h.state().versions.working == 0, "{theme:?}: {:?}", painted(&h));
        let key = h.state().versions.compared.clone().unwrap();
        crate::versions::settle_changes(h.state_mut(), key, Err("no reply".into()));
        click_id(&mut h, "workspace.versions.dialog.save");
        assert!(host.saves.lock().unwrap().is_empty() && painted(&h).iter().filter(|t| t.starts_with("The changes c")).count() == 2, "{theme:?}");
        assert!(crate::save_version::off_because(h.state()).is_some_and(|w| w.starts_with("The changes couldn't")), "{theme:?}");
    });
}

#[test]
fn the_save_dialog_keeps_the_keys_from_what_is_behind_it() {
    let field = "workspace.versions.dialog.description";
    in_both_appearances(|theme| {
        let (mut h, host) = save_dialog(theme);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(dialog_open(&h) && focused_on(&h, field), "{theme:?}: Enter with no description keeps the field");
        h.ctx.memory_mut(|m| m.surrender_focus(crate::widgets::egui_id(field)));
        let revision = h.state().session.as_ref().unwrap().revision();
        key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
        key(&mut h, egui::Key::S, egui::Modifiers::COMMAND);
        assert_eq!(h.state().session.as_ref().unwrap().revision(), revision, "{theme:?}: no undo behind it");
        assert!(host.saves.lock().unwrap().is_empty() && dialog_open(&h), "{theme:?}: no Save behind it");
        assert!(
            ![crate::actions::GENERATE, crate::actions::OPEN, crate::actions::VERSIONS].iter().any(|a| crate::actions::available(h.state(), a)),
            "{theme:?}"
        );
    });
}

#[test]
fn a_failed_save_keeps_the_description_and_offers_retry() {
    in_both_appearances(|theme| {
        let (mut h, host) = save_dialog(theme);
        h.event(egui::Event::Text("Kept".into()));
        click_id(&mut h, "workspace.versions.dialog.save");
        drop(host.saves.lock().unwrap().pop());
        h.run_steps(3);
        assert!(has_id(&h, "workspace.versions.dialog.warning"), "{theme:?}");
        assert_eq!(h.state().versions.dialog.as_ref().unwrap().text, "Kept", "{theme:?}");
        assert!(painted(&h).iter().any(|t| t == "Retry"), "{theme:?}");
        click_id(&mut h, "workspace.versions.dialog.description");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(host.descriptions.lock().unwrap().len(), 1, "{theme:?}: it may have made a version, so not before the list has been read");
        versions_answer(&mut h, &host, Ok(page_with("c1")));
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(*host.descriptions.lock().unwrap(), [Some("Kept".to_string()), Some("Kept".to_string())], "{theme:?}");
    });
}

#[test]
fn an_enter_that_does_nothing_leaves_a_dialogs_typing_to_undo() {
    let (mut h, _host) = save_dialog(ThemeKind::Light);
    h.event(egui::Event::Text(" ".into()));
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run_steps(2);
    let text = |h: &Harness<'static, Shell>| h.state().versions.dialog.as_ref().unwrap().text.clone();
    assert_eq!(text(&h), " ");
    key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(text(&h), "");

    let (mut h, _host) = branches::naming(ThemeKind::Light, "TRY Cancellations");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run_steps(2);
    assert!(painted_has(&h, "TRY Cancellations"));
    key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
    assert!(!painted_has(&h, "TRY Cancellations"), "{:?}", painted(&h));
}

#[test]
fn the_save_dialog_goes_with_what_it_reviews() {
    let goes: [(&str, fn(&mut Shell)); 3] = [
        ("project", |s| s.project.as_mut().unwrap().path = "/tmp/Other.archforge".into()),
        ("session", |s| s.session_replaced()),
        ("hold", |s| s.begin_hold().unwrap()),
    ];
    in_both_appearances(|theme| {
        for (what, step) in goes {
            let (mut h, _host) = save_dialog(theme);
            step(h.state_mut());
            h.run_steps(2);
            assert!(!dialog_open(&h), "{theme:?}: {what}");
        }
        let (mut h, _host) = save_dialog(theme);
        for more in NOT_ALONE {
            key(&mut h, egui::Key::Escape, more);
            assert!(dialog_open(&h), "{theme:?}: Esc with {more:?}");
        }
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(!dialog_open(&h) && focused_on(&h, "workspace.versions.save"), "{theme:?}: Esc");
        click_id(&mut h, "workspace.versions.save");
        click_id(&mut h, "workspace.versions.dialog.cancel");
        assert!(!dialog_open(&h) && h.state().versions.working == 1, "{theme:?}: Cancel changes nothing");
    });
}

#[test]
fn save_version_is_off_unless_there_is_settled_work_to_save() {
    let button = "workspace.versions.save";
    in_both_appearances(|theme| {
        let (mut h, host) = changes_panel(theme);
        click_id(&mut h, button);
        assert!(!dialog_open(&h), "{theme:?}: no changes");
        h.state_mut().versions.compared = None;
        assert_eq!(crate::save_version::off_because(h.state()), Some(crate::i18n::tr("Loading")), "{theme:?}: not yet compared");
        add_schema(&mut h, "crm");
        compared(&mut h);
        assert!(crate::save_version::off_because(h.state()).is_none(), "{theme:?}: on");
        h.state_mut().save();
        h.run_steps(2);
        click_id(&mut h, button);
        assert!(!dialog_open(&h), "{theme:?}: a save under way");
        host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
        h.run_steps(3);
        start_viewing(&mut h, "c1");
        let earlier = rows_now(&h);
        answer_read(&mut h, &host, Ok(earlier));
        versions_answer(&mut h, &host, Ok(two_versions()));
        click_id(&mut h, button);
        assert!(!dialog_open(&h), "{theme:?}: a version in view");
        assert!(crate::save_version::off_because(h.state()).is_some_and(|w| w.starts_with("Back to current work")), "{theme:?}");
    });
}

#[test]
fn a_second_notations_cards_and_lines_draw_route_arrange_and_take_their_look_on_the_same_canvas() {
    let (mut h, d, a, b, e) = sketch_harness();
    let texts = painted(&h);
    for t in ["CLASS", "Party", "partyId", "rename", "Customer", "since", "specific"] {
        assert!(texts.iter().any(|x| x == t), "{t} is drawn: {texts:?}");
    }
    let found = ids(&h);
    assert_eq!(found.iter().filter(|i| i.starts_with("workspace.canvas.node.")).count(), 2);
    assert!(found.iter().any(|i| *i == format!("workspace.canvas.edge.{e}")));
    assert_eq!(h.state().canvas.ends.len(), 1, "the specific end's text, which the user may move");
    let (dobj, eobj, aobj, bobj) = {
        let st = h.state().session.as_ref().unwrap().doc();
        let o = |x: &str| st.by_uuid(archforge_mof::Uuid::parse(x).unwrap()).unwrap();
        (o(&d), o(&e), o(&a), o(&b))
    };
    let route = archforge_diagram::Grid::build(h.state().session.as_ref().unwrap().doc(), dobj).line(eobj).unwrap().to_vec();
    assert!(route.len() >= 2, "{route:?}");
    let at = rect_of(&h, "workspace.tools.arrange").center();
    click(&mut h, at);
    h.run();
    let st = h.state().session.as_ref().unwrap().doc();
    let (top, bottom) = (archforge_diagram::grid::bounds_of(st, bobj), archforge_diagram::grid::bounds_of(st, aobj));
    assert!(top.y + top.height <= bottom.y, "Customer above Party: {top:?} {bottom:?}");
    h.state_mut().session.as_mut().unwrap().execute("diagram.style", &serde_json::json!({ "ids": [a], "fill": "#A0C4FF" })).unwrap();
    h.run();
    assert_eq!(look(&h, aobj).fill, crate::canvas::colour("#A0C4FF"));
    let own = |fill: egui::Color32| [fill.r(), fill.g(), fill.b(), fill.a()] == [0xA0, 0xC4, 0xFF, 0xFF];
    let filled = h.output().shapes.iter().any(|c| matches!(&c.shape, egui::Shape::Rect(r) if own(r.fill)));
    assert!(filled, "the card is filled in its own colour");
}

thread_local! {
    static SKETCH_CALLS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };

    static SKETCH_OPENED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn sketch_call(call: String) {
    SKETCH_CALLS.with_borrow_mut(|calls| calls.push(call));
}

fn sketch_calls() -> Vec<String> {
    SKETCH_CALLS.with_borrow(Clone::clone)
}

struct SketchKind(&'static str);

const SKETCH_MARKS: &str = "Sketch marks";

const SKETCH_ENDS: &str = "Drag onto another sketch card";

static SKETCH_TOOLS: &[archforge_shell_api::kinds::KindTool] = &[
    archforge_shell_api::kinds::KindTool {
        key: "class",
        icon: &crate::ux::icons::TABLE,
        hint: "Entity",
        use_: crate::kinds::ToolUse::Place,
        chevron: None,
        also: &[],
        wide: false,
    },
    archforge_shell_api::kinds::KindTool {
        key: "inherit",
        icon: &crate::ux::icons::TOOL_RELATIONSHIP,
        hint: "Relationship",
        use_: crate::kinds::ToolUse::Connect,
        chevron: None,
        also: &[],
        wide: false,
    },
];

static SKETCH_TYPES: &[archforge_shell_api::kinds::DiagramType] = &[
    archforge_shell_api::kinds::DiagramType {
        key: archforge_notations::fake::TYPES[0],
        word: || "Rough sketch".into(),
        description: || "Lines drawn in haste.".into(),
        new_word: || "New rough sketch".into(),
        sketch: |_, _, _| {},
    },
    archforge_shell_api::kinds::DiagramType {
        key: archforge_notations::fake::TYPES[1],
        word: || "Neat sketch".into(),
        description: || "Lines drawn with care.".into(),
        new_word: || "New neat sketch".into(),
        sketch: |_, _, _| {},
    },
];

static SKETCH_ROWS: &[&[crate::kinds::ModelRow]] = &[
    &[crate::kinds::ModelRow { key: "model.sketch-class", word: || "Class".into(), tool: crate::canvas::Tool::Place("class"), choice: None }],
    &[crate::kinds::ModelRow { key: "model.sketch-inherit", word: || "Inherit".into(), tool: crate::canvas::Tool::Connect("inherit"), choice: None }],
];

const SAME_ROWS: &str = "test.same-rows";

static SECOND_SKETCH_MENU: &[&[crate::kinds::ModelRow]] = &[&[crate::kinds::ModelRow {
    key: "model.second-sketch-class",
    word: || "Second class".into(),
    tool: crate::canvas::Tool::Place("class"),
    choice: None,
}]];

impl SketchKind {
    fn asked(&self, call: String) {
        sketch_call(if self.0 == SKETCH { call } else { format!("{}: {call}", self.0) });
    }
}

impl crate::kinds::DiagramKind for SketchKind {
    fn kind(&self) -> &'static str {
        self.0
    }
    fn types(&self) -> &'static [archforge_shell_api::kinds::DiagramType] {
        if self.0 == SKETCH { SKETCH_TYPES } else { &[] }
    }
    fn tools(&self) -> &'static [archforge_shell_api::kinds::KindTool] {
        SKETCH_TOOLS
    }
    fn menu_rows(&self) -> &'static [&'static [crate::kinds::ModelRow]] {
        if matches!(self.0, SKETCH | SAME_ROWS) { SKETCH_ROWS } else { SECOND_SKETCH_MENU }
    }
    fn word(&self) -> String {
        "Sketch".into()
    }
    fn icon(&self) -> &'static crate::ux::Icon {
        &crate::ux::icons::TABLE
    }
    fn group_word(&self) -> String {
        match self.0.strip_prefix("test.") {
            Some(own) if self.0 != SKETCH => format!("{}{} sketches", own[..1].to_uppercase(), &own[1..]),
            _ => "Sketches".into(),
        }
    }
    fn description(&self) -> String {
        "A sketch of classes".into()
    }
    fn new_word(&self) -> String {
        "New sketch".into()
    }
    fn owner_word(&self) -> String {
        "Package".into()
    }
    fn new_owner(&self) -> String {
        "New package".into()
    }
    fn owners(&self, store: &archforge_mof::Store) -> Vec<archforge_mof::Obj> {
        sketch_packages(store)
    }
    fn owner_of(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<archforge_mof::Obj> {
        None
    }
    fn add_owner(&self, _: &mut crate::cx::Ctx, _: &str) -> Result<String, String> {
        Err("the sketch makes no package".into())
    }
    fn status_marks(&self) -> Option<String> {
        Some(if self.0 == SKETCH { SKETCH_MARKS.into() } else { format!("{} marks", self.0) })
    }
    fn takes_part(&self, store: &archforge_mof::Store, element: archforge_mof::Obj) -> bool {
        store.class_of(element).ok() == Some(archforge_mof::toy::CLASS)
    }
    fn place(&self, _: &mut crate::cx::Ctx, tool: &'static str, _: archforge_mof::Obj, _: f64, _: f64) {
        self.asked(format!("place {tool}"));
    }
    fn connect(&self, cx: &mut crate::cx::Ctx, tool: &'static str, _: archforge_mof::Obj, from: archforge_mof::Uuid, to: archforge_mof::Uuid) {
        let name = |id| {
            cx.session.as_ref().and_then(|s| {
                let st = s.doc();
                let e = st.get(st.by_uuid(id)?, archforge_diagram::node::ELEMENT).ok()?.as_ref()?;
                Some(archforge_core::name_of(st, e))
            })
        };
        self.asked(format!("connect {tool} {} {}", name(from).unwrap_or_default(), name(to).unwrap_or_default()));
    }
    fn reuse(&self, _: &mut crate::cx::Ctx, chooser: archforge_shell_api::relationship_reuse::Chooser, chosen: archforge_mof::Uuid) {
        self.asked(format!("reuse {chosen} of {}", chooser.candidates.len()));
    }
    fn connect_to_new(&self, _: &mut crate::cx::Ctx, tool: &'static str, _: archforge_mof::Obj, _: archforge_mof::Uuid, _: f64, _: f64) {
        self.asked(format!("connect to new {tool}"));
    }
    fn popover_takes_keys(&self, key: &str) -> bool {
        (self.0 == SKETCH && key == SKETCH_POPOVER) || (self.0 == "test.second" && key == SECOND_KINDS)
    }
    fn rename(&self, cx: &mut crate::cx::Ctx, element: archforge_mof::Uuid, name: &str) -> Result<(), String> {
        self.asked(format!("rename {name}"));
        let class = cx
            .session
            .as_ref()
            .and_then(|s| s.doc().by_uuid(element))
            .is_some_and(|o| cx.session.as_ref().is_some_and(|s| s.doc().class_of(o).ok() == Some(archforge_mof::toy::CLASS)));
        if !class {
            return Ok(());
        }
        archforge_shell_api::panels::run_cx(cx, "sketch.class.rename", serde_json::json!({ "class": element.to_string(), "name": name })).map(|_| ())
    }
    fn open(&self, cx: &mut crate::cx::Ctx, element: archforge_mof::Uuid, row: Option<usize>) {
        let name = cx.session.as_ref().and_then(|s| s.doc().by_uuid(element).map(|e| archforge_core::name_of(s.doc(), e)));
        if name.as_deref() == Some(SKETCH_OPENS) {
            let call = format!("open {row:?}");
            SKETCH_OPENED.with_borrow_mut(|calls| calls.push(if self.0 == SKETCH { call } else { format!("{}: {call}", self.0) }));
        } else {
            self.asked(format!("open {row:?}"));
        }
    }
    fn reconnects(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<String> {
        Some(if self.0 == SKETCH { SKETCH_ENDS.into() } else { format!("Drag onto another {} card", self.0) })
    }
    fn menu(&self, store: &archforge_mof::Store, element: archforge_mof::Obj, mac: bool) -> Option<Vec<crate::kinds::MenuRow>> {
        let first = crate::kinds::MenuRow {
            key: "sketch-first",
            label: "Sketch first",
            keys: "F",
            live: false,
            first: true,
            run: |_, _| sketch_call("menu first".into()),
        };
        let own = crate::kinds::MenuRow {
            key: "sketch-own",
            label: "Sketch own",
            keys: if mac { "⌥S" } else { "Alt S" },
            live: true,
            first: false,
            run: |cx, menu| {
                let name = cx.session.as_ref().and_then(|s| s.doc().by_uuid(menu.element).map(|e| archforge_core::name_of(s.doc(), e)));
                sketch_call(format!("menu own {}", name.unwrap_or_default()));
            },
        };
        (self.0 == SKETCH && archforge_core::name_of(store, element) == "Party").then(|| vec![first, own])
    }
    fn opens_on_double_click(&self, store: &archforge_mof::Store, element: archforge_mof::Obj) -> bool {
        self.0 == SKETCH_OPENER && archforge_core::name_of(store, element) == SKETCH_OPENS
    }
    fn name_field(
        &self,
        _: &egui::Painter,
        store: &archforge_mof::Store,
        node: archforge_mof::Obj,
        rect: egui::Rect,
        _: &str,
        z: f32,
    ) -> Option<(egui::Rect, crate::ux::Type)> {
        let element = crate::canvas::element_of(store, node, archforge_diagram::node::ELEMENT)?;
        (self.0 == SKETCH && archforge_core::name_of(store, element) == SKETCH_DRAWN)
            .then(|| (sketch_part(rect, z), crate::ux::types::SMALL.scaled(z)))
    }
    fn draw_card(
        &self,
        paint: &egui::Painter,
        d: &crate::canvas::Drawing<'_>,
        card: &crate::canvas::CardDrawn<'_>,
        registry: &mut crate::widgets::Registry,
        ui: &egui::Ui,
    ) -> bool {
        if self.0 != SKETCH || archforge_core::name_of(d.store, card.element) != SKETCH_DRAWN {
            return false;
        }
        let z = d.view.zoom;
        paint.rect_filled(card.rect, 0.0, d.p.surface);
        crate::ux::text(paint, card.rect.min + egui::vec2(8.0, 8.0) * z, SKETCH_WORD, crate::ux::types::UI.scaled(z), d.p.text, None);
        let Ok(id) = d.store.uuid(card.node) else { return true };
        let part = sketch_part(card.rect, z);
        paint.rect_filled(part, 0.0, d.p.surface);
        crate::widgets::record_visible(ui, registry, &format!("workspace.canvas.node.{id}.sketch-part"), "tab", part);
        d.parts.borrow_mut().push(crate::canvas::CardPart {
            rect: part,
            shape: archforge_diagram::grid::Shape::Box,
            node: id,
            hover: Some(SKETCH_PART_SAYS.into()),
        });
        let label = egui::Rect::from_min_size(card.rect.left_bottom() + egui::vec2(0.0, 6.0) * z, egui::vec2(card.rect.width(), 16.0 * z));
        let label_id = format!("workspace.canvas.node.{id}.sketch-label");
        crate::widgets::record_visible(ui, registry, &label_id, "label", label);
        d.labels.borrow_mut().push(crate::canvas::CardLabel {
            rect: label,
            node: id,
            id: label_id,
            shown: SKETCH_LABEL_SAYS.into(),
            whole: SKETCH_LABEL_SAYS.into(),
            hovers: true,
        });
        true
    }
    fn draw_links(&self, paint: &egui::Painter, d: &crate::canvas::Drawing<'_>, registry: &mut crate::widgets::Registry, ui: &egui::Ui) {
        let Some((n, _)) = d.boxes().next() else { return };
        let at = d.node_rect(n).left_bottom() + egui::vec2(0.0, 30.0);
        let rect = crate::ux::text(paint, at, SKETCH_LINKS, crate::ux::types::SMALL, d.p.text, None);
        crate::widgets::record_visible(ui, registry, &format!("workspace.canvas.sketch-links.{}", self.0), "label", rect);
    }
    fn card_extras(
        &self,
        paint: &egui::Painter,
        d: &crate::canvas::Drawing<'_>,
        card: &crate::canvas::CardDrawn<'_>,
        registry: &mut crate::widgets::Registry,
        ui: &egui::Ui,
    ) {
        if self.0 != SKETCH {
            return;
        }
        let at = card.rect.right_top() - egui::vec2(90.0, 8.0);
        let rect = crate::ux::text(paint, at, SKETCH_OVER, crate::ux::types::SMALL, d.p.text, None);
        if let Ok(id) = d.store.uuid(card.node) {
            crate::widgets::record_visible(ui, registry, &format!("workspace.canvas.sketch-over.{id}"), "label", rect);
        }
    }
    fn line_ends(
        &self,
        _: &egui::Painter,
        d: &crate::canvas::Drawing<'_>,
        line: &crate::canvas::LineEnds<'_>,
        points: &mut [egui::Pos2],
        registry: &mut crate::widgets::Registry,
        ui: &egui::Ui,
    ) -> Vec<egui::Shape> {
        if self.0 != SKETCH {
            return Vec::new();
        }
        let (Some(start), Some(next)) = (points.first().copied(), points.get(1).copied()) else { return Vec::new() };
        let moved = start + (next - start).normalized() * SKETCH_END_SHIFT;
        d.moved_ends.borrow_mut().push((start, moved));
        points[0] = moved;
        let square = egui::Rect::from_center_size(moved, egui::Vec2::splat(8.0));
        if let Ok(id) = d.store.uuid(line.line) {
            crate::widgets::record_visible(ui, registry, &format!("workspace.canvas.sketch-end.{id}"), "label", square);
        }
        vec![egui::Shape::rect_filled(square, 0.0, line.stroke.color)]
    }
    fn line_extras(
        &self,
        _: &egui::Painter,
        _: &crate::canvas::Drawing<'_>,
        line: &crate::canvas::LineDrawn<'_>,
        _: &mut crate::widgets::Registry,
        _: &egui::Ui,
    ) -> Option<egui::Rect> {
        (self.0 == SKETCH)
            .then(|| egui::Rect::from_center_size(crate::canvas::along(line.points, 0.5) - egui::vec2(0.0, 30.0), egui::vec2(60.0, 14.0)))
    }
    fn line_caption(
        &self,
        paint: &egui::Painter,
        d: &crate::canvas::Drawing<'_>,
        line: &crate::canvas::LineDrawn<'_>,
        name: Option<egui::Rect>,
        registry: &mut crate::widgets::Registry,
        ui: &egui::Ui,
    ) {
        let Some(name) = name.filter(|_| self.0 == SKETCH) else { return };
        let rect = crate::ux::text(paint, name.left_top() - egui::vec2(0.0, 20.0), SKETCH_CAPTION, crate::ux::types::SMALL, d.p.text, None);
        if let Ok(id) = d.store.uuid(line.line) {
            crate::widgets::record_visible(ui, registry, &format!("workspace.canvas.sketch-caption.{id}"), "label", rect);
        }
    }
}

thread_local! {
    static OTHER_ASKED: std::cell::RefCell<std::collections::BTreeSet<&'static str>> =
        const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

fn other_asked(method: &'static str) {
    eprintln!("OTHERPROBE {} {method}", std::thread::current().name().unwrap_or("?"));
    OTHER_ASKED.with_borrow_mut(|asked| asked.insert(method));
}

fn other_asked_so_far() -> std::collections::BTreeSet<&'static str> {
    OTHER_ASKED.with_borrow(Clone::clone)
}

const EVERY_KIND_ASKS: &[&str] = &[
    "card_extras",
    "description",
    "draw_card",
    "draw_links",
    "group_word",
    "icon",
    "line_caption",
    "line_ends",
    "menu_rows",
    "new_owner_in",
    "opens_on_double_click",
    "owner_of",
    "owners",
    "popover_takes_keys",
    "sketch",
    "word",
];

fn only_what_every_kind_is_asked() {
    let wrong: Vec<&str> = other_asked_so_far().into_iter().filter(|m| !EVERY_KIND_ASKS.contains(m)).collect();
    assert!(wrong.is_empty(), "the other kind was asked what only the open diagram's kind is asked: {wrong:?}");
}

const OTHER_KIND: &str = "test.other";

const OTHER_OWN: &str = "Other's own";

const OTHER_POPOVER: &str = "other.kinds";

static OTHER_TOOLS: &[archforge_shell_api::kinds::KindTool] = &[
    archforge_shell_api::kinds::KindTool {
        key: "other-box",
        icon: &crate::ux::icons::CUBE,
        hint: "Other box",
        use_: crate::kinds::ToolUse::Place,
        chevron: Some((OTHER_POPOVER, "Other kinds")),
        also: &[],
        wide: true,
    },
    archforge_shell_api::kinds::KindTool {
        key: "other-line",
        icon: &crate::ux::icons::LINK,
        hint: "Other line",
        use_: crate::kinds::ToolUse::Connect,
        chevron: None,
        also: &[],
        wide: false,
    },
];

static OTHER_ROWS: &[&[crate::kinds::ModelRow]] =
    &[&[crate::kinds::ModelRow { key: "model.other-box", word: || "Other box".into(), tool: crate::canvas::Tool::Place("other-box"), choice: None }]];

struct OtherKind;

impl crate::kinds::DiagramKind for OtherKind {
    fn kind(&self) -> &'static str {
        OTHER_KIND
    }
    fn tools(&self) -> &'static [archforge_shell_api::kinds::KindTool] {
        other_asked("tools");
        OTHER_TOOLS
    }
    fn menu_rows(&self) -> &'static [&'static [crate::kinds::ModelRow]] {
        other_asked("menu_rows");
        OTHER_ROWS
    }
    fn word(&self) -> String {
        other_asked("word");
        "Other".into()
    }
    fn group_word(&self) -> String {
        other_asked("group_word");
        "Others".into()
    }
    fn description(&self) -> String {
        other_asked("description");
        "A diagram of others".into()
    }
    fn new_word(&self) -> String {
        other_asked("new_word");
        "New other".into()
    }
    fn sketch(&self, paint: &egui::Painter, p: &crate::ux::Palette, r: egui::Rect) {
        other_asked("sketch");
        crate::ux::text(paint, r.min, "Other", crate::ux::types::SMALL, p.text, None);
    }
    fn icon(&self) -> &'static crate::ux::Icon {
        other_asked("icon");
        &crate::ux::icons::CUBE
    }
    fn owner_word(&self) -> String {
        other_asked("owner_word");
        "Other owner".into()
    }
    fn new_owner(&self) -> String {
        other_asked("new_owner");
        "New other owner".into()
    }
    fn new_owner_in(&self, _: &archforge_mof::Store) -> String {
        other_asked("new_owner_in");
        "New other owner here".into()
    }
    fn owners(&self, _: &archforge_mof::Store) -> Vec<archforge_mof::Obj> {
        other_asked("owners");
        Vec::new()
    }
    fn owner_of(&self, store: &archforge_mof::Store, selected: archforge_mof::Obj) -> Option<archforge_mof::Obj> {
        other_asked("owner_of");
        (archforge_core::name_of(store, selected) == OTHER_OWN).then_some(selected)
    }
    fn add_owner(&self, _: &mut crate::cx::Ctx, _: &str) -> Result<String, String> {
        other_asked("add_owner");
        Err("the other makes no owner".into())
    }
    fn status_marks(&self) -> Option<String> {
        other_asked("status_marks");
        Some("Other marks".into())
    }
    fn tool_face(
        &self,
        _: &crate::cx::CtxRef,
        paint: &egui::Painter,
        p: &crate::ux::Palette,
        _: &str,
        b: egui::Rect,
        _: crate::ux::Colour,
        _: bool,
    ) -> bool {
        other_asked("tool_face");
        crate::ux::text(paint, b.min, "O", crate::ux::types::SMALL, p.text, None);
        true
    }
    fn tool_hint(&self, _: &crate::cx::CtxRef, _: &str) -> Option<String> {
        other_asked("tool_hint");
        Some("Other tool".into())
    }
    fn popover(&self, _: &mut crate::cx::Ctx, _: &egui::Ui, _: &crate::ux::Palette, _: egui::Rect, _: egui::Rect, key: &str) {
        other_asked("popover");
        sketch_call(format!("other: popover {key}"));
    }
    fn takes_part(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> bool {
        other_asked("takes_part");
        false
    }
    fn line_start_problem(&self, _: &crate::cx::CtxRef, _: &archforge_mof::Store, _: &'static str, _: Option<archforge_mof::Obj>) -> Option<String> {
        other_asked("line_start_problem");
        Some("The other starts no line here".into())
    }
    fn place(&self, _: &mut crate::cx::Ctx, tool: &'static str, _: archforge_mof::Obj, _: f64, _: f64) {
        other_asked("place");
        sketch_call(format!("other: place {tool}"));
    }
    fn connect(&self, _: &mut crate::cx::Ctx, tool: &'static str, _: archforge_mof::Obj, _: archforge_mof::Uuid, _: archforge_mof::Uuid) {
        other_asked("connect");
        sketch_call(format!("other: connect {tool}"));
    }
    fn reuse(&self, _: &mut crate::cx::Ctx, _: archforge_shell_api::relationship_reuse::Chooser, _: archforge_mof::Uuid) {
        other_asked("reuse");
        sketch_call("other: reuse".to_string());
    }
    fn connect_to_new(&self, _: &mut crate::cx::Ctx, tool: &'static str, _: archforge_mof::Obj, _: archforge_mof::Uuid, _: f64, _: f64) {
        other_asked("connect_to_new");
        sketch_call(format!("other: connect to new {tool}"));
    }
    fn deletes(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> bool {
        other_asked("deletes");
        false
    }
    fn renames_in_place(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> bool {
        other_asked("renames_in_place");
        true
    }
    fn rename(&self, _: &mut crate::cx::Ctx, _: archforge_mof::Uuid, name: &str) -> Result<(), String> {
        other_asked("rename");
        sketch_call(format!("other: rename {name}"));
        Ok(())
    }
    fn opens_on_double_click(&self, store: &archforge_mof::Store, element: archforge_mof::Obj) -> bool {
        other_asked("opens_on_double_click");
        archforge_core::name_of(store, element) == OTHER_OWN
    }
    fn name_field(
        &self,
        _: &egui::Painter,
        _: &archforge_mof::Store,
        _: archforge_mof::Obj,
        rect: egui::Rect,
        _: &str,
        z: f32,
    ) -> Option<(egui::Rect, crate::ux::Type)> {
        other_asked("name_field");
        Some((egui::Rect::from_min_size(rect.left_bottom(), egui::vec2(rect.width(), 12.0 * z)), crate::ux::types::CAPTION.scaled(z)))
    }
    fn open(&self, _: &mut crate::cx::Ctx, _: archforge_mof::Uuid, row: Option<usize>) {
        other_asked("open");
        sketch_call(format!("other: open {row:?}"));
    }
    fn reconnects(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<String> {
        other_asked("reconnects");
        Some("Other ends".into())
    }
    fn reconnect(&self, _: &mut crate::cx::Ctx, _: archforge_mof::Uuid, source: bool, _: archforge_mof::Uuid, _: archforge_engine::Revision) {
        other_asked("reconnect");
        sketch_call(format!("other: reconnect {source}"));
    }
    fn drop(&self, _: &mut crate::cx::Ctx, _: archforge_mof::Obj, _: archforge_mof::Uuid, _: (f64, f64)) {
        other_asked("drop");
        sketch_call("other: drop".into());
    }
    fn adorner(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<(&'static str, &'static str)> {
        other_asked("adorner");
        Some(("other.adorn", "Other adornment"))
    }
    fn open_second(&self, _: &mut crate::cx::Ctx, _: archforge_mof::Uuid) {
        other_asked("open_second");
        sketch_call("other: open second".into());
    }
    fn card_controls(&self, _: &mut crate::cx::Ctx, _: &egui::Ui, _: &crate::ux::Palette, _: egui::Rect, _: egui::Rect, _: archforge_mof::Uuid) {
        other_asked("card_controls");
        sketch_call("other: card controls".into());
    }
    fn menu(&self, _: &archforge_mof::Store, _: archforge_mof::Obj, _: bool) -> Option<Vec<crate::kinds::MenuRow>> {
        other_asked("menu");
        Some(vec![crate::kinds::MenuRow {
            key: "other-row",
            label: "Other row",
            keys: "",
            live: true,
            first: true,
            run: |_, _| sketch_call("other: menu".into()),
        }])
    }
    fn pointer(&self, _: &crate::cx::CtxRef, _: &crate::kinds::Press<'_>) -> Option<archforge_shell_api::editing::Action> {
        other_asked("pointer");
        Some(archforge_shell_api::editing::Action::Nothing)
    }
    fn secondary_click(&self, _: &crate::cx::CtxRef, _: &crate::kinds::Press<'_>) -> Option<archforge_shell_api::editing::Action> {
        other_asked("secondary_click");
        Some(archforge_shell_api::editing::Action::Nothing)
    }
    fn keys(&self, _: &mut crate::cx::Ctx, _: &egui::Ui, _: archforge_mof::Obj) -> bool {
        other_asked("keys");
        true
    }
    fn popover_takes_keys(&self, key: &str) -> bool {
        other_asked("popover_takes_keys");
        key == OTHER_POPOVER
    }
    fn also_selects(&self, _: &archforge_mof::Store, lines: &[archforge_mof::Obj]) -> Vec<archforge_mof::Obj> {
        other_asked("also_selects");
        lines.to_vec()
    }
    fn before_draw(&self, _: &mut crate::cx::Ctx, _: &egui::Ui, _: egui::Rect, _: archforge_mof::Obj) {
        other_asked("before_draw");
    }
    fn after_draw(
        &self,
        _: &mut crate::cx::Ctx,
        _: &egui::Ui,
        _: &crate::ux::Palette,
        _: egui::Rect,
        _: archforge_mof::Obj,
        _: Option<egui::Rect>,
    ) -> f32 {
        other_asked("after_draw");
        24.0
    }
    fn line_start(&self, _: &crate::canvas::Drawing<'_>, _: archforge_mof::Obj, tip: egui::Pos2, _: egui::Pos2) -> Option<egui::Pos2> {
        other_asked("line_start");
        Some(tip)
    }
    fn line_ends(
        &self,
        _: &egui::Painter,
        d: &crate::canvas::Drawing<'_>,
        line: &crate::canvas::LineEnds<'_>,
        points: &mut [egui::Pos2],
        registry: &mut crate::widgets::Registry,
        ui: &egui::Ui,
    ) -> Vec<egui::Shape> {
        other_asked("line_ends");
        if archforge_core::name_of(d.store, line.element) != OTHER_OWN {
            return Vec::new();
        }
        let (Some(start), Ok(id)) = (points.first().copied(), d.store.uuid(line.line)) else { return Vec::new() };
        crate::widgets::record_visible(
            ui,
            registry,
            &format!("workspace.canvas.other-end.{id}"),
            "label",
            egui::Rect::from_center_size(start, egui::Vec2::splat(6.0)),
        );
        Vec::new()
    }
    fn line_extras(
        &self,
        _: &egui::Painter,
        _: &crate::canvas::Drawing<'_>,
        line: &crate::canvas::LineDrawn<'_>,
        _: &mut crate::widgets::Registry,
        _: &egui::Ui,
    ) -> Option<egui::Rect> {
        other_asked("line_extras");
        line.points.first().map(|at| egui::Rect::from_min_size(*at, egui::vec2(20.0, 10.0)))
    }
    fn line_caption(
        &self,
        _: &egui::Painter,
        d: &crate::canvas::Drawing<'_>,
        line: &crate::canvas::LineDrawn<'_>,
        name: Option<egui::Rect>,
        registry: &mut crate::widgets::Registry,
        ui: &egui::Ui,
    ) {
        other_asked("line_caption");
        if archforge_core::name_of(d.store, line.element) != OTHER_OWN {
            return;
        }
        if let (Some(name), Ok(id)) = (name, d.store.uuid(line.line)) {
            crate::widgets::record_visible(ui, registry, &format!("workspace.canvas.other-caption.{id}"), "label", name);
        }
    }
    fn draw_links(&self, _: &egui::Painter, d: &crate::canvas::Drawing<'_>, registry: &mut crate::widgets::Registry, ui: &egui::Ui) {
        other_asked("draw_links");
        let Some((n, _)) = d.boxes().next() else { return };
        let at = d.node_rect(n).left_top();
        crate::widgets::record_visible(
            ui,
            registry,
            &format!("workspace.canvas.other-links.{OTHER_KIND}"),
            "label",
            egui::Rect::from_min_size(at, egui::Vec2::ZERO),
        );
    }
    fn draw_extras(
        &self,
        _: &egui::Painter,
        _: &crate::canvas::Drawing<'_>,
        _: &mut crate::widgets::Registry,
        _: &egui::Ui,
    ) -> Vec<archforge_shell_api::kinds::ExtraLabel> {
        other_asked("draw_extras");
        vec![archforge_shell_api::kinds::ExtraLabel {
            element: archforge_mof::Uuid([0xee; 16]),
            rect: egui::Rect::NOTHING,
            node: None,
            hover: "Other extra".into(),
        }]
    }
    fn draw_card(
        &self,
        _: &egui::Painter,
        d: &crate::canvas::Drawing<'_>,
        card: &crate::canvas::CardDrawn<'_>,
        registry: &mut crate::widgets::Registry,
        ui: &egui::Ui,
    ) -> bool {
        other_asked("draw_card");
        if ![OTHER_OWN, SKETCH_DRAWN].contains(&archforge_core::name_of(d.store, card.element).as_str()) {
            return false;
        }
        if let Ok(id) = d.store.uuid(card.node) {
            crate::widgets::record_visible(ui, registry, &format!("workspace.canvas.node.{id}.other-card"), "label", card.rect);
        }
        true
    }
    fn card_extras(
        &self,
        _: &egui::Painter,
        d: &crate::canvas::Drawing<'_>,
        card: &crate::canvas::CardDrawn<'_>,
        registry: &mut crate::widgets::Registry,
        ui: &egui::Ui,
    ) {
        other_asked("card_extras");
        if archforge_core::name_of(d.store, card.element) != OTHER_OWN {
            return;
        }
        if let Ok(id) = d.store.uuid(card.node) {
            crate::widgets::record_visible(ui, registry, &format!("workspace.canvas.other-over.{id}"), "label", card.rect);
        }
    }
    fn place_label(&self, _: &mut crate::cx::Ctx, _: archforge_mof::Obj, _: archforge_mof::Uuid, _: f64, _: f64) {
        other_asked("place_label");
        sketch_call("other: place label".into());
    }
    fn hint_bar(&self, _: &mut crate::cx::Ctx, ui: &egui::Ui, p: &crate::ux::Palette, r: egui::Rect, _: f32) {
        other_asked("hint_bar");
        crate::ux::text(ui.painter(), r.left_bottom() - egui::vec2(-8.0, 24.0), "Other hint", crate::ux::types::SMALL, p.text, None);
    }
    fn live_line(
        &self,
        _: &crate::cx::CtxRef,
        _: &egui::Painter,
        _: &crate::ux::Palette,
        _: crate::canvas::View,
        _: archforge_mof::Uuid,
        _: egui::Pos2,
        _: Option<egui::Rect>,
    ) {
        other_asked("live_line");
    }
}

const SKETCH_DRAWN: &str = "Drawn by the sketch";
const SKETCH_WORD: &str = "Sketched";
const SKETCH_PART_SAYS: &str = "The sketch's part";
const SKETCH_LABEL_SAYS: &str = "The sketch's label, whole";
const SKETCH_OVER: &str = "Over the card";
const SKETCH_CAPTION: &str = "Over the name";
const SKETCH_LINKS: &str = "Among the links";
const SKETCH_OPENS: &str = "Opened whole";
const SKETCH_END_SHIFT: f32 = 30.0;

fn sketch_part(rect: egui::Rect, z: f32) -> egui::Rect {
    egui::Rect::from_min_size(rect.left_top() - egui::vec2(0.0, 24.0) * z, egui::vec2(90.0, 24.0) * z)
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

#[test]
fn the_element_menu_builds_from_the_kinds_answer() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _d, a, b, _e) = sketch_harness();
        h.state_mut().state.theme = theme;
        h.run();
        SKETCH_CALLS.with_borrow_mut(Vec::clear);
        let (party, customer) = (rect_of(&h, &format!("workspace.canvas.node.{a}")), rect_of(&h, &format!("workspace.canvas.node.{b}")));
        right_click(&mut h, customer.center());
        assert!(h.state().canvas.menu.is_none(), "{theme:?}: Customer takes no menu");
        right_click(&mut h, party.center());
        assert!(h.state().canvas.menu.is_some(), "{theme:?}: Party's menu opened");
        let drawn = menu_drawn(&h);
        let expected = [("sketch-first", 0.0), ("open", 1.0), ("sketch-own", 0.0), ("generate", 0.0), ("remove", 1.0), ("delete", 0.0)];
        assert_eq!(drawn, expected.map(|(k, g)| (k.to_string(), g)), "{theme:?}");
        let texts = painted(&h);
        assert!(["Sketch first", "F", "Sketch own", "Alt S"].iter().all(|t| texts.iter().any(|p| p == t)), "{theme:?}: {texts:?}");
        let at = rect_of(&h, "workspace.canvas.menu.sketch-first").center();
        click(&mut h, at);
        assert!(h.state().canvas.menu.is_none() && sketch_calls().is_empty(), "{theme:?}: a row that is off runs nothing");
        right_click(&mut h, party.center());
        let at = rect_of(&h, "workspace.canvas.menu.sketch-own").center();
        click(&mut h, at);
        assert!(h.state().canvas.menu.is_none(), "{theme:?}: the menu closed");
        assert_eq!(sketch_calls(), ["menu own Party"], "{theme:?}");
    }
}

static SKETCH_KINDS: &[&dyn crate::kinds::DiagramKind] = &[&OtherKind, &SketchKind(SKETCH)];

#[test]
fn a_second_kinds_toolbar_shows_its_own_tools_and_its_place_connect_and_rename_hooks_run() {
    let (mut h, _d, a, b, _e) = sketch_harness();
    SKETCH_CALLS.with_borrow_mut(Vec::clear);
    h.state_mut().canvas.tool = crate::canvas::Tool::Place("other-box");
    h.run();
    assert_eq!(h.state().canvas.tool, crate::canvas::Tool::Select);
    let found = ids(&h);
    for shared in ["select", "pan", "class", "inherit", "note", "link", "key-status", "grid", "arrange"] {
        assert!(found.iter().any(|i| *i == format!("workspace.tools.{shared}")), "{shared} is on the toolbar: {found:?}");
    }
    for other in ["other-box", "other-line", OTHER_POPOVER] {
        assert!(!found.iter().any(|i| i.contains(other)), "the other kind's {other} is not on the toolbar: {found:?}");
    }
    assert_eq!(crate::model_menu::sections(h.state()), [vec!["model.sketch-class"], vec!["model.sketch-inherit"], vec!["model.note", "model.link"]]);
    assert!(crate::model_menu::available(h.state(), "model.sketch-class"), "the sketch's row arms its tool");
    assert!(!crate::model_menu::available(h.state(), "model.other-box"), "the other kind's row does not, on the sketch's diagram");
    let left = |key: &str| rect_of(&h, &format!("workspace.tools.{key}")).left();
    let xs: Vec<f32> = ["select", "pan", "class", "inherit", "note", "link", "key-status", "grid", "arrange"].iter().map(|k| left(k)).collect();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    let at = rect_of(&h, "workspace.tools.class").center();
    click(&mut h, at);
    assert_eq!(h.state().canvas.tool, crate::canvas::Tool::Place("class"));
    let canvas = rect_of(&h, "workspace.canvas");
    click(&mut h, canvas.left_top() + egui::vec2(40.0, 40.0));
    let at = rect_of(&h, "workspace.tools.inherit").center();
    click(&mut h, at);
    assert_eq!(h.state().canvas.tool, crate::canvas::Tool::Connect("inherit"));
    let (party, customer) = (rect_of(&h, &format!("workspace.canvas.node.{a}")), rect_of(&h, &format!("workspace.canvas.node.{b}")));
    drag(&mut h, customer.center(), party.center());
    let at = rect_of(&h, "workspace.tools.inherit").center();
    click(&mut h, at);
    drag(&mut h, customer.center(), egui::pos2(customer.center().x, canvas.bottom() - 120.0));
    for _ in 0..45 {
        h.step();
    }
    double_click(&mut h, party.left_top() + egui::vec2(60.0, 30.0));
    assert!(h.state().canvas.rename.as_ref().is_some_and(|r| r.text == "Party"), "{:?}", h.state().canvas.rename);
    h.state_mut().canvas.rename.as_mut().unwrap().text = "Person".into();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(h.state().canvas.rename.is_none());
    for _ in 0..45 {
        h.step();
    }
    double_click(&mut h, party.left_top() + egui::vec2(100.0, 77.0 + 6.0));
    assert_eq!(sketch_calls(), ["place class", "connect inherit Customer Party", "connect to new inherit", "rename Person", "open Some(0)"]);
}

#[test]
fn a_model_invalid_as_stored_shows_its_banner_with_findings_that_go_to_their_elements() {
    use crate::invalid_model::BANNER;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ..) = sketch_harness();
        h.state_mut().state.theme = theme;
        let class = |h: &Harness<'static, Shell>, name: &str| {
            let st = h.state().session.as_ref().unwrap().doc();
            let o = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::CLASS) && archforge_core::name_of(st, *o) == name);
            st.uuid(o.unwrap()).unwrap()
        };
        let rename = |h: &mut Harness<'static, Shell>, id: archforge_mof::Uuid, name: &str| {
            let p = serde_json::json!({ "class": id.to_string(), "name": name });
            h.state_mut().session.as_mut().unwrap().execute("sketch.class.rename", &p).unwrap();
            h.run();
        };
        let selected = |h: &Harness<'static, Shell>| {
            let s = h.state().session.as_ref().unwrap();
            s.view().selection.iter().filter_map(|o| s.doc().uuid(*o).ok()).collect::<Vec<_>>()
        };
        let customer = class(&h, "Customer");
        rename(&mut h, customer, "Broken Customer");
        SKETCH_INVALID_ASKED.with(|n| n.set(0));
        h.run();
        assert!(!ids(&h).iter().any(|i| i == BANNER), "{theme:?}: a session not marked shows no banner");
        assert_eq!(SKETCH_INVALID_ASKED.with(std::cell::Cell::get), 0, "{theme:?}: nor asks");
        let why = archforge_engine::InvalidStoredModel { violations: Box::default(), total: 1 };
        h.state_mut().session.as_mut().unwrap().mark_invalid(archforge_engine::Reason::InvalidStoredModel(Box::new(why)));
        h.run();
        h.run();
        assert_eq!(SKETCH_INVALID_ASKED.with(std::cell::Cell::get), 1, "{theme:?}: asked once for the revision");
        assert!(ids(&h).iter().any(|i| i == BANNER), "{theme:?}: {:?}", ids(&h));
        assert!(painted_has(&h, "Invalid model · A broken class found. Authored contents remain available."), "{theme:?}: {:?}", painted(&h));
        assert!(painted_has(&h, "Broken Customer breaks a stored rule."), "{theme:?}");
        assert!(!painted(&h).iter().any(|t| t.starts_with("… and")), "{theme:?}: one finding, none more");
        let at = rect_of(&h, "workspace.invalid-model.finding.0").center();
        click(&mut h, at);
        assert_eq!(selected(&h), [customer], "{theme:?}: the click goes to the class");
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
        h.run();
        let mut tabs = 0;
        while focused(&h).as_deref() != Some("workspace.invalid-model.finding.0") && tabs < 80 {
            key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
            tabs += 1;
        }
        assert_eq!(focused(&h).as_deref(), Some("workspace.invalid-model.finding.0"), "{theme:?}: Tab reaches the finding");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        h.run();
        assert_eq!(selected(&h), [customer], "{theme:?}: Enter goes to the class");
        let party = class(&h, "Party");
        rename(&mut h, party, "Broken Party");
        let pkg = {
            let st = h.state().session.as_ref().unwrap().doc();
            let o = st.by_uuid(customer).unwrap();
            st.uuid(st.container(o).unwrap().unwrap().0).unwrap()
        };
        for name in ["Broken A", "Broken B"] {
            let p = serde_json::json!({ "package": pkg.to_string(), "name": name });
            h.state_mut().session.as_mut().unwrap().execute("sketch.class.add", &p).unwrap();
        }
        h.run();
        for n in 0..3 {
            assert!(ids(&h).iter().any(|i| *i == format!("workspace.invalid-model.finding.{n}")), "{theme:?}: finding {n}");
        }
        assert!(!ids(&h).iter().any(|i| i == "workspace.invalid-model.finding.3"), "{theme:?}: three listed");
        assert!(painted_has(&h, "… and 1 more finding"), "{theme:?}: {:?}", painted(&h));
        let asked = SKETCH_INVALID_ASKED.with(std::cell::Cell::get);
        crate::i18n::set_language("de");
        h.state_mut().state.language = "de".into();
        h.run();
        assert_eq!(SKETCH_INVALID_ASKED.with(std::cell::Cell::get), asked + 1, "{theme:?}: asked again in the language chosen");
        assert!(painted_has(&h, "Ungültiges Modell · A broken class found. Die erstellten Inhalte bleiben verfügbar."), "{:?}", painted(&h));
        assert!(painted_has(&h, "… und 1 weiterer Befund"), "{:?}", painted(&h));
        crate::i18n::set_language("en");
        h.state_mut().state.language = "en".into();
        h.run();
        for name in ["Broken A", "Broken B", "Broken Party"] {
            let id = class(&h, name);
            rename(&mut h, id, &name.replace("Broken ", "Mended "));
        }
        assert!(painted_has(&h, "Broken Customer breaks a stored rule.") && ids(&h).iter().any(|i| i == BANNER), "{theme:?}: one left");
        assert!(!ids(&h).iter().any(|i| i == "workspace.invalid-model.finding.1"), "{theme:?}: the mended leave the list");
        rename(&mut h, customer, "Customer");
        assert!(!ids(&h).iter().any(|i| i.starts_with("workspace.invalid-model.")), "{theme:?}: the banner goes with the last");
    }
}

#[test]
fn the_canvas_keys_on_the_selection_are_asked_of_every_notation() {
    let (mut h, ..) = sketch_harness();
    SKETCH_CALLS.with_borrow_mut(Vec::clear);
    let held = {
        let s = h.state_mut().session.as_mut().unwrap();
        let pkg = s.doc().alive().find(|o| s.doc().class_of(*o).ok() == Some(archforge_mof::toy::PACKAGE)).unwrap();
        let pkg = s.doc().uuid(pkg).unwrap().to_string();
        let held = s.execute("sketch.class.add", &serde_json::json!({ "package": pkg, "name": SKETCH_HELD })).unwrap().value["id"]
            .as_str()
            .unwrap()
            .to_string();
        s.execute("view.select", &serde_json::json!({ "ids": [held] })).unwrap();
        held
    };
    h.run();
    let at = rect_of(&h, "workspace.canvas").center();
    h.event(egui::Event::PointerMoved(at));
    h.state_mut().canvas.focused = true;
    key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
    key(&mut h, egui::Key::K, egui::Modifiers::NONE);
    assert_eq!(sketch_calls(), ["sketch delete false", "sketch key"]);
    let alive = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        st.by_uuid(archforge_mof::Uuid::parse(&held).unwrap()).is_some_and(|o| st.is_alive(o))
    };
    assert!(alive(&h), "the sketch removed nothing");
}

#[test]
fn the_new_diagram_dialog_asks_the_kind_it_is_on() {
    let (mut h, ..) = sketch_harness();
    let own = {
        let s = h.state_mut().session.as_mut().unwrap();
        let pkg = s.doc().alive().find(|o| s.doc().class_of(*o).ok() == Some(archforge_mof::toy::PACKAGE)).unwrap();
        let pkg = s.doc().uuid(pkg).unwrap().to_string();
        s.execute("sketch.class.add", &serde_json::json!({ "package": pkg, "name": OTHER_OWN })).unwrap().value["id"].as_str().unwrap().to_string()
    };
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [own] })).unwrap();
    h.run();
    crate::diagrams::open_new_of(h.state_mut(), Some(SKETCH_KINDS[1]));
    h.run();
    assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.kind), Some(SKETCH), "the sketch's group keeps the sketch");
    let texts = painted(&h);
    assert!(texts.iter().any(|t| t == "New sketch") && texts.iter().any(|t| t == "Rough sketch"), "the sketch's types: {texts:?}");
    assert!(!texts.iter().any(|t| t.contains("other")), "none of the other kind's: {texts:?}");
    click_id(&mut h, "workspace.new-diagram.continue");
    let texts = painted(&h);
    assert!(texts.iter().any(|t| t == "New rough sketch") && texts.iter().any(|t| t == "Package"), "the sketch's words: {texts:?}");
    assert!(!texts.iter().any(|t| t.contains("other")), "none of the other kind's: {texts:?}");
    h.state_mut().diagrams.new = None;
    h.state_mut().kinds = SKETCH_THEN_OTHER;
    crate::diagrams::open_new(h.state_mut());
    h.run();
    let new = h.state().diagrams.new.as_ref().map(|n| (n.kind, n.of.element()));
    assert_eq!(new, Some((OTHER_KIND, archforge_mof::Uuid::parse(&own))), "with no kind chosen, the kind that is of it, of it");
}

static SKETCH_THEN_OTHER: &[&dyn crate::kinds::DiagramKind] = &[&SketchKind(SKETCH), &OtherKind];

#[test]
fn each_kinds_group_has_its_own_icon() {
    let (mut h, ..) = sketch_harness();
    h.state_mut().state.explorer = crate::state::Explorer::Diagrams;
    h.run();
    let sizes = |shapes: &[egui::epaint::ClippedShape], area: egui::Rect| {
        let mut sizes: Vec<(i32, i32)> = shapes
            .iter()
            .map(|c| c.shape.visual_bounding_rect())
            .filter(|b| b.is_positive() && area.contains_rect(*b))
            .map(|b| ((b.width() * 4.0) as i32, (b.height() * 4.0) as i32))
            .collect();
        sizes.sort_unstable();
        sizes
    };
    let drawn = |h: &Harness<'static, Shell>, kind: &str| {
        let row = rect_of(h, &format!("workspace.diagrams.group.{kind}"));
        sizes(&h.output().shapes, egui::Rect::from_x_y_ranges(row.left() + 18.0..=row.left() + 44.0, row.y_range()))
    };
    let alone = |icon: &'static crate::ux::Icon| {
        let mut h = Harness::new_ui(move |ui| crate::ux::icon_mid(ui.painter(), egui::pos2(100.0, 100.0), icon, crate::ux::palette(false).text));
        h.run();
        sizes(&h.output().shapes, egui::Rect::from_center_size(egui::pos2(100.0, 100.0), egui::Vec2::splat(40.0)))
    };
    for kind in SKETCH_KINDS {
        assert_eq!(drawn(&h, kind.kind()), alone(kind.icon()), "{}'s group draws its own icon", kind.kind());
    }
    assert_ne!(alone(&crate::ux::icons::TABLE), alone(&crate::ux::icons::CUBE), "the two kinds' icons are told apart");
    assert_ne!(alone(&crate::ux::icons::TABLE), alone(&crate::ux::icons::FOLDER), "and from the folder");
    assert_ne!(alone(&crate::ux::icons::CUBE), alone(&crate::ux::icons::FOLDER), "both");
}

fn defaulted(theme: ThemeKind, foreign: bool) -> (Harness<'static, Shell>, [archforge_mof::Uuid; 4]) {
    use archforge_diagram::default_diagram_binding::{DEFAULT_DIAGRAM, OWNER_ELEMENT};
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let s = h.state_mut().session.as_mut().unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string();
    let (sales, other) =
        (run("sketch.package.add", serde_json::json!({ "name": "sales" })), run("sketch.package.add", serde_json::json!({ "name": "other" })));
    let mut sketch = |of: &str, name: &str| run("diagram.add", serde_json::json!({ "kind": SKETCH, "element": of, "name": name }));
    let made = [sketch(&sales, "Sales"), sketch(&sales, "Sales details"), sketch(&sales, "Sales notes"), sketch(&other, "Elsewhere")];
    let made = made.map(|d| archforge_mof::Uuid::parse(&d).unwrap());
    let (tables, junctions) = NOTATIONS.storage();
    let mut st = NOTATIONS.store(Box::new(|| archforge_mof::Uuid::v7(1_761_670_800_000, [0xee; 10]))).unwrap();
    archforge_mof::rows::restore(&mut st, &archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap(), &tables, &junctions).unwrap();
    let at = |st: &archforge_mof::Store, id: &str| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
    let (first, owner) = (st.by_uuid(made[0]).unwrap(), at(&st, if foreign { &other } else { &sales }));
    let home = st.container(first).unwrap().unwrap();
    let binding = st.create(archforge_diagram::DEFAULT_DIAGRAM_BINDING).unwrap();
    st.set(binding, OWNER_ELEMENT, archforge_mof::Value::Ref(owner)).unwrap();
    st.set(binding, DEFAULT_DIAGRAM, archforge_mof::Value::Ref(first)).unwrap();
    st.push(home.0, home.1, archforge_mof::Value::Ref(binding)).unwrap();
    let rows = archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap();
    let n = std::sync::atomic::AtomicU64::new(1 << 32);
    let ids = Box::new(move || {
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_be_bytes());
        archforge_mof::Uuid::v7(1_761_670_800_000, r)
    });
    h.state_mut().session = Some(NOTATIONS.session_from_rows(&rows, ids).unwrap());
    h.state_mut().state.show_explorer(crate::state::Explorer::Diagrams);
    h.run();
    (h, made)
}

fn written(h: &Harness<'static, Shell>) -> (u64, Option<String>, bool) {
    let s = h.state().session.as_ref().unwrap();
    (s.revision(), s.undo_label().map(str::to_string), s.is_dirty())
}

fn delete_default(part: &str) -> String {
    format!("workspace.diagrams.delete.default.{part}")
}

#[test]
fn delete_on_a_default_opens_the_dialog_and_closing_it_writes_nothing() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, ..]) = defaulted(theme, false);
        let row = |d: archforge_mof::Uuid| crate::widgets::egui_id(&format!("workspace.diagrams.row.{d}"));
        let before = written(&h);
        let open = |h: &Harness<'static, Shell>| h.state().diagrams.delete.as_ref().map(|d| d.diagram);
        h.ctx.memory_mut(|m| m.request_focus(row(sales)));
        h.run();
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        assert_eq!(open(&h), Some(sales), "{theme:?}");
        let found = ids(&h);
        for part in ["replacement", "reason", "cancel", "confirm"] {
            assert!(found.contains(&delete_default(part)), "{theme:?}: {part} in {found:?}");
        }
        for text in ["Delete Sales?", "This is the default diagram of sales.", "Choose a diagram"] {
            assert_eq!(painted_times(&h, text), 1, "{theme:?}: {text} in {:?}", painted(&h));
        }
        let all = painted(&h).concat();
        assert!(all.contains("sales and its model elements stay") && all.contains("Undo restores Sales"), "{theme:?}: {all}");
        assert_eq!(
            h.ctx.memory(|m| m.focused()),
            Some(crate::widgets::egui_id(&delete_default("replacement"))),
            "{theme:?}: the choice has the keyboard"
        );
        h.ctx.memory_mut(|m| m.request_focus(row(details)));
        h.run();
        for k in [egui::Key::Delete, egui::Key::Backspace] {
            key(&mut h, k, egui::Modifiers::NONE);
        }
        assert!(!crate::actions::free(h.state()) && !crate::version_chip::available(h.state()), "{theme:?}");
        assert_eq!((open(&h), written(&h)), (Some(sales), before.clone()), "{theme:?}: Sales details is not deleted behind it");
        let cancel = rect_of(&h, &delete_default("cancel")).center();
        click(&mut h, cancel);
        assert_eq!((open(&h), written(&h)), (None, before.clone()), "{theme:?}");
        assert_eq!(h.ctx.memory(|m| m.focused()), Some(row(sales)), "{theme:?}");
        let at = rect_of(&h, &format!("workspace.diagrams.row.{sales}")).center();
        right_click(&mut h, at);
        let item = rect_of(&h, "workspace.diagrams.contextMenu.delete").center();
        click(&mut h, item);
        assert_eq!(open(&h), Some(sales), "{theme:?}: the menu's Delete diagram opens it too");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!((open(&h), written(&h)), (None, before.clone()), "{theme:?}");
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        let card = rect_of(&h, &delete_default("reason")).right_center() + egui::vec2(12.0, 0.0);
        click(&mut h, card);
        assert_eq!(open(&h), Some(sales), "{theme:?}");
        click(&mut h, egui::pos2(8.0, 990.0));
        assert_eq!((open(&h), written(&h)), (None, before.clone()), "{theme:?}");
    }
}

#[test]
fn the_dialog_offers_the_replacements_and_its_confirm_stays_off_with_its_reason() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, _, notes, _]) = defaulted(theme, false);
        let before = written(&h);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        let confirm = |h: &Harness<'static, Shell>| h.get_by_label("Replace default and delete diagram").accesskit_node().data().clone();
        let why = "Choose the diagram that takes its place.";
        assert_eq!(painted_times(&h, why), 1, "{theme:?}");
        assert!(confirm(&h).is_disabled() && confirm(&h).description() == Some(why), "{theme:?}");
        let at = rect_of(&h, &delete_default("confirm")).center();
        click(&mut h, at);
        assert_eq!(written(&h), before, "{theme:?}: nothing written");
        assert!(h.state().diagrams.delete.is_some(), "{theme:?}: still open");
        let counted = |h: &Harness<'static, Shell>| ["Sales", "Sales details", "Sales notes", "Elsewhere"].map(|t| painted_times(h, t));
        let [sales_n, details_n, notes_n, elsewhere_n] = counted(&h);
        let select = rect_of(&h, &delete_default("replacement")).center();
        click(&mut h, select);
        let offered: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with(&delete_default("replacement."))).collect();
        assert_eq!(offered, ["replacement.0", "replacement.1", "replacement.2"].map(delete_default), "{theme:?}");
        assert_eq!(counted(&h), [sales_n, details_n + 1, notes_n + 1, elsewhere_n], "{theme:?}: {:?}", painted(&h));
        assert_eq!(painted_times(&h, "Create empty replacement…"), 1, "{theme:?}: the last item");
        let item = rect_of(&h, &delete_default("replacement.1")).center();
        click(&mut h, item);
        assert_eq!(h.state().diagrams.delete.as_ref().and_then(|d| d.replacement), Some(notes), "{theme:?}");
        assert_eq!(painted_times(&h, "Sales notes"), notes_n + 1, "{theme:?}: the choice shows, beside its row in the tree");
        h.state_mut().session.as_mut().unwrap().execute("diagram.remove", &serde_json::json!({ "diagram": notes.to_string() })).unwrap();
        h.run();
        assert_eq!(h.state().diagrams.delete.as_ref().and_then(|d| d.replacement), None, "{theme:?}");
        assert!(confirm(&h).is_disabled(), "{theme:?}");
    }
}

#[test]
fn the_default_deletion_dialog_speaks_the_users_language() {
    let (mut h, [sales, ..]) = defaulted(ThemeKind::Light, false);
    h.state_mut().state.language = "de".into();
    crate::diagram_delete::open(h.state_mut(), sales);
    h.run();
    let texts = painted(&h);
    crate::i18n::set_language("en");
    for text in
        ["Sales löschen?", "Dies ist das Standarddiagramm von sales.", "Diagramm wählen", "Wählen Sie das Diagramm, das an seine Stelle tritt."]
    {
        assert!(texts.iter().any(|t| t == text), "{text} in {texts:?}");
    }
}

#[test]
fn a_default_of_another_elements_binding_stays_off() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, ..]) = defaulted(theme, true);
        let before = written(&h);
        h.ctx.memory_mut(|m| m.request_focus(crate::widgets::egui_id(&format!("workspace.diagrams.row.{sales}"))));
        h.run();
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        assert!(h.state().diagrams.delete.is_none(), "{theme:?}: no dialog");
        assert_eq!(written(&h), before, "{theme:?}");
        let why = h.state().diagrams.notice.clone().expect("the reason under the tree");
        assert!(why.contains("another element's"), "{theme:?}: {why}");
        let at = rect_of(&h, &format!("workspace.diagrams.row.{sales}")).center();
        right_click(&mut h, at);
        let item = rect_of(&h, "workspace.diagrams.contextMenu.delete").center();
        click(&mut h, item);
        let off = h.get_by_label("Delete diagram").accesskit_node().data().clone();
        assert!(off.is_disabled() && off.description().is_some_and(|d| d.contains("another element's")), "{theme:?}: {off:?}");
        assert!(h.state().diagrams.delete.is_none() && written(&h) == before, "{theme:?}");
    }
}

fn bound_defaults(h: &Harness<'static, Shell>) -> Vec<archforge_mof::Uuid> {
    let st = h.state().session.as_ref().unwrap().doc();
    let named = |b| st.get(b, archforge_diagram::default_diagram_binding::DEFAULT_DIAGRAM).ok()?.as_ref().and_then(|d| st.uuid(d).ok());
    archforge_diagram::defaults::bindings(st).into_iter().filter_map(named).collect()
}

fn choose_replacement(h: &mut Harness<'static, Shell>, index: usize) {
    let select = rect_of(h, &delete_default("replacement")).center();
    click(h, select);
    let item = rect_of(h, &delete_default(&format!("replacement.{index}"))).center();
    click(h, item);
}

#[test]
fn a_chosen_replacement_is_previewed_and_turns_confirm_on() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, ..]) = defaulted(theme, false);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        assert!(!ids(&h).contains(&delete_default("preview")), "{theme:?}: nothing chosen, nothing previewed");
        choose_replacement(&mut h, 0);
        let preview = "Sales details becomes the default diagram of sales. Sales will be deleted.";
        assert_eq!(painted_times(&h, preview), 1, "{theme:?}: {:?}", painted(&h));
        assert!(ids(&h).contains(&delete_default("preview")) && !ids(&h).contains(&delete_default("reason")), "{theme:?}");
        let name = "Replace default and delete diagram";
        let confirm = h.get_by_label(name).accesskit_node().data().clone();
        assert!(!confirm.is_disabled() && confirm.description() == Some(name), "{theme:?}: on, its tooltip no reason: {confirm:?}");
        choose_replacement(&mut h, 1);
        let preview = "Sales notes becomes the default diagram of sales. Sales will be deleted.";
        assert_eq!(painted_times(&h, preview), 1, "{theme:?}: it follows the choice");
        h.state_mut().state.language = "de".into();
        h.run();
        let texts = painted(&h);
        crate::i18n::set_language("en");
        h.state_mut().state.language = "en".into();
        let german = "Sales notes wird das Standarddiagramm von sales. Sales wird gelöscht.";
        assert!(texts.iter().any(|t| t == german), "{theme:?}: {texts:?}");
    }
}

#[test]
fn confirming_replaces_the_default_and_deletes_it_as_one_undo_step() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, ..]) = defaulted(theme, false);
        let before = written(&h);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_replacement(&mut h, 0);
        let at = rect_of(&h, &delete_default("confirm")).center();
        click(&mut h, at);
        let alive = |h: &Harness<'static, Shell>, d| {
            let st = h.state().session.as_ref().unwrap().doc();
            st.by_uuid(d).is_some_and(|o| st.is_alive(o))
        };
        assert!(h.state().diagrams.delete.is_none() && !alive(&h, sales), "{theme:?}: closed, Sales gone");
        assert_eq!(bound_defaults(&h), [details], "{theme:?}: the binding names Sales details");
        assert_eq!(h.state().canvas.toast.as_ref().map(|t| t.text.as_str()), Some("Sales deleted"), "{theme:?}");
        assert_eq!(written(&h).0, before.0 + 1, "{theme:?}: one step");
        let undo = rect_of(&h, "workspace.toast.undo").center();
        click(&mut h, undo);
        assert!(alive(&h, sales) && bound_defaults(&h) == [sales], "{theme:?}: Undo brings both back");
        assert_eq!(written(&h).1, before.1, "{theme:?}: nothing more to undo");
    }
}

fn quick_click(h: &mut Harness<'static, Shell>, at: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    h.input_mut().events.extend([egui::Event::PointerMoved(at), button(true), button(false)]);
    h.step();
    h.run();
}

#[test]
fn a_click_pressed_and_let_go_in_one_frame_confirms() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, ..]) = defaulted(theme, false);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_replacement(&mut h, 0);
        let at = rect_of(&h, &delete_default("confirm")).center();
        quick_click(&mut h, at);
        let st = h.state().session.as_ref().unwrap().doc();
        let gone = st.by_uuid(sales).is_none_or(|o| !st.is_alive(o));
        assert!(h.state().diagrams.delete.is_none() && gone, "{theme:?}: closed, Sales gone");
        assert_eq!(bound_defaults(&h), [details], "{theme:?}: the binding names Sales details");
    }
}

#[test]
fn a_refused_confirm_stays_in_the_dialog_with_its_choice() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, notes, _]) = defaulted(theme, false);
        let before = written(&h);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_replacement(&mut h, 0);
        h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
        let confirm = rect_of(&h, &delete_default("confirm")).center();
        click(&mut h, confirm);
        let why = "The model cannot be changed at the moment; nothing was changed.";
        let open = h.state().diagrams.delete.clone().expect("still open");
        assert_eq!((open.replacement, open.refused.as_deref()), (Some(details), Some(why)), "{theme:?}");
        assert!(ids(&h).contains(&delete_default("refusal")) && painted_times(&h, why) == 1, "{theme:?}: {:?}", painted(&h));
        assert_eq!((written(&h), bound_defaults(&h)), (before.clone(), vec![sales]), "{theme:?}: nothing written");
        choose_replacement(&mut h, 1);
        assert_eq!(h.state().diagrams.delete.as_ref().and_then(|d| d.refused.clone()), None, "{theme:?}: another choice clears it");
        h.state_mut().session.as_mut().unwrap().set_read_only(false).unwrap();
        let confirm = rect_of(&h, &delete_default("confirm")).center();
        click(&mut h, confirm);
        assert_eq!((h.state().diagrams.delete.clone(), bound_defaults(&h)), (None, vec![notes]), "{theme:?}");
    }
}

fn choose_create(h: &mut Harness<'static, Shell>, offered: usize) {
    choose_replacement(h, offered - 1);
}

fn diagrams_named(h: &Harness<'static, Shell>, name: &str) -> usize {
    let st = h.state().session.as_ref().unwrap().doc();
    let named = |d: &archforge_mof::Obj| st.class_of(*d).ok() == Some(archforge_diagram::DIAGRAM) && crate::diagrams::diagram_name(st, *d) == name;
    st.alive().filter(named).count()
}

#[test]
fn create_empty_replacement_asks_for_a_name_and_keeps_it_across_choices() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, ..]) = defaulted(theme, false);
        let before = written(&h);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        assert!(!ids(&h).contains(&delete_default("newName")), "{theme:?}: no field before it is asked for");
        choose_create(&mut h, 3);
        assert!(ids(&h).contains(&delete_default("newName")), "{theme:?}");
        assert_eq!(painted_times(&h, "Create empty replacement…"), 1, "{theme:?}: the select shows it");
        assert_eq!(h.ctx.memory(|m| m.focused()), Some(crate::widgets::egui_id(&delete_default("newName"))), "{theme:?}");
        let why = "Enter a name for the replacement diagram.";
        let confirm = |h: &Harness<'static, Shell>| h.get_by_label("Replace default and delete diagram").accesskit_node().data().clone();
        assert_eq!(painted_times(&h, why), 1, "{theme:?}");
        assert!(confirm(&h).is_disabled() && confirm(&h).description() == Some(why), "{theme:?}");
        let field = rect_of(&h, &delete_default("newName"));
        assert!(rect_of(&h, &delete_default("reason")).top() >= field.bottom(), "{theme:?}: the reason under the field");
        let at = rect_of(&h, &delete_default("confirm")).center();
        click(&mut h, at);
        assert_eq!((written(&h), h.state().diagrams.delete.is_some()), (before.clone(), true), "{theme:?}: nothing made");
        click(&mut h, field.center());
        h.event(egui::Event::Text("  ".into()));
        h.run();
        assert!(confirm(&h).is_disabled(), "{theme:?}");
        h.event(egui::Event::Text("Sales 2".into()));
        h.run();
        let preview = "A new diagram Sales 2 becomes the default diagram of sales. Sales will be deleted.";
        assert_eq!(painted_times(&h, preview), 1, "{theme:?}: {:?}", painted(&h));
        assert!(ids(&h).contains(&delete_default("preview")) && !confirm(&h).is_disabled(), "{theme:?}");
        choose_replacement(&mut h, 0);
        assert!(!ids(&h).contains(&delete_default("newName")), "{theme:?}");
        assert_eq!(painted_times(&h, "Sales details becomes the default diagram of sales. Sales will be deleted."), 1, "{theme:?}");
        choose_create(&mut h, 3);
        assert_eq!(painted_times(&h, preview), 1, "{theme:?}: the name typed is kept");
        assert_eq!(h.state().diagrams.delete.as_ref().map(|d| d.name.as_str()), Some("  Sales 2"), "{theme:?}");
        assert_eq!(written(&h), before, "{theme:?}: nothing made by trying");
    }
}

#[test]
fn with_no_other_diagram_a_new_one_is_offered_at_once() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, notes, _]) = defaulted(theme, false);
        for gone in [details, notes] {
            h.state_mut().session.as_mut().unwrap().execute("diagram.remove", &serde_json::json!({ "diagram": gone.to_string() })).unwrap();
        }
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        assert!(ids(&h).contains(&delete_default("newName")), "{theme:?}: {:?}", ids(&h));
        assert_eq!(h.ctx.memory(|m| m.focused()), Some(crate::widgets::egui_id(&delete_default("newName"))), "{theme:?}");
        let why = "Enter a name for the replacement diagram.";
        assert_eq!((painted_times(&h, "Create empty replacement…"), painted_times(&h, why)), (1, 1), "{theme:?}");
        let select = rect_of(&h, &delete_default("replacement")).center();
        click(&mut h, select);
        let offered: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with(&delete_default("replacement."))).collect();
        assert_eq!(offered, [delete_default("replacement.0")], "{theme:?}: Create empty replacement… alone");
    }
}

#[test]
fn the_new_name_field_keeps_its_keys() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, ..]) = defaulted(theme, false);
        let before = written(&h);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_create(&mut h, 3);
        let field = crate::widgets::egui_id(&delete_default("newName"));
        h.event(egui::Event::Text("Salez".into()));
        h.run();
        let keys = [egui::Key::Backspace, egui::Key::ArrowLeft, egui::Key::ArrowDown, egui::Key::ArrowUp, egui::Key::ArrowRight, egui::Key::Enter];
        for k in keys {
            key(&mut h, k, egui::Modifiers::NONE);
            assert_eq!(h.ctx.memory(|m| m.focused()), Some(field), "{theme:?}: {k:?} leaves the keyboard in the field");
        }
        key(&mut h, egui::Key::End, egui::Modifiers::NONE);
        h.event(egui::Event::Text("s".into()));
        h.run();
        key(&mut h, egui::Key::ArrowLeft, egui::Modifiers::NONE);
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        h.event(egui::Event::Text("s".into()));
        h.run();
        let open = h.state().diagrams.delete.clone().expect("still open");
        assert_eq!((open.name.as_str(), open.create, open.replacement), ("Sales", true, None), "{theme:?}");
        assert!(h.state().panels.menu.is_none(), "{theme:?}: the select's menu stays shut");
        assert_eq!(written(&h), before, "{theme:?}: nothing behind the dialog took a key");
    }
}

#[test]
fn confirming_a_new_replacement_makes_binds_and_deletes_as_one_undo_step() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, ..]) = defaulted(theme, false);
        let before = written(&h);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_create(&mut h, 3);
        h.event(egui::Event::Text(" Sales 2 ".into()));
        h.run();
        let at = rect_of(&h, &delete_default("confirm")).center();
        click(&mut h, at);
        let alive = |h: &Harness<'static, Shell>, d| {
            let st = h.state().session.as_ref().unwrap().doc();
            st.by_uuid(d).is_some_and(|o| st.is_alive(o))
        };
        assert!(h.state().diagrams.delete.is_none() && !alive(&h, sales), "{theme:?}: closed, Sales gone");
        assert_eq!(diagrams_named(&h, "Sales 2"), 1, "{theme:?}: made under the name typed, trimmed as New diagram trims it");
        let bound = bound_defaults(&h);
        let made = {
            let st = h.state().session.as_ref().unwrap().doc();
            bound.iter().filter_map(|d| st.by_uuid(*d)).map(|d| crate::diagrams::diagram_name(st, d)).collect::<Vec<_>>()
        };
        assert_eq!(made, ["Sales 2"], "{theme:?}: the binding names it");
        assert_eq!(h.state().canvas.toast.as_ref().map(|t| t.text.as_str()), Some("Sales deleted"), "{theme:?}");
        assert_eq!(written(&h).0, before.0 + 1, "{theme:?}: one step");
        let undo = rect_of(&h, "workspace.toast.undo").center();
        click(&mut h, undo);
        assert!(alive(&h, sales) && bound_defaults(&h) == [sales], "{theme:?}: Undo brings both back");
        assert_eq!((diagrams_named(&h, "Sales 2"), written(&h).1), (0, before.1), "{theme:?}: and removes the new diagram");
    }
}

#[test]
fn a_refused_new_name_stays_in_the_dialog_and_makes_nothing() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, ..]) = defaulted(theme, false);
        let before = written(&h);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_create(&mut h, 3);
        let long = "n".repeat(archforge_diagram::rules::MAX_NAME + 1);
        h.state_mut().diagrams.delete.as_mut().unwrap().name = long.clone();
        h.run();
        let confirm = rect_of(&h, &delete_default("confirm")).center();
        click(&mut h, confirm);
        let open = h.state().diagrams.delete.clone().expect("still open");
        let why = open.refused.clone().expect("the refusal");
        assert!(ids(&h).contains(&delete_default("refusal")) && painted_times(&h, &why) == 1, "{theme:?}: {why}: {:?}", painted(&h));
        assert_eq!((open.name, written(&h), diagrams_named(&h, &long)), (long, before.clone(), 0), "{theme:?}: nothing made");
        assert_eq!(bound_defaults(&h), [sales], "{theme:?}");
        let field = rect_of(&h, &delete_default("newName")).center();
        click(&mut h, field);
        key(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
        assert_eq!(h.state().diagrams.delete.as_ref().and_then(|d| d.refused.clone()), None, "{theme:?}: another name clears it");
    }
}

#[test]
fn a_new_replacement_speaks_the_users_language() {
    let (mut h, [sales, ..]) = defaulted(ThemeKind::Dark, false);
    h.state_mut().state.language = "de".into();
    crate::diagram_delete::open(h.state_mut(), sales);
    h.run();
    choose_create(&mut h, 3);
    let blank = painted(&h);
    h.event(egui::Event::Text("Sales 2".into()));
    h.run();
    let named = painted(&h);
    crate::i18n::set_language("en");
    for text in ["Leeren Ersatz anlegen…", "Name des neuen Diagramms", "Geben Sie einen Namen für das Ersatzdiagramm ein."] {
        assert!(blank.iter().any(|t| t == text), "{text} in {blank:?}");
    }
    let preview = "Ein neues Diagramm Sales 2 wird das Standarddiagramm von sales. Sales wird gelöscht.";
    assert!(named.iter().any(|t| t == preview), "{named:?}");
}

#[test]
fn a_refusal_in_a_short_window_overlaps_neither_the_undo_line_nor_the_buttons() {
    let sizes = [((640.0, 400.0), "en"), ((640.0, 400.0), "de"), ((400.0, 760.0), "de")];
    for ((size, language), create) in sizes.into_iter().flat_map(|s| [(s, false), (s, true)]) {
        let (mut h, [sales, ..]) = defaulted(ThemeKind::Light, false);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        if create {
            choose_create(&mut h, 3);
            h.event(egui::Event::Text("Sales 2".into()));
            h.run();
        } else {
            choose_replacement(&mut h, 0);
        }
        h.state_mut().state.language = language.into();
        h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
        let confirm = rect_of(&h, &delete_default("confirm")).center();
        click(&mut h, confirm);
        h.set_size(egui::vec2(size.0, size.1));
        h.run();
        h.event(egui::Event::PointerMoved(egui::pos2(size.0 / 2.0, size.1 / 2.0 - 60.0)));
        for _ in 0..4 {
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -600.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            });
            h.run_steps(30);
        }
        let case = format!("{size:?} {language} {}", if create { "new" } else { "chosen" });
        assert_eq!(ids(&h).contains(&delete_default("newName")), create, "{case}");
        let text_at = |start: &str| {
            h.output().shapes.iter().find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text().starts_with(start) => {
                    let drawn = egui::Rect::from_min_size(t.pos, t.galley.size());
                    Some((drawn, drawn.intersect(c.clip_rect)))
                }
                _ => None,
            })
        };
        let (undo_start, refusal_start) =
            if language == "de" { ("Ersetzen und Löschen", "Das Modell") } else { ("Replacement and deletion", "The model") };
        let (refusal, _) = text_at(refusal_start).unwrap_or_else(|| panic!("{case}: the refusal is drawn"));
        let (undo, undo_shown) = text_at(undo_start).unwrap_or_else(|| panic!("{case}: the Undo line is drawn"));
        let whole = undo_shown.min == undo.min && undo_shown.height() >= undo.height() - 1.0;
        assert!(whole, "{case}: the Undo line at {undo:?} shows whole once scrolled to the end, not {undo_shown:?}");
        let buttons = rect_of(&h, &delete_default("cancel")).union(rect_of(&h, &delete_default("confirm")));
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size.0, size.1));
        crate::i18n::set_language("en");
        let order = [("the refusal", refusal), ("the Undo line", undo), ("the buttons", buttons)];
        for (what, r) in order {
            assert!(r.is_positive() && window.contains_rect(r), "{case}: {what} at {r:?} leaves the window");
        }
        for pair in order.windows(2) {
            let ((a, ra), (b, rb)) = (pair[0], pair[1]);
            assert!(ra.bottom() <= rb.top(), "{case}: {a} at {ra:?} runs into {b} at {rb:?}");
        }
    }
}

#[test]
fn a_row_held_over_in_models_is_ringed_as_its_notation_says() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ..) = sketch_harness();
        h.state_mut().state.theme = theme;
        let (party, sales, other) = {
            let s = h.state_mut().session.as_mut().unwrap();
            let st = s.doc();
            let party =
                st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::CLASS) && archforge_core::name_of(st, *o) == "Party").unwrap();
            let sales = st.container(party).unwrap().unwrap().0;
            let (party, sales) = (st.uuid(party).unwrap(), st.uuid(sales).unwrap());
            let other = s.execute("sketch.package.add", &serde_json::json!({ "name": "billing" })).unwrap().value["id"].as_str().unwrap().to_string();
            (party, sales, archforge_mof::Uuid::parse(&other).unwrap())
        };
        h.state_mut().state.explorer = crate::state::Explorer::Models;
        h.state_mut().explorer.expanded.insert(sales);
        h.run();
        let p = crate::ux::palette(theme == ThemeKind::Dark);
        let from = rect_of(&h, &format!("workspace.explorer.row.{party}")).center();
        h.event(egui::Event::PointerMoved(from));
        h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run();
        let ring = |h: &mut Harness<'static, Shell>, row: archforge_mof::Uuid| {
            let at = rect_of(h, &format!("workspace.explorer.row.{row}"));
            h.event(egui::Event::PointerMoved(at.center()));
            h.run();
            let inks: Vec<egui::Color32> = h
                .output()
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Rect(r) if r.stroke.width == 1.5 && r.rect.contains(at.center()) => Some(r.stroke.color),
                    _ => None,
                })
                .collect();
            inks
        };
        assert_eq!(ring(&mut h, sales), [egui::Color32::from(p.amber)], "{theme:?}: the package Party is in refuses it");
        assert_eq!(ring(&mut h, other), [egui::Color32::from(p.accent)], "{theme:?}: another package takes it");
        let away = rect_of(&h, "workspace.canvas").center();
        h.event(egui::Event::PointerMoved(away));
        h.event(egui::Event::PointerButton { pos: away, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.run();
    }
}

#[test]
fn the_problems_shown_on_an_element_are_held_where_its_notation_says() {
    let (h, ..) = sketch_harness();
    let st = h.state().session.as_ref().unwrap().doc();
    let party = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::CLASS) && archforge_core::name_of(st, *o) == "Party").unwrap();
    let party_id = st.alive().find(|o| archforge_core::name_of(st, *o) == "partyId").unwrap();
    let map = std::collections::BTreeMap::from([(party, vec!["Party wants a key".to_string()])]);
    let shown = archforge_shell_api::problems::of(SKETCH_UIS, st, &map, party_id);
    assert_eq!(shown, [archforge_shell_api::notation_ui::Problem { element: party, text: "Party wants a key".into() }]);
    only_what_every_notation_is_asked();
}

#[test]
fn a_kinds_status_toggle_and_line_ends_say_its_own_words() {
    let hover = |h: &mut Harness<'static, Shell>, id: &str| {
        let at = rect_of(h, id).center();
        h.event(egui::Event::PointerMoved(at));
        for _ in 0..90 {
            h.step();
        }
        painted(h)
    };
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ..) = sketch_harness();
        h.state_mut().state.theme = theme;
        h.run();
        let said = hover(&mut h, "workspace.tools.key-status");
        assert!(said.iter().any(|t| t == SKETCH_MARKS), "{theme:?}: the toggle says the sketch's words: {said:?}");
        assert!(!said.iter().any(|t| t == "Key status"), "{theme:?}: not ER's");
        let g = {
            let st = h.state().session.as_ref().unwrap().doc();
            let g = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::GENERALIZATION)).unwrap();
            st.uuid(g).unwrap().to_string()
        };
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [g] })).unwrap();
        h.run();
        for end in ["source", "target"] {
            let said = hover(&mut h, &format!("workspace.canvas.line-end.{end}"));
            assert!(said.iter().any(|t| t == SKETCH_ENDS), "{theme:?}: the {end} handle says the sketch's words: {said:?}");
            assert!(!said.iter().any(|t| t == "Drag onto another class to move this end"), "{theme:?}: not UML's");
        }
    }
}

fn sketch_drawn_harness(theme: ThemeKind) -> (Harness<'static, Shell>, String, String, String) {
    let (mut h, d, a, b, _e) = sketch_harness();
    h.state_mut().state.theme = theme;
    let s = h.state_mut().session.as_mut().unwrap();
    let st = s.doc();
    let customer = st
        .uuid(crate::canvas::element_of(st, st.by_uuid(archforge_mof::Uuid::parse(&b).unwrap()).unwrap(), archforge_diagram::node::ELEMENT).unwrap())
        .unwrap();
    s.execute("sketch.class.rename", &serde_json::json!({ "class": customer.to_string(), "name": SKETCH_DRAWN })).unwrap();
    h.run();
    (h, d, a, b)
}

#[test]
fn the_reuse_chooser_shows_each_candidates_detail_and_hands_a_choice_to_the_diagrams_kind() {
    use archforge_shell_api::relationship_reuse::{Candidate, Chooser, End, ID};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, d, a, b, e) = sketch_harness();
        h.state_mut().state.theme = theme;
        let parse = |id: &str| archforge_mof::Uuid::parse(id).unwrap();
        let candidate = |id: archforge_mof::Uuid, name: &str, detail: Vec<String>, shown| Candidate {
            id,
            name: name.into(),
            ends: [End { label: "From".into(), parts: vec!["Customer".into()] }, End { label: "To".into(), parts: vec!["Party".into()] }],
            detail,
            shown,
        };
        let plain = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.uuid(crate::canvas::element_of(st, st.by_uuid(parse(&e)).unwrap(), archforge_diagram::edge::ELEMENT).unwrap()).unwrap()
        };
        let detailed = parse(&d);
        let chooser = Chooser {
            title: "Choose one".into(),
            kind: "sketch-line",
            candidates: vec![candidate(plain, "plain", Vec::new(), true), candidate(detailed, "detailed", vec!["Kind: special".into()], false)],
            reason: None,
            restore: Vec::new(),
            diagram: parse(&d),
            source: parse(&b),
            target: parse(&a),
        };
        h.state_mut().canvas.reuse = Some(chooser.clone());
        h.run();
        let what = format!("{theme:?}");
        let texts = painted(&h);
        let at = |t: &str| texts.iter().position(|x| x == t).unwrap_or_else(|| panic!("{what}: {t} painted: {texts:?}"));
        assert!(at("Choose one") < at("plain") && at("plain") < at("Select"), "{what}");
        assert!(at("detailed") < at("Add to diagram") && at("Add to diagram") < at("Kind: special"), "{what}: the detail after the row's name");
        assert_eq!(texts.iter().filter(|t| *t == "From").count(), 2, "{what}: each row's ends");
        let row = |h: &Harness<'static, Shell>, id: archforge_mof::Uuid| rect_of(h, &format!("{ID}.row.{id}"));
        assert_eq!(row(&h, detailed).height() - row(&h, plain).height(), 17.0, "{what}: a line taller for its detail");
        assert!(rect_of(&h, ID).contains(row(&h, detailed).center()), "{what}: inside the chooser");
        let party = rect_of(&h, &format!("workspace.canvas.node.{a}"));
        assert!(rect_of(&h, ID).left() > party.right() && rect_of(&h, ID).top() == party.top(), "{what}: beside Party, on its right");
        let canvas = rect_of(&h, "workspace.canvas");
        h.state_mut().canvas.pan.x += canvas.right() - 40.0 - party.right();
        h.run();
        let party_now = rect_of(&h, &format!("workspace.canvas.node.{a}"));
        assert!(rect_of(&h, ID).right() < party_now.left(), "{what}: beside Party, on its left, at the canvas's right edge");
        h.state_mut().canvas.pan.x -= canvas.right() - 40.0 - party.right();
        h.run();
        crate::testing::run(h.state_mut(), "diagram.disconnect", serde_json::json!({ "edge": e })).unwrap();
        h.run();
        let open = h.state().canvas.reuse.clone().unwrap();
        assert_eq!(open.candidates.iter().map(|c| c.shown).collect::<Vec<_>>(), vec![false, false], "{what}: neither shown now");
        assert_eq!(painted(&h).iter().filter(|t| *t == "Add to diagram").count(), 2, "{what}: both rows say Add to diagram");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert!(h.state().canvas.reuse.as_ref().unwrap().candidates[0].shown, "{what}: its line back, Select again");
        let calls = sketch_calls().len();
        let at = row(&h, detailed).center();
        click(&mut h, at);
        assert_eq!(h.state().canvas.reuse, None, "{what}: closed");
        assert_eq!(sketch_calls()[calls..].to_vec(), vec![format!("reuse {detailed} of 2")], "{what}: the kind asked once");
        let party = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.uuid(crate::canvas::element_of(st, st.by_uuid(parse(&a)).unwrap(), archforge_diagram::node::ELEMENT).unwrap()).unwrap()
        };
        let gone = archforge_mof::Uuid::v7(1_761_690_000_000, [7; 10]);
        h.state_mut().canvas.reuse = Some(Chooser { restore: vec![gone, party], ..chooser.clone() });
        h.run();
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!((h.state().canvas.reuse.as_ref(), selected_ids(&h), h.state().canvas.notice.as_deref()), (None, vec![party], None), "{what}");
        for (source, diagram) in [(parse(&e), parse(&d)), (parse(&b), parse(&a))] {
            h.state_mut().canvas.reuse = Some(Chooser { source, diagram, ..chooser.clone() });
            h.run();
            assert_eq!(h.state().canvas.reuse, None, "{what}: closed over {source} on {diagram}");
        }
        let other = {
            let s = h.state_mut().session.as_mut().unwrap();
            let package = s.doc().uuid(archforge_shell_api::editing::owner_of(s.doc(), s.doc().by_uuid(parse(&d)).unwrap()).unwrap()).unwrap();
            s.execute("diagram.add", &serde_json::json!({ "kind": SKETCH, "element": package.to_string() })).unwrap().value["id"]
                .as_str()
                .unwrap()
                .to_string()
        };
        h.state_mut().canvas.reuse = Some(chooser.clone());
        h.run();
        assert!(h.state().canvas.reuse.is_some(), "{what}: open over its diagram");
        crate::canvas::open(h.state_mut(), parse(&other));
        h.run();
        assert_eq!(h.state().canvas.reuse, None, "{what}: closed once another diagram shows");
    }
}

#[test]
fn the_reuse_chooser_keeps_inside_the_canvas_scrolls_its_rows_and_keeps_each_text_to_one_line() {
    use archforge_shell_api::relationship_reuse::{Candidate, Chooser, End, ID};
    use egui_kittest::kittest::Queryable;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, d, a, b, _e) = sketch_harness();
        h.state_mut().state.theme = theme;
        let parse = |id: &str| archforge_mof::Uuid::parse(id).unwrap();
        let long_name = "A dependency whose name goes on and on far past the width of its row".repeat(2);
        let deep: Vec<String> = (0..16).map(|i| format!("Package {i}")).chain(["Leaf".to_string()]).collect();
        let candidates: Vec<Candidate> = (0..30u8)
            .map(|i| Candidate {
                id: archforge_mof::Uuid::v7(1_761_690_000_000, [i; 10]),
                name: if i == 0 { long_name.clone() } else { format!("uses {i}") },
                ends: [End { label: "From".into(), parts: deep.clone() }, End { label: "To".into(), parts: vec!["Party".into()] }],
                detail: Vec::new(),
                shown: false,
            })
            .collect();
        let (first, last) = (candidates[0].clone(), candidates[29].id);
        let why = "The chosen relationship no longer joins these two elements, so the list shows those that do now, and nothing was changed.";
        let chooser = Chooser {
            title: "Choose one".into(),
            kind: "sketch-line",
            candidates,
            reason: Some(why.into()),
            restore: Vec::new(),
            diagram: parse(&d),
            source: parse(&b),
            target: parse(&a),
        };
        h.state_mut().canvas.reuse = Some(chooser.clone());
        h.run();
        let what = format!("{theme:?}");
        let (chooser_at, canvas) = (rect_of(&h, ID), rect_of(&h, "workspace.canvas"));
        assert!(canvas.contains_rect(chooser_at), "{what}: {chooser_at:?} inside the canvas {canvas:?}");
        let row = rect_of(&h, &format!("{ID}.row.{}", first.id));
        fn walk(s: &egui::Shape, out: &mut Vec<(String, egui::Rect, usize, bool)>) {
            match s {
                egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.visual_bounding_rect(), t.galley.rows.len(), t.galley.elided)),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut texts = Vec::new();
        h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
        let reason = texts.iter().find(|(t, ..)| t == why).expect("the reason painted");
        assert!(reason.2 > 1 && !reason.3 && reason.1.bottom() <= row.top(), "{what}: the reason whole above the rows: {reason:?}");
        let listed: Vec<_> = h.state().widgets().iter().filter(|w| w.id.starts_with(&format!("{ID}.row."))).map(|w| w.rect).collect();
        assert!(listed.len() < 30 && listed.iter().all(|r| r[3] <= chooser_at.bottom()), "{what}: {} rows listed, each inside", listed.len());
        let in_row: Vec<_> = texts.into_iter().filter(|(_, r, ..)| row.contains(r.center())).collect();
        assert_eq!(in_row.len(), 6, "{what}: the name, the action, two labels and two paths: {in_row:?}");
        for (i, (text, r, rows, _)) in in_row.iter().enumerate() {
            assert_eq!(*rows, 1, "{what}: {text} on one line");
            for (other, o, ..) in &in_row[i + 1..] {
                assert!(!r.intersects(*o), "{what}: {text} at {r:?} runs into {other} at {o:?}");
            }
        }
        assert!(in_row.iter().any(|(t, _, _, cut)| *cut && long_name.starts_with(t.trim_end_matches('…'))), "{what}: the name cut at its end");
        assert!(in_row.iter().any(|(t, ..)| t.starts_with('…') && t.ends_with("Leaf")), "{what}: the path cut from its front");
        let _ = h.get_by_label(&first.accessible_name());
        assert!(first.accessible_name().contains(&deep.join(" › ")), "{what}: the whole path said");
        h.event(egui::Event::PointerMoved(row.center()));
        for _ in 0..45 {
            h.step();
        }
        assert!(painted(&h).iter().any(|t| t.contains(&long_name) && t.contains(&deep.join(" › "))), "{what}: the whole row its tooltip");
        let last_id = format!("{ID}.row.{last}");
        assert!(!ids(&h).contains(&last_id), "{what}: the last row below the chooser's foot");
        assert!(!painted(&h).iter().any(|t| t == "uses 29"), "{what}: a row out of sight not even laid out");
        h.event(egui::Event::PointerMoved(chooser_at.center()));
        for _ in 0..8 {
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -1200.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            });
            h.run_steps(30);
        }
        assert!(!ids(&h).contains(&format!("{ID}.row.{}", first.id)), "{what}: the first row scrolled out of sight");
        let reached = rect_of(&h, &last_id);
        assert!(chooser_at.contains_rect(reached) && rect_of(&h, ID) == chooser_at, "{what}: the last row in sight, the chooser where it was");
        let calls = sketch_calls().len();
        click(&mut h, reached.center());
        assert_eq!(sketch_calls()[calls..].to_vec(), vec![format!("reuse {last} of 30")], "{what}: the last row chosen");
        h.state_mut().canvas.reuse = Some(chooser.clone());
        h.run();
        assert!(ids(&h).contains(&format!("{ID}.row.{}", first.id)), "{what}: opened again at its first row");
        h.state_mut().state.explorer_collapsed = true;
        h.state_mut().state.panel_collapsed = true;
        h.run();
        let full = rect_of(&h, "workspace.canvas");
        for (size, narrow) in [(egui::vec2(1600.0 - full.width() + 300.0, 1000.0), true), (egui::vec2(1600.0, 1000.0 - full.height() + 200.0), false)]
        {
            h.set_size(size);
            h.state_mut().canvas.reuse = Some(chooser.clone());
            h.run();
            let (at, canvas) = (rect_of(&h, ID), rect_of(&h, "workspace.canvas"));
            let what = format!("{what}: a canvas {canvas:?}");
            assert!(if narrow { canvas.width() <= 300.0 } else { canvas.height() <= 200.0 }, "{what}: as small as asked");
            assert!(canvas.contains_rect(at) && (!narrow || at.width() == canvas.width() - 16.0), "{what}: the chooser {at:?} inside it");
            let rows: Vec<_> = h.state().widgets().iter().filter(|w| w.id.starts_with(&format!("{ID}.row."))).map(|w| w.rect).collect();
            assert!(!rows.is_empty() && rows.iter().all(|r| r[0] >= at.left() && r[2] <= at.right()), "{what}: rows in reach, inside it");
            h.event(egui::Event::PointerMoved(at.center()));
            for _ in 0..12 {
                h.event(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -1200.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                });
                h.run_steps(30);
            }
            let reached = rect_of(&h, &last_id);
            let calls = sketch_calls().len();
            click(&mut h, reached.center());
            assert_eq!(sketch_calls()[calls..].to_vec(), vec![format!("reuse {last} of 30")], "{what}: the last row chosen");
        }
        h.set_size(egui::vec2(1600.0, 1000.0));
        h.state_mut().state.explorer_collapsed = false;
        h.state_mut().state.panel_collapsed = false;
    }
}

fn selected_ids(h: &Harness<'static, Shell>) -> Vec<archforge_mof::Uuid> {
    let s = h.state().session.as_ref().unwrap();
    s.view().selection.iter().filter_map(|o| s.doc().uuid(*o).ok()).collect()
}

#[test]
fn a_card_its_kind_draws_replaces_the_canvass_and_keeps_the_ring_badge_parts_and_labels() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, d, _a, b) = sketch_drawn_harness(theme);
        let texts = painted(&h);
        assert!(texts.iter().any(|t| t == SKETCH_WORD), "{theme:?}: the kind's card: {texts:?}");
        assert!(!texts.iter().any(|t| t == "since"), "{theme:?}: none of the canvas's card");
        assert_eq!(texts.iter().filter(|t| *t == "CLASS").count(), 1, "{theme:?}: Party's eyebrow alone");
        assert!(texts.iter().any(|t| t == "partyId"), "{theme:?}: Party's card is still the canvas's");
        let node = archforge_mof::Uuid::parse(&b).unwrap();
        assert_eq!(h.state().canvas.kind_cards, vec![(node, SKETCH)], "{theme:?}");
        let body = rect_of(&h, &format!("workspace.canvas.node.{b}"));
        let part = rect_of(&h, &format!("workspace.canvas.node.{b}.sketch-part"));
        assert!(!body.contains(part.center()), "{theme:?}: the part lies outside the card");
        click(&mut h, part.center());
        let element = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.uuid(crate::canvas::element_of(st, st.by_uuid(node).unwrap(), archforge_diagram::node::ELEMENT).unwrap()).unwrap()
        };
        assert_eq!(selected_ids(&h), vec![element], "{theme:?}: the part selects its card");
        let accent = egui::Color32::from(crate::ux::palette(theme == ThemeKind::Dark).accent);
        let ring = body.expand(4.0);
        let ringed = h.output().shapes.iter().any(|c| {
            matches!(&c.shape, egui::Shape::Rect(r) if r.stroke.color == accent && r.rect.min.distance(ring.min) < 0.5 && r.rect.max.distance(ring.max) < 0.5)
        });
        assert!(ringed, "{theme:?}: the selection ring");
        let shown = |h: &Harness<'static, Shell>, words: &str| painted(h).iter().filter(|t| *t == words).count();
        let settle_at = |h: &mut Harness<'static, Shell>, at: egui::Pos2| {
            h.event(egui::Event::PointerMoved(at));
            for _ in 0..45 {
                h.step();
            }
        };
        let label = rect_of(&h, &format!("workspace.canvas.node.{b}.sketch-label"));
        let off = body.center_bottom() + egui::vec2(0.0, 150.0);
        settle_at(&mut h, off);
        assert_eq!((shown(&h, SKETCH_PART_SAYS), shown(&h, SKETCH_LABEL_SAYS)), (0, 0), "{theme:?}: off the card, no hover text");
        settle_at(&mut h, part.center());
        assert_eq!(shown(&h, SKETCH_PART_SAYS), 1, "{theme:?}: the part's words on hover");
        settle_at(&mut h, off);
        assert_eq!(shown(&h, SKETCH_PART_SAYS), 0, "{theme:?}: gone off the part");
        let said = h.get_by_label(SKETCH_LABEL_SAYS).accesskit_node();
        assert_eq!(said.role(), egui::accesskit::Role::Label, "{theme:?}");
        settle_at(&mut h, label.center());
        assert_eq!(shown(&h, SKETCH_LABEL_SAYS), 1, "{theme:?}: the label's tooltip");
        let session = h.state_mut().session.take().unwrap();
        drop(h);
        let st = session.doc();
        let flagged = [(st.by_uuid(element).unwrap(), vec!["A problem".to_string()])].into_iter().collect();
        let (texts, _, badges) =
            drawn_alone(&session, &d, Some(&SketchKind(SKETCH)), theme == ThemeKind::Dark, 1000.0, &Default::default(), &flagged);
        assert!(texts.iter().any(|t| t == SKETCH_WORD), "{theme:?}: drawn by the kind");
        assert_eq!(badges, 1, "{theme:?}: its badge");
    }
}

#[test]
fn the_name_typed_on_a_card_its_kind_draws_goes_where_the_kind_says_from_the_first_frame() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _d, a, b) = sketch_drawn_harness(theme);
        let body = rect_of(&h, &format!("workspace.canvas.node.{b}"));
        let part = sketch_part(body, 1.0);
        let at = rect_of(&h, &format!("workspace.canvas.node.{b}.sketch-part")).center();
        h.event(egui::Event::PointerMoved(at));
        for _ in 0..2 {
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            }
            h.step();
        }
        assert!(h.state().canvas.rename.as_ref().is_some_and(|r| r.text == SKETCH_DRAWN), "{theme:?}: {:?}", h.state().canvas.rename);
        let field = rect_of(&h, "workspace.canvas.rename");
        assert_eq!(field, part, "{theme:?}: in the part from the first frame");
        h.state_mut().canvas.rename.as_mut().unwrap().text = "Typed".into();
        h.run();
        assert_eq!(rect_of(&h, "workspace.canvas.rename"), part, "{theme:?}: still there while typed");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        for _ in 0..45 {
            h.step();
        }
        let party = rect_of(&h, &format!("workspace.canvas.node.{a}"));
        double_click(&mut h, party.left_top() + egui::vec2(60.0, 30.0));
        let field = rect_of(&h, "workspace.canvas.rename");
        assert!(party.contains_rect(field) && field.top() > party.top() + 20.0, "{theme:?}: in Party's header: {field:?} {party:?}");
    }
}

#[test]
fn a_notes_link_ends_at_the_figure_its_notation_outlines() {
    use archforge_notations::fake::{PART, part};
    let (mut h, d, a, b, _e) = sketch_harness();
    let s = h.state_mut().session.as_mut().unwrap();
    let st = s.doc();
    let element = |node: &str| {
        let node = st.by_uuid(archforge_mof::Uuid::parse(node).unwrap()).unwrap();
        st.uuid(crate::canvas::element_of(st, node, archforge_diagram::node::ELEMENT).unwrap()).unwrap().to_string()
    };
    let (party, customer) = (element(&a), element(&b));
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
    run("sketch.class.rename", serde_json::json!({ "class": customer, "name": PART }));
    let mut note = |x: i32, y: i32| run("diagram.note", serde_json::json!({ "diagram": d, "text": "Why", "x": x, "y": y }));
    let (beside, below) = (note(900, 30), note(640, 340));
    let mut link = |note: &str, target: &str| run("diagram.link-note", serde_json::json!({ "diagram": d, "note": note, "target": target }));
    let links = [link(&beside, &b), link(&below, &b), link(&below, &a)];
    h.run();
    let zoom = h.state().canvas.zoom;
    let body = |id: &str| rect_of(&h, &format!("workspace.canvas.node.{id}"));
    let node = body(&b);
    let outline = part(&archforge_diagram::Rect::new(0.0, 0.0, f64::from(node.width() / zoom), f64::from(node.height() / zoom)));
    let on_screen = |r: archforge_diagram::Rect| {
        egui::Rect::from_min_size(node.min + egui::vec2(r.x as f32, r.y as f32) * zoom, egui::vec2(r.width as f32, r.height as f32) * zoom)
    };
    let (figure, name) = (on_screen(outline.body), on_screen(outline.name[0]));
    let ends = dash_ends(&h);
    let near = |r: egui::Rect| ends.iter().any(|p| r.expand(5.0).contains(*p) && !r.shrink(0.1).contains(*p));
    assert!(near(figure) && near(name) && near(body(&a)), "the body, the name and Party's card: {ends:?}");
    assert!(ends.iter().any(|p| node.contains(*p) && !figure.contains(*p) && !name.contains(*p)), "over the rest of the node: {ends:?}");
    let selected = |h: &Harness<'static, Shell>| {
        let s = h.state().session.as_ref().unwrap();
        s.view().selection.iter().map(|o| s.doc().uuid(*o).unwrap().to_string()).collect::<Vec<_>>()
    };
    let drawn = |h: &Harness<'static, Shell>, link: &str| rect_of(h, &format!("workspace.canvas.edge.{link}")).shrink(6.0);
    let up = drawn(&h, &links[0]);
    let under = drawn(&h, &links[1]);
    assert!((up.left() - figure.right()).abs() < 0.5 && (under.top() - name.bottom()).abs() < 0.5, "{up:?} at {figure:?}, {under:?} at {name:?}");
    for (at, takes) in [
        (up.left_bottom() + (up.right_top() - up.left_bottom()) * 0.1, &links[0]),
        (figure.center(), &customer),
        (name.center(), &customer),
        (egui::pos2(node.right() - 20.0, node.center().y + 10.0), &customer),
        (body(&a).center(), &party),
    ] {
        press(&mut h, at);
        assert_eq!(selected(&h), std::slice::from_ref(takes), "a press at {at:?}");
    }
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute("diagram.move", &serde_json::json!({ "nodes": [a], "dx": 350, "dy": 0 })).unwrap();
    s.execute("diagram.disconnect", &serde_json::json!({ "edge": links[2] })).unwrap();
    s.execute("view.select", &serde_json::json!({ "ids": [below] })).unwrap();
    h.run();
    let through = egui::pos2(figure.right() - 40.0, (figure.bottom() + name.top()) / 2.0);
    assert!(node.contains(through) && rect_of(&h, &format!("workspace.canvas.node.{a}")).contains(through));
    let handle = rect_of(&h, "workspace.canvas.adorn.link").center();
    drag(&mut h, handle, through);
    let s = h.state().session.as_ref().unwrap();
    let node = s.doc().by_uuid(archforge_mof::Uuid::parse(&a).unwrap()).unwrap();
    let targets = s.doc().list(s.doc().by_uuid(archforge_mof::Uuid::parse(&d).unwrap()).unwrap(), archforge_diagram::diagram::EDGE).unwrap();
    let to_party = targets
        .iter()
        .filter_map(archforge_mof::Value::as_ref)
        .filter(|e| s.doc().get(*e, archforge_diagram::edge::ELEMENT).unwrap().as_ref().is_none());
    assert_eq!(to_party.filter(|e| crate::canvas::element_of(s.doc(), *e, archforge_diagram::edge::TARGET) == Some(node)).count(), 1);
}

fn dash_ends(h: &Harness<'static, Shell>) -> Vec<egui::Pos2> {
    fn walk(s: &egui::Shape, out: &mut Vec<egui::Pos2>) {
        match s {
            egui::Shape::LineSegment { points, .. } if points[0].distance(points[1]) < 5.5 => out.extend(points),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    let canvas = rect_of(h, "workspace.canvas");
    out.retain(|p| canvas.contains(*p));
    out
}

fn path_colour(s: &egui::Shape) -> Option<egui::Color32> {
    match s {
        egui::Shape::Path(p) => match p.stroke.color {
            egui::epaint::ColorMode::Solid(c) => Some(c),
            _ => None,
        },
        _ => None,
    }
}

#[test]
fn a_lines_ends_move_as_the_kinds_say_and_what_they_draw_goes_over_the_line_and_by_its_name() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _d, _a, _b, e) = sketch_harness();
        h.state_mut().state.theme = theme;
        h.run();
        let end = rect_of(&h, &format!("workspace.canvas.sketch-end.{e}"));
        let moved = end.center();
        let [(from, to)] = h.state().canvas.moved_ends[..] else { panic!("{theme:?}: {:?}", h.state().canvas.moved_ends) };
        assert!(to.distance(moved) < 0.5 && (from.distance(to) - SKETCH_END_SHIFT).abs() < 0.5, "{theme:?}: {from:?} to {to:?}");
        let shapes: Vec<&egui::Shape> = h.output().shapes.iter().map(|c| &c.shape).collect();
        let at = shapes
            .iter()
            .position(|s| matches!(s, egui::Shape::Path(p) if p.points.first().is_some_and(|q| q.distance(moved) < 0.5)))
            .unwrap_or_else(|| panic!("{theme:?}: the line starts at the moved end"));
        let ink = path_colour(shapes[at]);
        assert!(
            matches!(shapes.get(at + 1), Some(egui::Shape::Rect(r)) if r.rect == end && Some(r.fill) == ink),
            "{theme:?}: the kind's square right after the line, in its ink: {:?}",
            shapes.get(at + 1)
        );
        assert!(ids(&h).iter().any(|i| *i == format!("workspace.canvas.sketch-caption.{e}")), "{theme:?}: drawn by the line's name");
        assert!(painted(&h).iter().any(|t| t == SKETCH_CAPTION), "{theme:?}");
        let element = {
            let st = h.state().session.as_ref().unwrap().doc();
            let edge = st.by_uuid(archforge_mof::Uuid::parse(&e).unwrap()).unwrap();
            st.uuid(crate::canvas::element_of(st, edge, archforge_diagram::edge::ELEMENT).unwrap()).unwrap()
        };
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [element.to_string()] })).unwrap();
        h.run();
        let handle = rect_of(&h, "workspace.canvas.line-end.source").center();
        assert!(handle.distance(moved) < 0.5, "{theme:?}: {handle:?} at {moved:?}");
    }
}

#[test]
fn what_the_kinds_draw_over_a_card_goes_over_every_card_and_its_ring() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _d, a, b) = sketch_drawn_harness(theme);
        for node in [&a, &b] {
            assert!(ids(&h).iter().any(|i| *i == format!("workspace.canvas.sketch-over.{node}")), "{theme:?}: over {node}");
        }
        assert_eq!(painted(&h).iter().filter(|t| *t == SKETCH_OVER).count(), 2, "{theme:?}");
        let party = rect_of(&h, &format!("workspace.canvas.node.{a}"));
        click(&mut h, party.center());
        h.run();
        let over = rect_of(&h, &format!("workspace.canvas.sketch-over.{a}"));
        let accent = egui::Color32::from(crate::ux::palette(theme == ThemeKind::Dark).accent);
        let ring = party.expand(4.0);
        let shapes: Vec<&egui::Shape> = h.output().shapes.iter().map(|c| &c.shape).collect();
        let ringed = shapes.iter().position(|s| {
            matches!(s, egui::Shape::Rect(r) if r.stroke.color == accent && r.rect.min.distance(ring.min) < 0.5 && r.rect.max.distance(ring.max) < 0.5)
        });
        let written =
            shapes.iter().position(|s| matches!(s, egui::Shape::Text(t) if t.galley.text() == SKETCH_OVER && t.pos.distance(over.min) < 0.5));
        assert!(ringed.is_some() && written > ringed, "{theme:?}: the ring at {ringed:?}, the kind's text at {written:?}");
    }
}

#[test]
fn what_the_kinds_draw_among_the_links_goes_over_the_lines_and_under_the_cards() {
    in_both_appearances(|theme| {
        let (mut h, _d, _a, _b, e) = sketch_harness();
        h.state_mut().state.theme = theme;
        h.run();
        let end = rect_of(&h, &format!("workspace.canvas.sketch-end.{e}"));
        let shapes: Vec<&egui::Shape> = h.output().shapes.iter().map(|c| &c.shape).collect();
        let text = |words: &str| shapes.iter().position(|s| matches!(s, egui::Shape::Text(t) if t.galley.text() == words));
        let square = shapes.iter().position(|s| matches!(s, egui::Shape::Rect(r) if r.rect == end));
        let (links, card) = (text(SKETCH_LINKS), text("Party"));
        assert!(square.is_some() && links > square, "{theme:?}: over the line's end, {square:?} then {links:?}");
        assert!(card.is_some() && links < card, "{theme:?}: under the cards, {links:?} then {card:?}");
    });
}

static OPENING_KINDS: &[&dyn crate::kinds::DiagramKind] = &[&OtherKind, &SketchKind(SKETCH), &SketchKind(SKETCH_OPENER)];

const SKETCH_OPENER: &str = "test.opening";

#[test]
fn a_double_click_on_a_card_a_kind_opens_whole_opens_its_editor() {
    in_both_appearances(|theme| {
        let (mut h, _d, _a, b, _e) = sketch_harness();
        h.state_mut().state.theme = theme;
        let s = h.state_mut().session.as_mut().unwrap();
        let st = s.doc();
        let customer = st
            .uuid(
                crate::canvas::element_of(st, st.by_uuid(archforge_mof::Uuid::parse(&b).unwrap()).unwrap(), archforge_diagram::node::ELEMENT)
                    .unwrap(),
            )
            .unwrap();
        s.execute("sketch.class.rename", &serde_json::json!({ "class": customer.to_string(), "name": SKETCH_OPENS })).unwrap();
        h.run();
        let header = rect_of(&h, &format!("workspace.canvas.node.{b}")).left_top() + egui::vec2(60.0, 30.0);
        double_click(&mut h, header);
        assert!(h.state().canvas.rename.as_ref().is_some_and(|r| r.text == SKETCH_OPENS), "{theme:?}: {:?}", h.state().canvas.rename);
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        h.state_mut().kinds = OPENING_KINDS;
        for _ in 0..45 {
            h.step();
        }
        SKETCH_OPENED.with_borrow_mut(Vec::clear);
        double_click(&mut h, header);
        assert!(h.state().canvas.rename.is_none(), "{theme:?}: {:?}", h.state().canvas.rename);
        assert_eq!(SKETCH_OPENED.with_borrow(Clone::clone), ["open None"], "{theme:?}");
    });
}

#[test]
fn every_kind_is_asked_once_what_it_draws_of_cards_and_lines() {
    let (mut h, d, a, b, e) = sketch_harness();
    let session = h.state_mut().session.take().unwrap();
    drop(h);
    let count = |recorded: &[(String, egui::Rect)], id: &str| recorded.iter().filter(|(i, _)| i == id).count();
    let wanted = |caption: usize| {
        [
            (format!("workspace.canvas.sketch-over.{a}"), 1),
            (format!("workspace.canvas.sketch-over.{b}"), 1),
            (format!("workspace.canvas.sketch-end.{e}"), 1),
            (format!("workspace.canvas.sketch-caption.{e}"), caption),
            (format!("workspace.canvas.sketch-links.{SKETCH}"), 1),
            (format!("workspace.canvas.other-links.{OTHER_KIND}"), 1),
        ]
    };
    let none = std::collections::BTreeMap::new();
    for (kind, caption) in [(None, 0), (Some(&SketchKind(SKETCH) as &'static dyn crate::kinds::DiagramKind), 1)] {
        let (_, recorded, _) = drawn_alone_at(&session, &d, (kind, SKETCH_KINDS), false, 1000.0, &Default::default(), &none);
        for (id, times) in wanted(caption) {
            assert_eq!(count(&recorded, &id), times, "{id} as {:?}", kind.map(|k| k.kind()));
        }
    }
    let asked: Vec<&str> = other_asked_so_far().into_iter().collect();
    assert_eq!(
        asked,
        ["card_extras", "draw_card", "draw_links", "line_caption", "line_ends"],
        "the other kind is asked what it draws, and nothing else"
    );
}

static NO_UIS: &[&dyn crate::notation_ui::NotationUi] = &[];

#[test]
fn a_diagrams_properties_word_what_it_is_of_by_its_notation_else_by_its_kind() {
    in_both_appearances(|theme| {
        let (mut h, d, ..) = sketch_harness();
        h.state_mut().state.theme = theme;
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [d] })).unwrap();
        h.run();
        let word_over = |h: &Harness<'static, Shell>| {
            let field = rect_of(h, "workspace.properties.schema");
            let above = egui::Rect::from_min_max(egui::pos2(field.left() - 1.0, field.top() - 20.0), egui::pos2(field.right(), field.top() - 1.0));
            texts_in(h, above).into_iter().map(|(t, _)| t).collect::<Vec<_>>()
        };
        assert_eq!(word_over(&h), ["Class"], "{theme:?}");
        assert!(painted(&h).iter().any(|t| t == "Diagram · of sales"), "{theme:?}: {:?}", painted(&h));
        h.state_mut().notation_uis = NO_UIS;
        h.run();
        assert_eq!(word_over(&h), ["Package"], "{theme:?}");
    });
}

struct SketchUi(&'static str);

fn sketch_packages(store: &archforge_mof::Store) -> Vec<archforge_mof::Obj> {
    store.alive().filter(|o| store.class_of(*o).ok() == Some(archforge_mof::toy::PACKAGE)).collect()
}

fn sketch_package_of(store: &archforge_mof::Store, selection: Option<archforge_mof::Obj>) -> Option<archforge_mof::Obj> {
    let o = selection?;
    match store.class_of(o).ok()? {
        c if c == archforge_mof::toy::PACKAGE => Some(o),
        c if c == archforge_mof::toy::CLASS => store.container(o).ok().flatten().map(|(p, _)| p),
        _ => None,
    }
}

fn sketch_classes(store: &archforge_mof::Store, pkg: archforge_mof::Obj) -> Vec<archforge_mof::Obj> {
    store
        .list(pkg, archforge_mof::toy::PACKAGE_PACKAGED_ELEMENT)
        .unwrap_or_default()
        .iter()
        .filter_map(archforge_mof::Value::as_ref)
        .filter(|o| store.class_of(*o).ok() == Some(archforge_mof::toy::CLASS))
        .collect()
}

const SKETCH_HELD: &str = "Held by the sketch";

const SKETCH_BROKEN: &str = "Broken";

const SKETCH_FAULTY: &str = "Faulty";

thread_local! {
    static SKETCH_PROBLEMS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static SKETCH_INVALID_ASKED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static SKETCH_TREES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

const SKETCH_HANDS_UP: &str = "Hands up";

const SKETCH_COLOURED: &str = "Coloured";

const SKETCH_COLOURS: [&str; 3] = ["Red", "Green", "Blue"];

const SKETCH_COLOUR_MENU: crate::panels::MenuId = crate::panels::MenuId::of(archforge_mof::toy::INDEX, "sketch.colour");

fn sketch_holds_selection(cx: &crate::cx::Ctx) -> bool {
    cx.session.as_ref().is_some_and(|s| matches!(s.view().selection.as_slice(), [o] if archforge_core::name_of(s.doc(), *o) == SKETCH_HELD))
}

#[derive(Default)]
struct SketchState {
    told: Option<Option<archforge_mof::Uuid>>,
    card: bool,
    drawing: bool,
    menu: bool,
    mark: u8,
    carried: u8,
    replaced: u8,
    closed: Vec<archforge_mof::Uuid>,
    colour: usize,
    beside: bool,
    below: bool,
    job: Option<SketchJob>,
    jobs: u64,
    silent: bool,
}

struct SketchJob {
    number: u64,
    at: f64,
    state: &'static str,
    done: bool,
}

const SKETCH_DEADLINE: f64 = 2.0;

impl archforge_shell_api::notation_ui::NotationState for SketchState {
    fn history_replaced(&mut self) {
        self.replaced += 1;
    }
    fn hand_over(&mut self, next: &mut dyn archforge_shell_api::notation_ui::NotationState) {
        if let Some(next) = <dyn std::any::Any>::downcast_mut::<SketchState>(next) {
            next.carried = std::mem::take(&mut self.carried);
        }
    }
    fn tab_closed(&mut self, diagram: archforge_mof::Uuid) {
        self.closed.push(diagram);
    }
    fn editing(&self) -> bool {
        self.card || self.drawing
    }
    fn holding_keys(&self) -> usize {
        usize::from(self.menu)
    }
}

impl crate::notation_ui::NotationUi for SketchUi {
    fn metamodel(&self) -> u16 {
        archforge_mof::toy::INDEX
    }
    fn is_top(&self, store: &archforge_mof::Store, member: archforge_mof::Obj) -> bool {
        store.class_of(member).ok() == Some(archforge_mof::toy::PACKAGE)
    }
    fn tree(&self, store: &archforge_mof::Store, pkg: archforge_mof::Obj, t: &crate::explorer::Tree<'_>) -> Vec<crate::explorer::Row> {
        SKETCH_TREES.set(SKETCH_TREES.get() + 1);
        let mut under = Vec::new();
        for c in sketch_classes(store, pkg) {
            let label = archforge_core::name_of(store, c);
            let attributes: Vec<archforge_mof::Obj> = store
                .list(c, archforge_mof::toy::CLASS_OWNED_ATTRIBUTE)
                .unwrap_or_default()
                .iter()
                .filter_map(archforge_mof::Value::as_ref)
                .collect();
            let rows: Vec<crate::explorer::Row> = attributes
                .iter()
                .filter_map(|a| {
                    let name = archforge_core::name_of(store, *a);
                    if t.matches(&name) {
                        t.row(*a, 2, "attribute", &crate::ux::icons::LIST, name).map(|r| crate::explorer::Row { muted: true, ..r })
                    } else {
                        None
                    }
                })
                .collect();
            let expandable = if t.filtering() { !rows.is_empty() } else { !attributes.is_empty() };
            if t.matches(&label) || !rows.is_empty() {
                let expanded = expandable && t.open(c);
                under.extend(t.row(c, 1, "class", &crate::ux::icons::TABLE, label).map(|r| crate::explorer::Row {
                    expandable,
                    expanded,
                    draggable: true,
                    ..r
                }));
                if expanded {
                    under.extend(rows);
                }
            }
        }
        let label = archforge_core::name_of(store, pkg);
        let expandable = if t.filtering() { !under.is_empty() } else { !sketch_classes(store, pkg).is_empty() };
        let mut out = Vec::new();
        if t.matches(&label) || !under.is_empty() {
            let expanded = expandable && t.open(pkg);
            out.extend(t.row(pkg, 0, "package", &crate::ux::icons::SCHEMA, label).map(|r| crate::explorer::Row { expandable, expanded, ..r }));
            if expanded {
                out.extend(under);
            }
        }
        out
    }
    fn offers(&self, store: &archforge_mof::Store, selection: Option<archforge_mof::Obj>) -> Vec<crate::notation_ui::Offer> {
        let offer = |key, word: &str| crate::notation_ui::Offer { key, word: word.into() };
        match sketch_package_of(store, selection) {
            Some(_) => vec![offer("class", "Class"), offer("package", "Package")],
            None => vec![offer("package", "Package")],
        }
    }
    fn add(&self, cx: &mut crate::cx::Ctx, key: &str, sel: Option<archforge_mof::Obj>) -> Option<Result<crate::notation_ui::Added, String>> {
        let store = cx.session.as_ref()?.doc();
        let names = |list: Vec<archforge_mof::Obj>| list.into_iter().map(|o| archforge_core::name_of(store, o)).collect::<Vec<_>>();
        let (out, parents) = match key {
            "package" => {
                let name = archforge_shell_api::explorer::fresh_name("Package", names(sketch_packages(store)).into_iter(), false)?;
                (archforge_shell_api::panels::run_cx(cx, "sketch.package.add", serde_json::json!({ "name": name })), Vec::new())
            }
            "class" => {
                let package = sketch_package_of(store, sel)?;
                let name = archforge_shell_api::explorer::fresh_name("Class", names(sketch_classes(store, package)).into_iter(), false)?;
                let id = store.uuid(package).ok()?;
                (
                    archforge_shell_api::panels::run_cx(cx, "sketch.class.add", serde_json::json!({ "package": id.to_string(), "name": name })),
                    vec![id],
                )
            }
            _ => return None,
        };
        Some(
            out.and_then(|v| archforge_mof::Uuid::parse(v["id"].as_str().unwrap_or_default()).ok_or_else(|| "no id".to_string()))
                .map(|id| crate::notation_ui::Added { id, parents }),
        )
    }
    fn open_repair(&self, store: &mut archforge_mof::Store) {
        let mut grow = Vec::new();
        for c in store.alive().filter(|o| store.class_of(*o).ok() == Some(archforge_mof::toy::CLASS)).collect::<Vec<_>>() {
            let rows = store.list(c, archforge_mof::toy::CLASS_OWNED_ATTRIBUTE).unwrap_or_default().len();
            let needed = 24.0 * (1 + rows) as f64;
            for n in archforge_diagram::views_of(store, c).2 {
                let height = match store.get(n, archforge_diagram::node::HEIGHT) {
                    Ok(archforge_mof::Value::Real(h)) => h,
                    _ => needed,
                };
                if height < needed {
                    grow.push((n, needed));
                }
            }
        }
        for (n, height) in grow {
            store.set(n, archforge_diagram::node::HEIGHT, archforge_mof::Value::Real(height)).unwrap();
        }
    }
    fn scope_word(&self, store: &archforge_mof::Store, obj: archforge_mof::Obj) -> Option<String> {
        match store.class_of(obj).ok()? {
            c if c == archforge_mof::toy::PACKAGE => Some("Package".into()),
            c if c == archforge_mof::toy::CLASS => Some("Class".into()),
            _ => None,
        }
    }
    fn rename(&self, store: &archforge_mof::Store, obj: archforge_mof::Obj) -> Option<(&'static str, &'static str)> {
        match store.class_of(obj).ok()? {
            c if c == archforge_mof::toy::PACKAGE => Some(("sketch.package.rename", "package")),
            c if c == archforge_mof::toy::CLASS => Some(("sketch.class.rename", "class")),
            _ => None,
        }
    }
    fn may_be_unnamed(&self, cmd: &str) -> bool {
        cmd == SKETCH_UNNAMED
    }
    fn foldable(&self, store: &archforge_mof::Store, pkg: archforge_mof::Obj) -> Vec<archforge_mof::Obj> {
        std::iter::once(pkg).chain(sketch_classes(store, pkg)).collect()
    }
    fn parents(&self, store: &archforge_mof::Store, o: archforge_mof::Obj) -> Vec<archforge_mof::Obj> {
        std::iter::successors(store.container(o).ok().flatten().map(|(c, _)| c), |c| store.container(*c).ok().flatten().map(|(p, _)| p))
            .filter(|c| store.class_of(*c).ok() != Some(archforge_core::MODEL))
            .collect()
    }
    fn catalogues(&self) -> &'static [crate::i18n::Rows] {
        match self.0 {
            "sketch" => SKETCH_CATALOGUE,
            "second" => SECOND_SKETCH_ROWS,
            _ => &[],
        }
    }
    fn created_classes(&self) -> &'static [archforge_mof::ClassId] {
        &[archforge_mof::toy::PACKAGE, archforge_mof::toy::CLASS, archforge_mof::toy::GENERALIZATION, archforge_mof::toy::ASSOCIATION]
    }
    fn said(&self, _: &[&'static dyn crate::notation_ui::NotationUi], reason: &archforge_engine::Reason) -> Option<String> {
        match reason {
            archforge_engine::Reason::NotA { kind: "sketch", name } => Some(format!("{name} is not drawn in the {}.", self.0)),
            _ => None,
        }
    }
    fn disabled(&self, reason: &str) -> Option<String> {
        (reason == SKETCH_UNAVAILABLE).then(|| format!("The {} has nothing to draw yet.", self.0))
    }
    fn a_kind(&self, kind: &str) -> Option<String> {
        Some(match kind {
            "sketch" => format!("a {}", self.0),
            "package" | "class" => format!("a {kind}"),
            "attribute" | "operation" => format!("an {kind}"),
            _ => return None,
        })
    }
    fn list_heading(&self, class: archforge_mof::ClassId) -> Option<String> {
        (class == archforge_mof::toy::PROPERTY).then(|| format!("Fields of the {}", self.0))
    }
    fn skill_target(&self, kind: archforge_mof::ClassId, _: &str) -> Option<String> {
        (kind == archforge_mof::toy::CLASS).then(|| format!("every class of the {}", self.0))
    }
    fn chat_kind(&self, table: &str) -> Option<crate::notation_ui::ChatKind> {
        Some(match table {
            "sketch_class" => crate::notation_ui::ChatKind::Own("sketched"),
            "sketch_property" => crate::notation_ui::ChatKind::Line,
            "sketch_operation" => crate::notation_ui::ChatKind::Part,
            _ => return None,
        })
    }
    fn chat_count(&self, kind: &str, n: u64) -> Option<String> {
        (kind == "sketched").then(|| format!("{n} drawn in the {}", self.0))
    }
    fn name_limit(&self) -> usize {
        SKETCH_NAME_LIMIT
    }
    fn description_limit(&self) -> usize {
        SKETCH_DESCRIPTION_LIMIT
    }
    fn new_state(&self) -> Box<dyn archforge_shell_api::notation_ui::NotationState> {
        Box::new(SketchState::default())
    }
    fn agent(
        &self,
        cx: &mut crate::cx::Ctx,
        egui: &egui::Context,
        agent: archforge_shell_api::notation_ui::Agent<'_>,
    ) -> Option<Result<serde_json::Value, archforge_engine::CommandError>> {
        let state = cx.notation_states.own_mut::<SketchState>()?;
        let now = egui.input(|i| i.time);
        if let Some(job) = state.job.as_mut().filter(|j| j.state == "pending") {
            if job.done {
                job.state = "ready";
            } else if now - job.at >= SKETCH_DEADLINE {
                job.state = "deadlineExceeded";
            } else {
                egui.request_repaint_after(std::time::Duration::from_secs_f64(SKETCH_DEADLINE - (now - job.at)));
            }
        }
        let archforge_shell_api::notation_ui::Agent::Call { method, params } = agent else { return None };
        if state.silent {
            return None;
        }
        if method == "sketch.job.request" {
            state.jobs += 1;
            state.job = Some(SketchJob { number: state.jobs, at: now, state: "pending", done: false });
            egui.request_repaint_after(std::time::Duration::from_secs_f64(SKETCH_DEADLINE));
            return Some(Ok(serde_json::json!({ "request": state.jobs, "state": "pending" })));
        }
        let asked = params.get("request").and_then(serde_json::Value::as_u64);
        let Some(job) = state.job.as_mut().filter(|j| Some(j.number) == asked) else {
            let expired = archforge_engine::CommandError::new("expiredResult: no such job is held").because(archforge_engine::Reason::ExpiredResult);
            return Some(Err(expired));
        };
        if method == "sketch.job.cancel" && job.state == "pending" {
            job.state = "cancelled";
        }
        Some(Ok(serde_json::json!({ "request": job.number, "state": job.state })))
    }
    fn drop_on(
        &self,
        store: &archforge_mof::Store,
        dragged: archforge_mof::Obj,
        target: archforge_mof::Obj,
    ) -> Option<(&'static str, serde_json::Value)> {
        let class = store.class_of(dragged).ok() == Some(archforge_mof::toy::CLASS);
        let package = store.class_of(target).ok() == Some(archforge_mof::toy::PACKAGE);
        (class && package).then(|| ("sketch.class.move", serde_json::json!({})))
    }
    fn drop_refused(&self, store: &archforge_mof::Store, dragged: archforge_mof::Obj, target: archforge_mof::Obj) -> bool {
        store.container(dragged).ok().flatten().is_some_and(|(owner, _)| owner == target)
    }
    fn problems(
        &self,
        _: &[&'static dyn crate::notation_ui::NotationUi],
        store: &archforge_mof::Store,
        _: archforge_engine::Revision,
        out: &mut Vec<crate::problems::Problem>,
    ) {
        SKETCH_PROBLEMS.set(SKETCH_PROBLEMS.get() + 1);
        let named = store.alive().map(|o| (o, archforge_core::name_of(store, o))).filter(|(_, name)| name.starts_with(SKETCH_FAULTY));
        out.extend(named.map(|(element, name)| crate::problems::Problem { element, text: format!("{name}: {}", crate::i18n::tr("No description")) }));
    }
    fn invalid_stored(&self, store: &archforge_mof::Store) -> Option<archforge_shell_api::notation_ui::Invalid> {
        SKETCH_INVALID_ASKED.with(|n| n.set(n.get() + 1));
        let broken = store.alive().filter(|o| store.class_of(*o).ok() == Some(archforge_mof::toy::CLASS));
        let findings: Vec<crate::problems::Problem> = broken
            .filter(|o| archforge_core::name_of(store, *o).starts_with(SKETCH_BROKEN))
            .map(|element| crate::problems::Problem { element, text: format!("{} breaks a stored rule.", archforge_core::name_of(store, element)) })
            .collect();
        let total = findings.len();
        (total > 0).then(|| archforge_shell_api::notation_ui::Invalid { found: "A broken class found.".into(), findings, total })
    }
    fn problem_holder(&self, store: &archforge_mof::Store, obj: archforge_mof::Obj) -> archforge_mof::Obj {
        match store.class_of(obj).ok() {
            Some(c) if c == archforge_mof::toy::PROPERTY => store.container(obj).ok().flatten().map_or(obj, |(owner, _)| owner),
            _ => obj,
        }
    }
    fn canvas_delete(&self, cx: &mut crate::cx::Ctx, shift: bool) -> bool {
        let held = sketch_holds_selection(cx);
        if held {
            sketch_call(format!("sketch delete {shift}"));
        }
        held
    }
    fn canvas_keys(&self, cx: &mut crate::cx::Ctx, ui: &egui::Ui) -> bool {
        let held = sketch_holds_selection(cx) && ui.input(|i| i.key_pressed(egui::Key::K));
        if held {
            sketch_call("sketch key".into());
        }
        held
    }
    fn consequences(
        &self,
        _: &[&'static dyn crate::notation_ui::NotationUi],
        store: &archforge_mof::Store,
        taken: &archforge_shell_api::explorer::Taken,
    ) -> Vec<String> {
        let attribute =
            |o: &archforge_mof::Obj| store.container(*o).ok().flatten().is_some_and(|(_, p)| p == archforge_mof::toy::CLASS_OWNED_ATTRIBUTE);
        let attributes = taken.along().filter(attribute).count();
        let with = if taken.one() { "it" } else { "them" };
        (attributes > 0).then(|| format!("{attributes} attributes go with {with} in the {}.", self.0)).into_iter().collect()
    }
    fn hands_up(&self, store: &archforge_mof::Store, obj: archforge_mof::Obj) -> bool {
        store.class_of(obj).ok() == Some(archforge_mof::toy::CLASS) && archforge_core::name_of(store, obj) == SKETCH_HANDS_UP
    }
    fn before_removal(
        &self,
        store: &archforge_mof::Store,
        taken: &archforge_shell_api::explorer::Taken,
    ) -> archforge_shell_api::notation_ui::Removal {
        let name = |o: &archforge_mof::Obj| archforge_core::name_of(store, *o);
        let own = |o: &&archforge_mof::Obj| store.class_of(**o).is_ok_and(|c| c.metamodel() == self.metamodel());
        let objs: Vec<archforge_mof::Obj> = taken.objs.iter().filter(own).copied().collect();
        if objs.is_empty() {
            return Default::default();
        }
        archforge_shell_api::notation_ui::Removal {
            along: Vec::new(),
            went: objs.iter().map(|o| format!("{} in the {}", name(o), self.0)).collect(),
            after: Some(format!("the {} saw {} go", self.0, objs.len())),
            handed_up: objs.iter().filter(|o| name(o) == SKETCH_HANDS_UP).map(|o| format!("{} hands up in the {}.", name(o), self.0)).collect(),
        }
    }
    fn removed_text(&self, what: &str, removal: &archforge_shell_api::notation_ui::Removal) -> String {
        format!("{what} gone from the {} with {} named", self.0, removal.went.len())
    }
    fn canvas_overlay(&self, _: &mut crate::cx::Ctx, _: &mut egui::Ui, _: crate::notation_ui::Layer, _: &crate::notation_ui::Overlaid<'_>) {}
    fn entry(&self, store: &archforge_mof::Store, o: archforge_mof::Obj) -> Option<archforge_shell_api::notation_ui::Entry> {
        let owner = store.container(o).ok().flatten().map(|(c, _)| archforge_core::name_of(store, c)).unwrap_or_default();
        let (icon, order, kind) = match store.class_of(o).ok()? {
            c if c == archforge_mof::toy::CLASS => (&crate::ux::icons::TABLE, 2, "Class"),
            c if c == archforge_mof::toy::PROPERTY => (&crate::ux::icons::LIST, 3, "Attribute"),
            _ => return None,
        };
        Some(archforge_shell_api::notation_ui::Entry {
            icon,
            order,
            label: archforge_core::name_of(store, o),
            detail: archforge_shell_api::notation_ui::Detail::new(kind.into(), owner),
        })
    }
    fn words(&self, store: &archforge_mof::Store, o: archforge_mof::Obj) -> Option<crate::notation_ui::Words> {
        Some(crate::notation_ui::Words {
            kind: "Class · sketch".into(),
            word: "Class".into(),
            this: "This class".into(),
            on_this: "On this class · {n}".into(),
            name: archforge_core::name_of(store, o),
        })
    }
    fn words_on(&self, store: &archforge_mof::Store, o: archforge_mof::Obj, open: Option<archforge_mof::Obj>) -> Option<crate::notation_ui::Words> {
        let mut words = self.words(store, o)?;
        let shown = |d| archforge_diagram::views_of(store, o).2.into_iter().any(|n| archforge_diagram::diagram_of(store, n) == Some(d));
        if open.is_some_and(|d| !shown(d)) {
            words.kind = "Class · sketch · not on this diagram".into();
        }
        Some(words)
    }
    fn selection_moved(&self, cx: &mut crate::cx::Ctx, subject: Option<archforge_mof::Uuid>) {
        if let Some(state) = cx.notation_states.own_mut::<SketchState>() {
            state.told = Some(subject);
        }
    }
    fn properties_in_place(&self, cx: &mut crate::cx::Ctx, ui: &mut egui::Ui, p: &crate::ux::Palette, r: egui::Rect, y: f32) -> bool {
        let Some(session) = cx.session.as_ref() else { return false };
        let (store, selection) = (session.doc(), &session.view().selection);
        if selection.len() < 2 || !selection.iter().all(|o| store.class_of(*o).ok() == Some(archforge_mof::toy::CLASS)) {
            return false;
        }
        let row = egui::Rect::from_min_size(egui::pos2(r.left() + 16.0, r.top() + y), egui::vec2(r.width() - 32.0, 24.0));
        let text = format!("{} classes", selection.len());
        let _ = crate::panels::control_cx(cx, ui, "workspace.properties.sketch.selection", "row", row, true).accessible_name(&text);
        crate::ux::text(&ui.painter().clone(), row.min, &text, crate::ux::types::UI, p.text, None);
        true
    }
    fn body(&self, cx: &mut crate::cx::Ctx, ui: &mut egui::Ui, p: &crate::ux::Palette, r: egui::Rect, y: f32, subject: &crate::panels::Subject) {
        let attributes = cx
            .session
            .as_ref()
            .and_then(|s| {
                let store = s.doc();
                Some(
                    store
                        .list(subject.obj?, archforge_mof::toy::CLASS_OWNED_ATTRIBUTE)
                        .ok()?
                        .iter()
                        .filter_map(archforge_mof::Value::as_ref)
                        .map(|a| archforge_core::name_of(store, a))
                        .collect::<Vec<_>>(),
                )
            })
            .unwrap_or_default();
        let y = crate::panels::section_cx(cx, ui, p, r, y, "Attributes", None).unwrap_or(y + 50.0);
        for (i, a) in attributes.iter().enumerate() {
            let row = egui::Rect::from_min_size(egui::pos2(r.left() + 16.0, y + i as f32 * 28.0), egui::vec2(r.width() - 32.0, 24.0));
            let _ = crate::panels::control_cx(cx, ui, &format!("workspace.properties.sketch.attribute.{i}"), "row", row, true).accessible_name(a);
            crate::ux::text(&ui.painter().clone(), row.min, a, crate::ux::types::UI, p.text, None);
        }
        let at = egui::pos2(r.left() + 16.0, y + attributes.len() as f32 * 28.0 + 8.0);
        crate::panels::name_field_cx(cx, ui, p, at, r.width() - 32.0, subject, "sketch.class.rename", "class");
        if subject.obj.zip(cx.session.as_ref()).is_some_and(|(o, s)| archforge_core::name_of(s.doc(), o) == SKETCH_COLOURED) {
            sketch_colour(cx, ui, p, at + egui::vec2(0.0, 17.0 + crate::panels::FIELD + 12.0), r.width() - 32.0);
        }
    }
}

fn sketch_colour(cx: &mut crate::cx::Ctx, ui: &mut egui::Ui, p: &crate::ux::Palette, at: egui::Pos2, width: f32) {
    use archforge_shell_api::panels::{check_cx, menu_cx, select_field_cx};
    let Some((colour, mut beside, mut below)) = cx.notation_states.own::<SketchState>().map(|s| (s.colour, s.beside, s.below)) else { return };
    let half = width / 2.0 - 8.0;
    let field = select_field_cx(cx, ui, p, at, half, SKETCH_COLOUR, "Colour", SKETCH_COLOURS[colour], SKETCH_COLOUR_MENU);
    check_cx(cx, ui, p, egui::pos2(field.right() + 16.0, field.center().y - 8.0), "workspace.properties.sketch.beside", "Beside", &mut beside);
    check_cx(cx, ui, p, egui::pos2(at.x, field.bottom() + 12.0), "workspace.properties.sketch.below", "Below", &mut below);
    let open = cx.panels.menu == Some(SKETCH_COLOUR_MENU);
    let picked = if open { menu_cx(cx, ui, p, field, SKETCH_COLOUR, &SKETCH_COLOURS.map(String::from)) } else { None };
    if let Some(state) = cx.notation_states.own_mut::<SketchState>() {
        (state.beside, state.below) = (beside, below);
        state.colour = picked.unwrap_or(state.colour);
    }
}

const SKETCH_COLOUR: &str = "workspace.properties.sketch.colour";

fn coloured(theme: ThemeKind) -> Harness<'static, Shell> {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
    {
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let package = id(s.execute("sketch.package.add", &serde_json::json!({ "name": "Paints" })).unwrap().value);
        let class = id(s.execute("sketch.class.add", &serde_json::json!({ "package": package, "name": SKETCH_COLOURED })).unwrap().value);
        s.execute("view.select", &serde_json::json!({ "ids": [class] })).unwrap();
    }
    h.run();
    focus_on(&mut h, SKETCH_COLOUR);
    assert_eq!(h.state().panels.menu, None, "{theme:?}: the menu starts shut");
    h
}

fn sketch_colour_state(h: &Harness<'static, Shell>) -> (&'static str, bool, bool) {
    let state = h.state().notation_states.own::<SketchState>().unwrap();
    (SKETCH_COLOURS[state.colour], state.beside, state.below)
}

fn menu_keys(h: &Harness<'static, Shell>) -> (Option<usize>, Option<String>) {
    let reached = h.state().panels.menu_reached.as_ref().filter(|(of, _)| of == SKETCH_COLOUR).map(|(_, i)| *i);
    (reached, focused(h))
}

#[test]
fn a_selects_open_menu_keeps_the_arrows_and_enter() {
    use egui::{Key, Modifiers};
    let colour = Some(SKETCH_COLOUR.to_string());
    in_both_appearances(|theme| {
        let mut h = coloured(theme);
        key(&mut h, Key::Enter, Modifiers::NONE);
        assert_eq!(h.state().panels.menu, Some(SKETCH_COLOUR_MENU), "{theme:?}: Enter opens the menu");
        assert_eq!(menu_keys(&h), (None, colour.clone()), "{theme:?}: no row reached yet, the keyboard on the select");
        key(&mut h, Key::ArrowDown, Modifiers::NONE);
        assert_eq!(menu_keys(&h), (Some(0), colour.clone()), "{theme:?}: the first Arrow Down reaches Red");
        key(&mut h, Key::ArrowRight, Modifiers::NONE);
        assert_eq!(menu_keys(&h), (Some(0), colour.clone()), "{theme:?}: Arrow Right moves neither the row nor the keyboard");
        key(&mut h, Key::ArrowDown, Modifiers::NONE);
        assert_eq!(menu_keys(&h), (Some(1), colour.clone()), "{theme:?}: the next Arrow Down reaches Green");
        key(&mut h, Key::Enter, Modifiers::NONE);
        assert_eq!(h.state().panels.menu, None, "{theme:?}: Enter closes the menu");
        assert_eq!(sketch_colour_state(&h), ("Green", false, false), "{theme:?}: Enter picks Green, neither check box ticked");
        assert_eq!(focused(&h), colour, "{theme:?}: the keyboard stays on the select");
        for (arrow, to) in [(Key::ArrowDown, "below"), (Key::ArrowRight, "beside")] {
            focus_on(&mut h, SKETCH_COLOUR);
            key(&mut h, arrow, Modifiers::NONE);
            let to = format!("workspace.properties.sketch.{to}");
            assert_eq!(focused(&h), Some(to), "{theme:?}: shut, {arrow:?} moves the keyboard");
        }
        assert_eq!(sketch_colour_state(&h), ("Green", false, false), "{theme:?}: and changes nothing");
    });
}

#[test]
fn arrow_up_at_a_selects_first_row_stays_there() {
    let colour = Some(SKETCH_COLOUR.to_string());
    in_both_appearances(|theme| {
        let mut h = coloured(theme);
        h.state_mut().notation_states.own_mut::<SketchState>().unwrap().colour = 2;
        for k in [egui::Key::Enter, egui::Key::ArrowDown] {
            h.key_down_modifiers(egui::Modifiers::NONE, k);
            h.key_up_modifiers(egui::Modifiers::NONE, k);
            h.step();
        }
        h.run();
        assert_eq!(menu_keys(&h), (Some(0), colour.clone()), "{theme:?}: Arrow Down right after Enter reaches Red");
        for _ in 0..2 {
            key(&mut h, egui::Key::ArrowUp, egui::Modifiers::NONE);
            assert_eq!(menu_keys(&h), (Some(0), colour.clone()), "{theme:?}: Arrow Up at Red stays on Red, the keyboard on the select");
        }
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!((h.state().panels.menu, sketch_colour_state(&h)), (None, ("Red", false, false)), "{theme:?}: Enter picks Red");
        assert_eq!(focused(&h), colour, "{theme:?}: the keyboard stays on the select");
    });
}

#[test]
fn escape_closes_a_selects_menu_back_onto_it() {
    in_both_appearances(|theme| {
        let mut h = coloured(theme);
        let before = (written(&h), h.state().session.as_ref().unwrap().view().selection.clone());
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!(h.state().panels.menu, None, "{theme:?}: Escape closes the menu");
        assert_eq!(sketch_colour_state(&h), ("Red", false, false), "{theme:?}: nothing picked, nothing ticked");
        assert_eq!((written(&h), h.state().session.as_ref().unwrap().view().selection.clone()), before, "{theme:?}: nothing else changed");
        assert_eq!(focused(&h).as_deref(), Some(SKETCH_COLOUR), "{theme:?}: the keyboard is back on the select");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!(focused(&h), None, "{theme:?}: shut, Escape lets the select go, as before");
    });
}

static SKETCH_UIS: &[&dyn crate::notation_ui::NotationUi] = &[&WordsUi, &SketchUi("sketch")];

static FIRST_SKETCH: SketchUi = SketchUi("first");
static SECOND_SKETCH: SketchUi = SketchUi("second");
static TWO_SKETCH_UIS: &[&dyn crate::notation_ui::NotationUi] = &[&FIRST_SKETCH, &SECOND_SKETCH];

static SKETCH_CATALOGUE: &[crate::i18n::Rows] = &[
    crate::i18n::Rows {
        code: "en",
        catalogue: "sketch.tsv",
        text: "str\t\tSketch\tSketch\nstr\taccess\tmodel.sketch-class\tC\nstr\taccess\tmodel.sketch-inherit\tI\n",
    },
    crate::i18n::Rows {
        code: "de",
        catalogue: "sketch-de.tsv",
        text: "# Provenance: translated by an AI model, Claude Opus 5.5 (claude-opus-5-5), on 2026-10-27, from the meaning of the English source in en.tsv; screened by the catalogue screen test; not yet reviewed by a native speaker. Rows added later carry their provenance in their own commit. The words for what the metamodel names (AR-361) were translated by the same model on 2026-11-10, likewise from the English source; they are not yet reviewed by a native speaker either.\nstr\t\tSketch\tSkizze\nstr\taccess\tmodel.sketch-class\tC\nstr\taccess\tmodel.sketch-inherit\tI\n",
    },
    crate::i18n::Rows {
        code: "es",
        catalogue: "sketch-es.tsv",
        text: "# Provenance: translated by an AI model, Claude Opus 5.5 (claude-opus-5-5), on 2026-10-27, from the meaning of the English source in en.tsv; screened by the catalogue screen test; not yet reviewed by a native speaker. Rows added later carry their provenance in their own commit. The words for what the metamodel names (AR-361) were translated by the same model on 2026-11-10, likewise from the English source; they are not yet reviewed by a native speaker either.\nstr\t\tSketch\tBoceto\nstr\taccess\tmodel.sketch-class\tC\nstr\taccess\tmodel.sketch-inherit\tI\n",
    },
    crate::i18n::Rows {
        code: "fr",
        catalogue: "sketch-fr.tsv",
        text: "# Provenance: translated by an AI model, Claude Opus 5.5 (claude-opus-5-5), on 2026-10-27, from the meaning of the English source in en.tsv; screened by the catalogue screen test; not yet reviewed by a native speaker. Rows added later carry their provenance in their own commit. The words for what the metamodel names (AR-361) were translated by the same model on 2026-11-10, likewise from the English source; they are not yet reviewed by a native speaker either.\nstr\t\tSketch\tCroquis\nstr\taccess\tmodel.sketch-class\tC\nstr\taccess\tmodel.sketch-inherit\tI\n",
    },
    crate::i18n::Rows {
        code: "pt-PT",
        catalogue: "sketch-pt-PT.tsv",
        text: "# Provenance: translated by an AI model, Claude Opus 5.5 (claude-opus-5-5), on 2026-10-27, from the meaning of the English source in en.tsv; screened by the catalogue screen test; not yet reviewed by a native speaker. Rows added later carry their provenance in their own commit. The words for what the metamodel names (AR-361) were translated by the same model on 2026-11-10, likewise from the English source; they are not yet reviewed by a native speaker either.\nstr\t\tSketch\tEsboço\nstr\taccess\tmodel.sketch-class\tC\nstr\taccess\tmodel.sketch-inherit\tI\n",
    },
    crate::i18n::Rows {
        code: "ja",
        catalogue: "sketch-ja.tsv",
        text: "# Provenance: translated by an AI model, Claude Opus 5.5 (claude-opus-5-5), on 2026-10-27, from the meaning of the English source in en.tsv; screened by the catalogue screen test; not yet reviewed by a native speaker. Rows added later carry their provenance in their own commit. The words for what the metamodel names (AR-361) were translated by the same model on 2026-11-10, likewise from the English source; they are not yet reviewed by a native speaker either.\nstr\t\tSketch\tスケッチ\nstr\taccess\tmodel.sketch-class\tC\nstr\taccess\tmodel.sketch-inherit\tI\n",
    },
    crate::i18n::Rows {
        code: "zh-Hans",
        catalogue: "sketch-zh-Hans.tsv",
        text: "# Provenance: translated by an AI model, Claude Opus 5.5 (claude-opus-5-5), on 2026-10-27, from the meaning of the English source in en.tsv; screened by the catalogue screen test; not yet reviewed by a native speaker. Rows added later carry their provenance in their own commit. The words for what the metamodel names (AR-361) were translated by the same model on 2026-11-10, likewise from the English source; they are not yet reviewed by a native speaker either.\nstr\t\tSketch\t草图\nstr\taccess\tmodel.sketch-class\tC\nstr\taccess\tmodel.sketch-inherit\tI\n",
    },
];

static SECOND_SKETCH_ROWS: &[crate::i18n::Rows] = &[
    crate::i18n::Rows { code: "en", catalogue: "second-sketch.tsv", text: "str\t\tSecond sketch\tSecond sketch\n" },
    crate::i18n::Rows { code: "de", catalogue: "second-sketch-de.tsv", text: "str\t\tSecond sketch\tZweite Skizze\n" },
];

const SECOND_KINDS: &str = "second.kinds";

const SKETCH_POPOVER: &str = "sketch.kinds";

static SECOND_SKETCH_KINDS: [SketchKind; 2] = [SketchKind("test.second"), SketchKind("test.third")];

static SKETCH_SCREENS: archforge_shell_api::screens::ScreensRegistry = archforge_shell_api::screens::ScreensRegistry::new(&[
    archforge_shell_api::screens::ScreensPart { ui: &FIRST_SKETCH, kinds: &[&SketchKind(SKETCH)] },
    archforge_shell_api::screens::ScreensPart { ui: &SECOND_SKETCH, kinds: &[&SECOND_SKETCH_KINDS[0], &SECOND_SKETCH_KINDS[1]] },
]);

#[test]
fn a_screens_registry_lists_its_parts_notations_kinds_and_catalogues_in_order() {
    let parts = SKETCH_SCREENS.parts();
    assert_eq!(parts.len(), 2);
    let uis = SKETCH_SCREENS.notation_uis();
    let first: &dyn crate::notation_ui::NotationUi = &FIRST_SKETCH;
    let second: &dyn crate::notation_ui::NotationUi = &SECOND_SKETCH;
    assert_eq!(uis.len(), 2, "one notation for each part");
    assert!(std::ptr::addr_eq(uis[0], first) && std::ptr::addr_eq(uis[1], second), "the parts' notations, in the parts' order");
    assert!(std::ptr::addr_eq(parts[0].ui, first) && std::ptr::addr_eq(parts[1].ui, second));
    let kinds: Vec<&str> = SKETCH_SCREENS.kinds().iter().map(|k| k.kind()).collect();
    assert_eq!(kinds, [SKETCH, "test.second", "test.third"]);
    let tables: Vec<Vec<&str>> = SKETCH_SCREENS.catalogues().map(|t| t.iter().map(|r| r.catalogue).collect()).collect();
    assert_eq!(tables, [vec![], vec!["second-sketch.tsv", "second-sketch-de.tsv"]]);
    assert!(std::ptr::eq(SKETCH_SCREENS.notation_uis(), uis), "made once");
    assert!(std::ptr::eq(SKETCH_SCREENS.kinds(), SKETCH_SCREENS.kinds()), "made once");
}

#[test]
fn a_shell_takes_its_notations_kinds_states_and_catalogues_from_the_screens_parts_it_is_given() {
    let shell = Shell::new(Services::default(), NOTATIONS, &SKETCH_SCREENS);
    assert!(std::ptr::eq(shell.notation_uis, SKETCH_SCREENS.notation_uis()), "the parts' notations");
    let kinds: Vec<&str> = shell.kinds.iter().map(|k| k.kind()).collect();
    assert_eq!(kinds, [SKETCH, "test.second", "test.third"], "the parts' kinds");
    assert!(shell.notation_states.own::<SketchState>().is_some(), "the sketch keeps its state");
    let row = "Second sketch";
    crate::i18n::set_language("de");
    let said = crate::i18n::tr(row);
    crate::i18n::set_language("en");
    assert_eq!(said, "Zweite Skizze", "the second sketch's catalogue is registered");
}

const SKETCH_NAME_LIMIT: usize = 40;
const SKETCH_DESCRIPTION_LIMIT: usize = 100;

const SKETCH_UNAVAILABLE: &str = "nothing to draw";

const SKETCH_UNNAMED: &str = "sketch.link.rename";

#[test]
fn the_refusal_words_ask_the_notations_the_shell_registered() {
    use archforge_engine::{CommandError, EngineError, Reason};
    let (mut h, ..) = sketch_harness();
    let failed = |reason| EngineError::Failed { id: "sketch.class.add".into(), error: CommandError::new("refused in English").because(reason) };
    let refusals = || {
        [
            failed(Reason::NotA { kind: "sketch", name: "Party".into() }),
            failed(Reason::NameTaken { kind: "sketch", name: "Party".into() }),
            EngineError::Disabled { id: "sketch.draw".into(), reason: SKETCH_UNAVAILABLE },
        ]
    };
    let said = h.state_mut().cx(|cx| refusals().map(|e| crate::panels::refusal(cx.notation_uis, &e)));
    assert_eq!(said, ["Party is not drawn in the sketch.", "There is a sketch named Party already.", "The sketch has nothing to draw yet."]);
    let none: &[&'static dyn crate::notation_ui::NotationUi] = &[];
    let alone = refusals().map(|e| crate::panels::refusal(none, &e));
    assert_eq!(alone, ["Refused in English.", "Refused in English.", "Nothing to draw."]);
}

#[test]
fn an_empty_name_is_refused_by_the_notations_the_shell_registered() {
    crate::i18n::set_language("en");
    let mut shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
    shell.notation_uis = SKETCH_UIS;
    assert!(!shell.cx(|cx| archforge_shell_api::panels::refuse_empty_name_cx(cx, SKETCH_UNNAMED, "  ")), "the sketch may leave its element unnamed");
    assert_eq!(shell.panels.notice, None);
    assert!(shell.cx(|cx| archforge_shell_api::panels::refuse_empty_name_cx(cx, "sketch.class.rename", "  ")), "a class is never unnamed");
    assert_eq!(shell.panels.notice.take().as_deref(), Some("A name can't be empty."));
    assert!(!shell.cx(|cx| archforge_shell_api::panels::refuse_empty_name_cx(cx, WORDED_UNNAMED, "  ")), "the worded notation's own may go unnamed");
    only_what_every_notation_is_asked();
    shell.notation_uis = &[];
    assert!(shell.cx(|cx| archforge_shell_api::panels::refuse_empty_name_cx(cx, SKETCH_UNNAMED, "  ")), "the sketch is not this shell's");
    assert_eq!(shell.panels.notice.take().as_deref(), Some("A name can't be empty."));
}

#[test]
fn chats_counts_ask_the_notations_the_shell_registered() {
    use crate::chat_store::{Anchor, AnchorRole, ToolFacts, ToolStatus};
    use crate::chat_words::{counted, tool_words};
    crate::i18n::set_language("en");
    let at =
        |n: u8, role: AnchorRole, metaclass: &str| Anchor { element: archforge_mof::Uuid([n; 16]), role, metaclass: metaclass.into(), name: None };
    let read = |anchors: Vec<Anchor>| ToolFacts {
        tool: "engine.execute".into(),
        command: Some("sketch.class.list".into()),
        detail: None,
        status: ToolStatus::Done,
        changed_model: false,
        element_count: None,
        anchors,
    };
    let none: &[&'static dyn crate::notation_ui::NotationUi] = &[];
    let mut named: Vec<Anchor> = (1..=3).map(|n| at(n, AnchorRole::Read, "sketch_class")).collect();
    named.extend((4..=5).map(|n| at(n, AnchorRole::Read, "sketch_property")));
    named.extend((6..=9).map(|n| at(n, AnchorRole::Read, "sketch_operation")));
    assert_eq!(tool_words(SKETCH_UIS, &read(named.clone())).0, "Read 3 drawn in the sketch, 2 lines");
    assert_eq!(tool_words(none, &read(named)).0, "Read 4 elements, 3 elements");
    assert!(!counted(SKETCH_UIS, "sketch_operation") && counted(none, "sketch_operation"));
    let mut added = read(vec![at(1, AnchorRole::Target, "sketch_class")]);
    (added.command, added.changed_model) = (Some("sketch.class.add".into()), true);
    assert_eq!(tool_words(SKETCH_UIS, &added).0, "Added 1 drawn in the sketch");
    added.anchors.push(at(2, AnchorRole::Target, "sketch_class"));
    assert_eq!(tool_words(SKETCH_UIS, &added).0, "Added 2 drawn in the sketch");
    added.anchors.push(at(3, AnchorRole::Target, "sketch_property"));
    assert_eq!(tool_words(SKETCH_UIS, &added).0, "Added 3 elements");
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    h.state_mut().notation_uis = SKETCH_UIS;
    ask_in_chat(&mut h, "What is on the diagram?");
    let diagram = h.state().canvas.active.unwrap();
    crate::chat_fixture::call(
        h.state_mut(),
        "engine.execute",
        serde_json::json!({ "command": "diagram.get", "params": { "diagram": diagram.to_string() } }),
    )
    .unwrap();
    h.run();
    assert!(painted(&h).iter().any(|t| t.contains("drawn in the sketch")), "{:?}", painted(&h));
    let order = crate::chat_fixture::element(h.state(), archforge_mof::toy::CLASS, "Order").unwrap();
    let total = crate::chat_fixture::element(h.state(), archforge_mof::toy::OPERATION, "total").unwrap();
    let answer = crate::chat_fixture::call(
        h.state_mut(),
        "engine.execute",
        serde_json::json!({ "command": "sketch.class.get", "params": { "class": order.to_string() } }),
    )
    .unwrap();
    assert!(answer.to_string().contains(&total.to_string()), "the answer names Order's operation: {answer}");
    h.run();
    let facts = kept_chat(&h, &rig)
        .messages
        .iter()
        .rev()
        .find_map(|m| if let crate::chat_store::StoredBody::Tool(f) = &m.body { Some(f.clone()) } else { None })
        .unwrap();
    let kept = facts.anchors.iter().filter(|a| a.role == AnchorRole::Read).count();
    assert!(kept > 0 && facts.anchors.iter().all(|a| a.element != total && a.metaclass != "sketch_operation"), "{facts:?}");
    assert_eq!(facts.element_count, Some(u32::try_from(kept).unwrap()), "{facts:?}");
    chat_event(&mut h, &rig, crate::chat::ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
    let at = rect_of(&h, "workspace.chat.allow-changes").center();
    click(&mut h, at);
    ask_in_chat(&mut h, "Describe Customer");
    let customer = crate::chat_fixture::element(h.state(), archforge_mof::toy::CLASS, "Customer").unwrap();
    crate::chat_fixture::call(
        h.state_mut(),
        "engine.execute",
        serde_json::json!({ "command": "element.describe", "params": { "element": customer.to_string(), "text": "A buyer" } }),
    )
    .unwrap();
    h.run();
    chat_event(&mut h, &rig, crate::chat::ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
    let changes = kept_chat(&h, &rig).ends.last().unwrap().1.clone().unwrap();
    let mut listed: Vec<String> = changes.changed.iter().map(|e| e.metaclass.clone()).collect();
    listed.sort();
    assert_eq!(listed, ["sketch_class", "sketch_comment"]);
    only_what_every_notation_is_asked();
}

struct WordsUi;

const WORDED_ASSOCIATION: &str = "a worded association";

const WORDED_LITERALS: &str = "The words want a literal.";

const WORDED_ROW: &str = "A worded row";

static WORDED_CATALOGUES: &[crate::i18n::Rows] = &[
    crate::i18n::Rows { code: "en", catalogue: "words/en.tsv", text: "str\t\tA worded row\tA worded row\n" },
    crate::i18n::Rows { code: "de", catalogue: "words/de.tsv", text: "str\t\tA worded row\tEine Wortzeile\n" },
    crate::i18n::Rows { code: "es", catalogue: "words/es.tsv", text: "str\t\tA worded row\tA worded row\n" },
    crate::i18n::Rows { code: "fr", catalogue: "words/fr.tsv", text: "str\t\tA worded row\tA worded row\n" },
    crate::i18n::Rows { code: "pt-PT", catalogue: "words/pt-PT.tsv", text: "str\t\tA worded row\tA worded row\n" },
    crate::i18n::Rows { code: "ja", catalogue: "words/ja.tsv", text: "str\t\tA worded row\tA worded row\n" },
    crate::i18n::Rows { code: "zh-Hans", catalogue: "words/zh-Hans.tsv", text: "str\t\tA worded row\tA worded row\n" },
];

thread_local! {
    static WORDS_ASKED: std::cell::RefCell<std::collections::BTreeSet<&'static str>> =
        const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

fn words_asked(method: &'static str) {
    WORDS_ASKED.with_borrow_mut(|asked| asked.insert(method));
}

const EVERY_NOTATION_ASKS: &[&str] = &[
    "a_kind",
    "canvas_delete",
    "canvas_keys",
    "canvas_overlay",
    "catalogues",
    "chat_kind",
    "created_classes",
    "disabled",
    "invalid_stored",
    "is_top",
    "may_be_unnamed",
    "new_state",
    "offers at the root",
    "open_repair",
    "problems",
    "properties_in_place",
    "said",
    "selection_moved",
];

fn only_what_every_notation_is_asked() {
    let asked = WORDS_ASKED.with_borrow(Clone::clone);
    let wrong: Vec<&str> = asked.into_iter().filter(|m| !EVERY_NOTATION_ASKS.contains(m)).collect();
    assert!(wrong.is_empty(), "the worded notation was asked what only an element's own notation is asked: {wrong:?}");
}

fn only_what_every_kind_and_notation_is_asked() {
    only_what_every_kind_is_asked();
    only_what_every_notation_is_asked();
}

const WORDED_UNNAMED: &str = "words.thing.rename";

impl crate::notation_ui::NotationUi for WordsUi {
    fn metamodel(&self) -> u16 {
        u16::MAX
    }
    fn is_top(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> bool {
        words_asked("is_top");
        false
    }
    fn tree(&self, _: &archforge_mof::Store, _: archforge_mof::Obj, _: &crate::explorer::Tree<'_>) -> Vec<crate::explorer::Row> {
        words_asked("tree");
        Vec::new()
    }
    fn offers(&self, _: &archforge_mof::Store, selection: Option<archforge_mof::Obj>) -> Vec<crate::notation_ui::Offer> {
        match selection {
            None => {
                words_asked("offers at the root");
                Vec::new()
            }
            Some(_) => {
                words_asked("offers");
                vec![crate::notation_ui::Offer { key: "words.thing", word: "Worded thing".into() }]
            }
        }
    }
    fn add(&self, _: &mut crate::cx::Ctx, _: &str, _: Option<archforge_mof::Obj>) -> Option<Result<crate::notation_ui::Added, String>> {
        words_asked("add");
        Some(Err("The words add nothing.".into()))
    }
    fn rename(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<(&'static str, &'static str)> {
        words_asked("rename");
        Some((WORDED_UNNAMED, "words"))
    }
    fn rename_refusal(&self, _: &archforge_mof::Store, _: archforge_mof::Obj, _: &str) -> Option<String> {
        words_asked("rename_refusal");
        Some("The words keep their name.".into())
    }
    fn consequences(
        &self,
        _: &[&'static dyn crate::notation_ui::NotationUi],
        _: &archforge_mof::Store,
        _: &archforge_shell_api::explorer::Taken,
    ) -> Vec<String> {
        words_asked("consequences");
        vec!["A worded thing goes with it.".into()]
    }
    fn inside(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<archforge_shell_api::notation_ui::Inside> {
        words_asked("inside");
        Some(archforge_shell_api::notation_ui::Inside {
            word: "Worded inside".into(),
            heading: "Words".into(),
            kinds: Vec::new(),
            refused: Vec::new(),
            split: None,
        })
    }
    fn add_inside(&self, _: &mut crate::cx::Ctx, _: &str, _: archforge_mof::Obj) -> Option<Result<archforge_mof::Uuid, String>> {
        words_asked("add_inside");
        Some(Err("The words make nothing inside.".into()))
    }
    fn remove_refusal(&self, _: &[&'static dyn crate::notation_ui::NotationUi], _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<String> {
        words_asked("remove_refusal");
        Some("The words keep it.".into())
    }
    fn hands_up(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> bool {
        words_asked("hands_up");
        true
    }
    fn before_removal(&self, _: &archforge_mof::Store, _: &archforge_shell_api::explorer::Taken) -> archforge_shell_api::notation_ui::Removal {
        words_asked("before_removal");
        archforge_shell_api::notation_ui::Removal {
            went: vec!["a worded thing".into()],
            after: Some("the words saw it go".into()),
            ..Default::default()
        }
    }
    fn removed_text(&self, what: &str, _: &archforge_shell_api::notation_ui::Removal) -> String {
        words_asked("removed_text");
        format!("{what} gone from the words")
    }
    fn drop_refused(&self, _: &archforge_mof::Store, _: archforge_mof::Obj, _: archforge_mof::Obj) -> bool {
        words_asked("drop_refused");
        true
    }
    fn drop_on(&self, _: &archforge_mof::Store, _: archforge_mof::Obj, _: archforge_mof::Obj) -> Option<(&'static str, serde_json::Value)> {
        words_asked("drop_on");
        Some(("words.thing.move", serde_json::Value::Null))
    }
    fn run_drop(&self, _: &mut crate::cx::Ctx, _: &'static str, _: serde_json::Value) -> Result<(), String> {
        words_asked("run_drop");
        Err("The words move nothing.".into())
    }
    fn no_skills(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<String> {
        words_asked("no_skills");
        Some("The words take no skills.".into())
    }
    fn skill_target(&self, _: archforge_mof::ClassId, _: &str) -> Option<String> {
        words_asked("skill_target");
        Some("every worded thing".into())
    }
    fn has_children(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> bool {
        words_asked("has_children");
        true
    }
    fn foldable(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Vec<archforge_mof::Obj> {
        words_asked("foldable");
        Vec::new()
    }
    fn parents(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Vec<archforge_mof::Obj> {
        words_asked("parents");
        Vec::new()
    }
    fn entry(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<archforge_shell_api::notation_ui::Entry> {
        words_asked("entry");
        Some(archforge_shell_api::notation_ui::Entry {
            icon: &crate::ux::icons::BUBBLE,
            order: 9,
            label: "Worded".into(),
            detail: archforge_shell_api::notation_ui::Detail::new("Words".into(), String::new()),
        })
    }
    fn shown(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<archforge_mof::Obj> {
        words_asked("shown");
        None
    }
    fn problems(
        &self,
        _: &[&'static dyn crate::notation_ui::NotationUi],
        _: &archforge_mof::Store,
        _: archforge_engine::Revision,
        _: &mut Vec<archforge_shell_api::notation_ui::Problem>,
    ) {
        words_asked("problems");
    }
    fn invalid_stored(&self, _: &archforge_mof::Store) -> Option<archforge_shell_api::notation_ui::Invalid> {
        words_asked("invalid_stored");
        None
    }
    fn problem_holder(&self, store: &archforge_mof::Store, obj: archforge_mof::Obj) -> archforge_mof::Obj {
        words_asked("problem_holder");
        archforge_core::skills::model_of(store).unwrap_or(obj)
    }
    fn words(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<crate::notation_ui::Words> {
        words_asked("words");
        Some(crate::notation_ui::Words {
            kind: "Worded".into(),
            word: "Worded".into(),
            this: "This worded thing".into(),
            on_this: "On this worded thing · {n}".into(),
            name: "Worded".into(),
        })
    }
    fn unnamed(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<String> {
        words_asked("unnamed");
        Some("Unworded".into())
    }
    fn unnamed_in_full(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<String> {
        words_asked("unnamed_in_full");
        Some("Unworded in full".into())
    }
    fn heading(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<String> {
        words_asked("heading");
        Some("Worded heading".into())
    }
    fn page(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<archforge_mof::Obj> {
        words_asked("page");
        None
    }
    fn selection_moved(&self, _: &mut crate::cx::Ctx, _: Option<archforge_mof::Uuid>) {
        words_asked("selection_moved");
    }
    fn properties_in_place(&self, _: &mut crate::cx::Ctx, _: &mut egui::Ui, _: &crate::ux::Palette, _: egui::Rect, _: f32) -> bool {
        words_asked("properties_in_place");
        false
    }
    fn body(&self, _: &mut crate::cx::Ctx, ui: &mut egui::Ui, p: &crate::ux::Palette, r: egui::Rect, y: f32, _: &crate::panels::Subject) {
        words_asked("body");
        crate::ux::text(ui.painter(), egui::pos2(r.left() + 16.0, r.top() + y), "Worded body", crate::ux::types::UI, p.text, None);
    }
    fn said(&self, _: &[&'static dyn crate::notation_ui::NotationUi], reason: &archforge_engine::Reason) -> Option<String> {
        words_asked("said");
        matches!(reason, archforge_engine::Reason::TooFew { kind: "enum literal", min: 1 }).then(|| WORDED_LITERALS.to_string())
    }
    fn disabled(&self, reason: &str) -> Option<String> {
        words_asked("disabled");
        (reason == "words.nothing").then(|| "The words have nothing yet.".into())
    }
    fn may_be_unnamed(&self, cmd: &str) -> bool {
        words_asked("may_be_unnamed");
        cmd == WORDED_UNNAMED
    }
    fn catalogues(&self) -> &'static [crate::i18n::Rows] {
        words_asked("catalogues");
        WORDED_CATALOGUES
    }
    fn created_classes(&self) -> &'static [archforge_mof::ClassId] {
        words_asked("created_classes");
        &[]
    }
    fn kind_word(&self, _: archforge_mof::ClassId) -> Option<String> {
        words_asked("kind_word");
        Some("worded".into())
    }
    fn list_heading(&self, _: archforge_mof::ClassId) -> Option<String> {
        words_asked("list_heading");
        Some("Worded list".into())
    }
    fn a_kind(&self, kind: &str) -> Option<String> {
        words_asked("a_kind");
        (kind == "association").then(|| WORDED_ASSOCIATION.to_string())
    }
    fn scope_word(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<String> {
        words_asked("scope_word");
        Some("the words".into())
    }
    fn chat_kind(&self, table: &str) -> Option<crate::notation_ui::ChatKind> {
        words_asked("chat_kind");
        (table == "words_thing").then_some(crate::notation_ui::ChatKind::Own("worded"))
    }
    fn chat_count(&self, _: &str, n: u64) -> Option<String> {
        words_asked("chat_count");
        Some(format!("{n} worded"))
    }
    fn name_limit(&self) -> usize {
        0
    }
    fn description_limit(&self) -> usize {
        0
    }
    fn canvas_delete(&self, _: &mut crate::cx::Ctx, _: bool) -> bool {
        words_asked("canvas_delete");
        false
    }
    fn canvas_keys(&self, _: &mut crate::cx::Ctx, _: &egui::Ui) -> bool {
        words_asked("canvas_keys");
        false
    }
    fn canvas_overlay(&self, _: &mut crate::cx::Ctx, _: &mut egui::Ui, _: crate::notation_ui::Layer, _: &crate::notation_ui::Overlaid<'_>) {
        words_asked("canvas_overlay");
    }
    fn resolve_hint(&self) -> Option<String> {
        words_asked("resolve_hint");
        Some("The words would fix it".into())
    }
    fn resolve(&self, _: &mut crate::cx::Ctx, _: archforge_mof::Uuid) {
        words_asked("resolve");
    }
    fn open_repair(&self, store: &mut archforge_mof::Store) {
        words_asked("open_repair");
        let _ = store.create(archforge_core::TAG);
    }
    fn new_state(&self) -> Box<dyn archforge_shell_api::notation_ui::NotationState> {
        words_asked("new_state");
        Box::new(SketchState::default())
    }
}

#[test]
fn the_catalogues_of_the_notations_a_shell_is_given_are_registered() {
    crate::i18n::register_notations(SKETCH_UIS.iter().map(|ui| ui.catalogues()));
    crate::i18n::set_language("de");
    let row = WORDED_ROW;
    assert_eq!(crate::i18n::tr(row), "Eine Wortzeile");
    crate::i18n::set_language("en");
}

#[test]
fn an_opening_repairs_a_model_with_the_notations_the_shell_registered() {
    let mut shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
    let repaired = |shell: &Shell| {
        let mut st = NOTATIONS
            .store(Box::new({
                let ids = test_ids();
                move || ids()
            }))
            .unwrap();
        st.create(archforge_core::MODEL).unwrap();
        (shell.open_repair())(&mut st);
        st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_core::TAG)).count()
    };
    assert_eq!(repaired(&shell), 0, "the app's notations");
    shell.notation_uis = SKETCH_UIS;
    assert_eq!(repaired(&shell), 1, "the worded notation's repair runs too");
}

#[test]
fn a_second_notations_elements_show_in_the_tree_are_found_and_get_their_own_properties() {
    let (mut h, ..) = sketch_harness();
    let st = h.state().session.as_ref().unwrap().doc();
    let o = |name: &str| st.alive().find(|o| archforge_core::name_of(st, *o) == name).unwrap();
    let (pkg, party) = (o("sales"), o("Party"));
    let (pkg_id, party_id) = (st.uuid(pkg).unwrap(), st.uuid(party).unwrap());
    let rows = |h: &Harness<'static, Shell>| {
        crate::explorer::rows(h.state().notation_uis, h.state().session.as_ref().unwrap().doc(), &h.state().explorer)
            .into_iter()
            .map(|r| (r.depth, r.label))
            .collect::<Vec<_>>()
    };
    assert_eq!(rows(&h), [(0, "sales".to_string())]);
    h.state_mut().explorer.expanded.insert(pkg_id);
    h.run();
    assert_eq!(rows(&h), [(0, "sales".to_string()), (1, "Party".to_string()), (1, "Customer".to_string())]);
    assert!(ids(&h).iter().any(|i| *i == format!("workspace.explorer.row.{party_id}")), "the class has a row");
    let index = crate::project_search::index(h.state().kinds, h.state().notation_uis, h.state().session.as_ref().unwrap().doc());
    let (_, found) = crate::project_search::hits(&index, "part");
    assert!(
        found.iter().any(|e| e.label == "Party" && e.detail.text() == "Class · sales"),
        "{:?}",
        found.iter().map(|e| &e.label).collect::<Vec<_>>()
    );
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [party_id.to_string()] })).unwrap();
    h.state_mut().state.show_panel(crate::state::Panel::Properties);
    h.run();
    let texts = painted(&h);
    assert!(texts.iter().any(|t| t == "Class · sketch"), "{texts:?}");
    assert!(ids(&h).iter().any(|i| i == "workspace.properties.sketch.attribute.0"), "the class's attributes section");
}

#[test]
fn showing_what_models_has_no_row_for_leaves_its_filter() {
    let (mut h, ..) = sketch_harness();
    let made = |h: &Harness<'static, Shell>, class: archforge_mof::ClassId| {
        let st = h.state().session.as_ref().unwrap().doc();
        st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(class)).unwrap()).unwrap()
    };
    let (line, class) = (made(&h, archforge_mof::toy::GENERALIZATION), made(&h, archforge_mof::toy::CLASS));
    for (id, kept) in [(line, true), (class, false)] {
        h.state_mut().explorer.filter = "zz".into();
        h.state_mut().explorer.menu = Some(crate::explorer::Menu::new(crate::explorer::MenuOf::Add, false));
        crate::explorer::show(h.state_mut(), id);
        let explorer = &h.state().explorer;
        assert_eq!((explorer.filter.as_str(), explorer.adding()), if kept { ("zz", true) } else { ("", false) });
        h.run();
    }
}

#[test]
fn properties_names_the_selection_by_the_diagram_open() {
    let (mut h, ..) = sketch_harness();
    let select = |h: &mut Harness<'static, Shell>, name: &str| {
        let st = h.state().session.as_ref().unwrap().doc();
        let id = st.uuid(st.alive().find(|o| archforge_core::name_of(st, *o) == name).unwrap()).unwrap();
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id.to_string()] })).unwrap();
        h.state_mut().state.show_panel(crate::state::Panel::Properties);
        h.run();
        painted(h)
    };
    let pkg = {
        let st = h.state().session.as_ref().unwrap().doc();
        st.uuid(st.alive().find(|o| archforge_core::name_of(st, *o) == "sales").unwrap()).unwrap().to_string()
    };
    h.state_mut().session.as_mut().unwrap().execute("sketch.class.add", &serde_json::json!({ "package": pkg, "name": "Lead" })).unwrap();
    let texts = select(&mut h, "Lead");
    assert!(texts.iter().any(|t| t == "Class · sketch · not on this diagram"), "{texts:?}");
    let texts = select(&mut h, "Party");
    assert!(texts.iter().any(|t| t == "Class · sketch"), "{texts:?}");
}

#[test]
fn the_notations_are_told_of_the_selection_whichever_panel_shows() {
    use crate::state::Panel;
    let (mut h, ..) = sketch_harness();
    h.state_mut().notation_states = crate::notation_ui::NotationStates::new(SKETCH_UIS);
    let (party, customer) = {
        let st = h.state().session.as_ref().unwrap().doc();
        let o = |name: &str| st.uuid(st.alive().find(|o| archforge_core::name_of(st, *o) == name).unwrap()).unwrap();
        (o("Party"), o("Customer"))
    };
    for (panel, picked) in [(Panel::Agent, party), (Panel::Appearance, customer), (Panel::Skills, party), (Panel::Properties, customer)] {
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [picked.to_string()] })).unwrap();
        h.state_mut().state.show_panel(panel);
        h.state_mut().notation_states.own_mut::<SketchState>().unwrap().told = None;
        h.run();
        assert_eq!(h.state().notation_states.own::<SketchState>().unwrap().told, Some(Some(picked)), "{panel:?}");
    }
}

#[test]
fn a_notations_own_panel_takes_properties_in_place_of_the_selections() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ..) = sketch_harness();
        h.state_mut().state.theme = theme;
        let (party, customer) = {
            let st = h.state().session.as_ref().unwrap().doc();
            let o = |name: &str| st.uuid(st.alive().find(|o| archforge_core::name_of(st, *o) == name).unwrap()).unwrap();
            (o("Party"), o("Customer"))
        };
        let select = |h: &mut Harness<'static, Shell>, picked: &[archforge_mof::Uuid]| {
            let picked: Vec<String> = picked.iter().map(ToString::to_string).collect();
            h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": picked })).unwrap();
            h.state_mut().state.show_panel(crate::state::Panel::Properties);
            h.run();
        };
        select(&mut h, &[party, customer]);
        let (drawn, texts) = (ids(&h), painted(&h));
        assert!(drawn.iter().any(|i| i == "workspace.properties.sketch.selection"), "{theme:?}: {drawn:?}");
        assert!(texts.iter().any(|t| t == "2 classes"), "{theme:?}: {texts:?}");
        assert!(!texts.iter().any(|t| t == "Class · sketch"), "{theme:?}: no heading of the selection: {texts:?}");
        assert!(
            !drawn.iter().any(|i| i == "workspace.properties.description" || i == "workspace.properties.sketch.attribute.0"),
            "{theme:?}: {drawn:?}"
        );
        select(&mut h, &[party]);
        let (drawn, texts) = (ids(&h), painted(&h));
        assert!(!drawn.iter().any(|i| i == "workspace.properties.sketch.selection"), "{theme:?}: {drawn:?}");
        assert!(texts.iter().any(|t| t == "Class · sketch"), "{theme:?}: {texts:?}");
        assert!(drawn.iter().any(|i| i == "workspace.properties.description"), "{theme:?}: {drawn:?}");
    }
}

#[test]
fn a_name_typed_in_place_takes_what_its_notation_allows() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        names_typed_in_place(theme);
    }
}

fn names_typed_in_place(theme: ThemeKind) {
    use crate::notation_ui::{description_limit, longest_name, name_limit_of};
    let (mut h, d, a, ..) = sketch_harness();
    h.state_mut().state.theme = theme;
    h.run();
    let (pkg, party) = {
        let st = h.state().session.as_ref().unwrap().doc();
        let o = |name: &str| st.uuid(st.alive().find(|o| archforge_core::name_of(st, *o) == name).unwrap()).unwrap();
        (o("sales"), o("Party"))
    };
    let longest = archforge_diagram::rules::MAX_NAME.max(SKETCH_NAME_LIMIT);
    assert!(SKETCH_NAME_LIMIT < longest, "the sketch's limit is told apart from the others'");
    assert_eq!(name_limit_of(h.state(), party), SKETCH_NAME_LIMIT);
    assert_eq!(name_limit_of(h.state(), archforge_mof::Uuid::parse(&d).unwrap()), archforge_diagram::rules::MAX_NAME, "a diagram");
    assert_eq!(name_limit_of(h.state(), archforge_mof::Uuid([7; 16])), longest, "an element not in the model");
    assert_eq!(longest_name(SKETCH_UIS), longest);
    {
        let st = h.state().session.as_ref().unwrap().doc();
        assert_eq!(description_limit(SKETCH_UIS, st, st.by_uuid(party).unwrap()), SKETCH_DESCRIPTION_LIMIT);
    }
    let typed = "y".repeat(longest + 20);
    h.state_mut().canvas.rename = Some(crate::editing::NodeRename::new(archforge_mof::Uuid::parse(&a).unwrap(), party, "Party".into()));
    h.run();
    h.event(egui::Event::Text(typed.clone()));
    h.run();
    assert_eq!(h.state().canvas.rename.as_ref().map(|r| r.text.chars().count()), Some(SKETCH_NAME_LIMIT), "on the canvas");
    h.state_mut().canvas.rename = None;
    h.state_mut().explorer.expanded.insert(pkg);
    h.state_mut().explorer.rename = Some(crate::explorer::Rename::fresh(party, "Party".into()));
    h.run();
    h.run();
    h.event(egui::Event::Text(typed.clone()));
    h.run();
    assert_eq!(h.state().explorer.rename.as_ref().map(|r| r.text.chars().count()), Some(SKETCH_NAME_LIMIT), "in the Models tree");
    h.state_mut().explorer.rename = None;
    h.run();
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [party.to_string()] })).unwrap();
    h.state_mut().state.show_panel(crate::state::Panel::Properties);
    h.run();
    for (field, limit) in [("workspace.properties.name", SKETCH_NAME_LIMIT), ("workspace.properties.description", SKETCH_DESCRIPTION_LIMIT)] {
        let at = rect_of(&h, field).center();
        click(&mut h, at);
        h.event(egui::Event::Text(typed.repeat(40)));
        h.run();
        let kept = match field {
            "workspace.properties.name" => h.state().panels.name.as_ref().map(|n| n.text.chars().count()),
            _ => h.state().panels.description.as_ref().map(|d| d.text.chars().count()),
        };
        assert_eq!(kept, Some(limit), "{field}");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    }
    let at = rect_of(&h, "workspace.explorer.filter").center();
    click(&mut h, at);
    h.event(egui::Event::Text(typed));
    h.run();
    assert_eq!(h.state().explorer.filter.chars().count(), longest, "the filter");
}

#[test]
fn the_narrow_context_reaches_the_shells_own_parts() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let shell = h.state_mut();
    let held = crate::widgets::egui_id("cx.held");
    shell.frames = 41;
    let (session, problems, uis): (*const _, *const _, *const _) = (&shell.session, shell.problems.by_element(), shell.notation_uis);
    let centre: *const _ = &shell.canvas;
    {
        let twin = shell.cx_ref();
        assert!(std::ptr::eq(twin.session, session) && std::ptr::eq(twin.notation_uis, uis) && !twin.looking_only, "the twin over the shell");
        assert!(std::ptr::eq(twin.canvas, centre), "the twin reads the shell's canvas");
    }
    let made = shell.cx(|cx| {
        assert_eq!((cx.frames, cx.looking_only), (41, false));
        assert!(std::ptr::eq(cx.problems, problems) && std::ptr::eq(cx.notation_uis, uis), "the problems and the notations are the shell's");
        let (panels, canvas, registry) = (&mut *cx.panels, &mut *cx.canvas, &mut *cx.registry);
        panels.notice = Some("said in Properties".into());
        canvas.notice = Some("said on the canvas".into());
        registry.record("cx.part", "button", egui::Rect::from_min_size(egui::pos2(1.0, 2.0), egui::vec2(3.0, 4.0)));
        *cx.menu_bar.held = Some(held);
        let made = crate::panels::run_cx(cx, "sketch.package.add", serde_json::json!({ "name": "sales" })).unwrap();
        let twin = cx.cx_ref();
        assert!(std::ptr::eq(twin.session, session) && std::ptr::eq(twin.notation_uis, uis) && !twin.looking_only, "the twin over the context");
        assert_eq!(twin.canvas.notice.as_deref(), Some("said on the canvas"), "the twin reads the context's canvas");
        assert!(std::ptr::eq(twin.canvas, centre), "the twin's canvas is the shell's");
        made
    });
    assert_eq!(shell.panels.notice.as_deref(), Some("said in Properties"));
    assert_eq!(shell.canvas.notice.as_deref(), Some("said on the canvas"));
    assert!(shell.registry.entries().iter().any(|e| e.id == "cx.part" && e.rect == [1.0, 2.0, 4.0, 6.0]), "recorded in the shell's registry");
    assert_eq!(shell.menu_bar.held, Some(held), "the bar holds the editor");
    let id = archforge_mof::Uuid::parse(made["id"].as_str().unwrap()).unwrap();
    assert!(shell.session.as_ref().unwrap().doc().by_uuid(id).is_some(), "the package is in the shell's model");
}

#[test]
fn the_narrow_contexts_requests_run_in_order_once_after_the_call() {
    use crate::cx::Request;
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let (pkg, class) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
        let pkg = id(s.execute("sketch.package.add", &serde_json::json!({ "name": "sales" })).unwrap().value);
        (pkg, id(s.execute("sketch.class.add", &serde_json::json!({ "package": pkg.to_string(), "name": "Order" })).unwrap().value))
    };
    let other = archforge_mof::Uuid([7; 16]);
    let shell = h.state_mut();
    shell.explorer.expanded.clear();
    let asked = shell.cx(|cx| {
        cx.requests.push(Request::ExpandRows(vec![other]));
        archforge_shell_api::panels::select_element_cx(cx, class);
        cx.requests.push(Request::HideVersionDetails);
        cx.requests.clone()
    });
    let [Request::ExpandRows(first), Request::ExpandRows(under), Request::HideVersionDetails] = &asked[..] else {
        panic!("kept in the order asked: {asked:?}")
    };
    assert!(first == &vec![other] && under.contains(&pkg), "the rows asked first, then the rows the class sits under: {asked:?}");
    assert!(under.iter().chain([&other]).all(|row| shell.explorer.expanded.contains(row)), "carried out once the call returned");
    let s = shell.session.as_ref().unwrap();
    assert_eq!(s.view().selection.first().and_then(|o| s.doc().uuid(*o).ok()), Some(class), "the selection ran at once");
    shell.explorer.expanded.clear();
    shell.cx(|cx| assert!(cx.requests.is_empty(), "a new call starts with nothing asked"));
    assert!(shell.explorer.expanded.is_empty(), "a request runs once");
    shell.cx(|cx| archforge_shell_api::panels::select_element_cx(cx, class));
    assert!(shell.explorer.expanded.contains(&pkg), "a context of its own carries the request out too");
}

#[test]
fn the_narrow_context_reaches_each_notations_own_state() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let shell = h.state_mut();
    let states: *const _ = &shell.notation_states;
    assert!(std::ptr::eq(shell.cx_ref().notation_states, states), "the twin over the shell");
    assert_eq!(shell.notation_states.own::<SketchState>().unwrap().mark, 0);
    shell.cx(|cx| {
        assert!(std::ptr::eq(&*cx.notation_states, states), "the context's states are the shell's");
        cx.notation_states.own_mut::<SketchState>().expect("the shell's notations hold the sketch").mark = 1;
        assert!(std::ptr::eq(cx.cx_ref().notation_states, states), "the twin over the context");
    });
    assert_eq!(shell.notation_states.own::<SketchState>().unwrap().mark, 1, "changed through the context, changed on the shell");
}

#[test]
fn the_narrow_context_shows_the_panel_asked_last() {
    use crate::cx::Request;
    use crate::state::Panel;
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let shell = h.state_mut();
    (shell.state.panel, shell.state.panel_collapsed) = (Panel::Skills, true);
    shell.cx(|cx| cx.requests.push(Request::ShowPanel(Panel::Properties)));
    assert_eq!((shell.state.panel, shell.state.panel_collapsed), (Panel::Properties, false), "Properties shows, unfolded");
    shell.cx(|cx| {
        cx.requests.push(Request::ShowPanel(Panel::Agent));
        cx.requests.push(Request::ShowPanel(Panel::Skills));
    });
    assert_eq!(shell.state.panel, Panel::Skills, "the panel asked last shows");
    shell.state.panel_collapsed = true;
    shell.cx(|_| ());
    assert!(shell.state.panel_collapsed, "a request runs once");
}

#[test]
fn the_narrow_context_shows_the_explorer_asked_last() {
    use crate::cx::Request;
    use crate::state::Explorer;
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let shell = h.state_mut();
    (shell.state.explorer, shell.state.explorer_collapsed) = (Explorer::Diagrams, true);
    shell.cx(|cx| cx.requests.push(Request::ShowExplorer(Explorer::Models)));
    assert_eq!((shell.state.explorer, shell.state.explorer_collapsed), (Explorer::Models, false), "Models shows, unfolded");
    shell.cx(|cx| {
        cx.requests.push(Request::ShowExplorer(Explorer::SourceControl));
        cx.requests.push(Request::ShowExplorer(Explorer::Diagrams));
    });
    assert_eq!(shell.state.explorer, Explorer::Diagrams, "the explorer asked last shows");
    shell.state.explorer_collapsed = true;
    shell.cx(|_| ());
    assert!(shell.state.explorer_collapsed, "a request runs once");
}

#[test]
fn the_narrow_context_opens_a_new_name_in_models() {
    use crate::cx::Request;
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let shell = h.state_mut();
    let made = archforge_mof::Uuid([9; 16]);
    (shell.explorer.filter, shell.explorer.rename, shell.explorer.focused) = ("order".into(), None, false);
    shell.cx(|cx| cx.requests.push(Request::NameInModels(made, "Enumeration 1".into())));
    assert_eq!(shell.explorer.filter, "", "the filter goes");
    assert_eq!(shell.explorer.rename, Some(crate::explorer::Rename::fresh(made, "Enumeration 1".into())), "the name is open, selected whole");
    assert!(shell.explorer.focused, "Models has the keyboard");
    (shell.explorer.filter, shell.explorer.rename, shell.explorer.focused) = ("order".into(), None, false);
    shell.cx(|_| ());
    assert_eq!((shell.explorer.filter.as_str(), &shell.explorer.rename, shell.explorer.focused), ("order", &None, false), "a request runs once");
}

#[test]
fn the_narrow_context_opens_the_delete_dialog_asked_last() {
    use crate::cx::Request;
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let shell = h.state_mut();
    let asked = |name: &str, id: u8| crate::explorer::Delete { ids: vec![archforge_mof::Uuid([id; 16])], name: name.into(), ..Default::default() };
    shell.explorer.delete = None;
    shell.cx(|cx| cx.requests.push(Request::AskDelete(Box::new(asked("Order", 1)))));
    assert_eq!(shell.explorer.delete, Some(asked("Order", 1)), "the dialog asks about Order");
    shell.cx(|cx| {
        cx.requests.push(Request::AskDelete(Box::new(asked("Customer", 2))));
        cx.requests.push(Request::AskDelete(Box::new(asked("Payment", 3))));
    });
    assert_eq!(shell.explorer.delete, Some(asked("Payment", 3)), "the removal asked last is asked");
    shell.explorer.delete = None;
    shell.cx(|_| ());
    assert_eq!(shell.explorer.delete, None, "a request runs once");
}

#[test]
fn the_shared_removals_say_what_the_elements_notation_says() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        shared_removals_ask_the_notation(theme);
    }
}

fn shared_removals_ask_the_notation(theme: ThemeKind) {
    let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
    h.state_mut().notation_uis = SKETCH_UIS;
    h.run();
    {
        let st = h.state().session.as_ref().unwrap().doc();
        let o = |id: archforge_mof::Uuid| st.by_uuid(id).unwrap();
        let (order, payment) = (o(named(&h, archforge_mof::toy::CLASS, "Order")), o(named(&h, archforge_mof::toy::CLASS, "Payment")));
        let diagram = o(h.state().canvas.active.unwrap());
        let of = |objs: &[archforge_mof::Obj]| {
            let gone = objs.iter().copied().collect();
            archforge_shell_api::explorer::Taken { objs: objs.to_vec(), gone, ..Default::default() }
        };
        let said = archforge_shell_api::notation_ui::before_removal(SKETCH_UIS, st, &of(&[diagram, order, payment]));
        let want = archforge_shell_api::notation_ui::Removal {
            went: vec!["Order in the sketch".into(), "Payment in the sketch".into()],
            after: Some("the sketch saw 2 go".into()),
            ..Default::default()
        };
        assert_eq!(said, want, "{theme:?}: the sketch speaks of its own two, of the diagram none");
        let none = archforge_shell_api::notation_ui::before_removal(SKETCH_UIS, st, &of(&[diagram]));
        assert_eq!(none, archforge_shell_api::notation_ui::Removal::default(), "{theme:?}: no notation has a word for a diagram");
        let said = archforge_shell_api::notation_ui::before_removal(TWO_SKETCH_UIS, st, &of(&[order]));
        assert_eq!(said.went, ["Order in the first"], "{theme:?}: of two for one metamodel the first alone, as it is asked for the rest");
    }
    let g = {
        let st = h.state().session.as_ref().unwrap().doc();
        let drawn = |o: &archforge_mof::Obj| !archforge_diagram::views_of(st, *o).1.is_empty();
        st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::GENERALIZATION) && drawn(o)).unwrap()).unwrap()
    };
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [g.to_string()] })).unwrap();
    h.run();
    let at = rect_of(&h, "workspace.canvas").center();
    h.event(egui::Event::PointerMoved(at));
    h.state_mut().canvas.focused = true;
    key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
    let toast = h.state().canvas.toast.as_ref().map(|t| t.text.clone());
    assert_eq!(toast.as_deref(), Some("Class gone from the sketch with 1 named · the sketch saw 1 go"), "{theme:?}");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.state_mut().canvas.toast = None;
    h.state_mut().notation_uis = TWO_SKETCH_UIS;
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [g.to_string()] })).unwrap();
    h.run();
    h.state_mut().canvas.focused = true;
    key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
    let toast = h.state().canvas.toast.as_ref().map(|t| t.text.clone());
    assert_eq!(toast.as_deref(), Some("Class gone from the first with 1 named · the first saw 1 go"), "{theme:?}");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.state_mut().canvas.toast = None;
    h.state_mut().notation_uis = SKETCH_UIS;
    h.run();
    let order = named(&h, archforge_mof::toy::CLASS, "Order");
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [order.to_string()] })).unwrap();
    h.run();
    crate::explorer::remove_selection(h.state_mut());
    h.run();
    assert!(h.state().explorer.delete.is_some(), "{theme:?}: a diagram shows Order, so the dialog asks");
    let at = rect_of(&h, "workspace.explorer.delete.confirm").center();
    click(&mut h, at);
    let toast = h.state().canvas.toast.as_ref().map(|t| t.text.clone());
    assert_eq!(toast.as_deref(), Some("Order gone from the sketch with 1 named · the sketch saw 1 go"), "{theme:?}");
}

#[test]
fn the_delete_dialog_says_what_the_notation_says_goes_with_it() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        h.state_mut().notation_uis = SKETCH_UIS;
        h.run();
        let order = named(&h, archforge_mof::toy::CLASS, "Order").to_string();
        let pkg = {
            let st = h.state().session.as_ref().unwrap().doc();
            let p = st.container(st.by_uuid(archforge_mof::Uuid::parse(&order).unwrap()).unwrap()).unwrap().unwrap().0;
            st.uuid(p).unwrap().to_string()
        };
        let s = h.state_mut().session.as_mut().unwrap();
        let mut id = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string();
        let lone = id("sketch.class.add", serde_json::json!({ "package": pkg, "name": "Lone" }));
        let held = id("sketch.class.add", serde_json::json!({ "package": pkg, "name": "Held" }));
        id("sketch.attribute.add", serde_json::json!({ "class": held, "name": "kept" }));
        let remove = |h: &mut Harness<'static, Shell>, id: &str| {
            h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id] })).unwrap();
            h.run();
            crate::explorer::remove_selection(h.state_mut());
            h.run();
        };
        let alive = |h: &Harness<'static, Shell>, id: &str| {
            let st = h.state().session.as_ref().unwrap().doc();
            st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).is_some_and(|o| st.is_alive(o))
        };
        remove(&mut h, &lone);
        assert!(h.state().explorer.delete.is_none(), "{theme:?}: nothing goes with Lone, so nothing is asked");
        assert!(!alive(&h, &lone), "{theme:?}: Lone went at once");
        remove(&mut h, &held);
        let asked = h.state().explorer.delete.clone().unwrap_or_else(|| panic!("{theme:?}: the sketch says its attribute goes with it"));
        assert_eq!(asked.consequences, ["1 attributes go with it in the sketch."], "{theme:?}");
        assert!(alive(&h, &held), "{theme:?}: nothing removed unasked");
        assert!(painted_has(&h, "1 attributes go with it in the sketch."), "{theme:?}: {:?}", painted(&h));
        h.state_mut().explorer.delete = None;
        let (attributes, order, node) = {
            let st = h.state().session.as_ref().unwrap().doc();
            let o = st.by_uuid(archforge_mof::Uuid::parse(&order).unwrap()).unwrap();
            let node = archforge_diagram::views_of(st, o).2[0];
            (st.list(o, archforge_mof::toy::CLASS_OWNED_ATTRIBUTE).unwrap().len(), st.uuid(o).unwrap(), st.uuid(node).unwrap())
        };
        crate::editing::ask_delete(h.state_mut(), node, order);
        h.run();
        let asked = h.state().explorer.delete.clone().unwrap_or_else(|| panic!("{theme:?}: Delete from the model asks"));
        assert_eq!(asked.consequences, [format!("{attributes} attributes go with it in the sketch.")], "{theme:?}");
        only_what_every_notation_is_asked();
    }
}

#[test]
fn a_handed_up_removal_s_toast_counts_what_went_and_its_dialog_what_is_handed_up() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        h.state_mut().notation_uis = SKETCH_UIS;
        h.run();
        let [order, payment] = ["Order", "Payment"].map(|n| named(&h, archforge_mof::toy::CLASS, n).to_string());
        let pkg = {
            let st = h.state().session.as_ref().unwrap().doc();
            let p = st.container(st.by_uuid(archforge_mof::Uuid::parse(&order).unwrap()).unwrap()).unwrap().unwrap().0;
            st.uuid(p).unwrap().to_string()
        };
        let s = h.state_mut().session.as_mut().unwrap();
        let mut id = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string();
        let hands = id("sketch.class.add", serde_json::json!({ "package": pkg, "name": SKETCH_HANDS_UP }));
        let gens = [&order, &payment].map(|general| id("sketch.inherit.add", serde_json::json!({ "specific": hands, "general": general })));
        let remove = |h: &mut Harness<'static, Shell>| {
            h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [hands] })).unwrap();
            h.run();
            crate::explorer::remove_selection(h.state_mut());
            h.run();
        };
        let alive = |h: &Harness<'static, Shell>, id: &str| {
            let st = h.state().session.as_ref().unwrap().doc();
            st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).is_some_and(|o| st.is_alive(o))
        };
        let toast = |h: &Harness<'static, Shell>| h.state().canvas.toast.as_ref().map(|t| (t.text.clone(), t.undo_label.is_some()));
        let undo = |h: &mut Harness<'static, Shell>| {
            h.state_mut().session.as_mut().unwrap().undo().unwrap();
            h.state_mut().canvas.toast = None;
            h.run();
        };
        for (language, want) in [
            ("en", "Hands up removed · 2 relationships removed · the sketch saw 1 go"),
            ("de", "Hands up entfernt · 2 Beziehungen entfernt · the sketch saw 1 go"),
        ] {
            h.state_mut().state.language = language.into();
            h.run();
            remove(&mut h);
            assert!(h.state().explorer.delete.is_none(), "{theme:?}, {language}: nothing goes with it, so nothing is asked");
            assert_eq!(toast(&h), Some((want.to_string(), true)), "{theme:?}, {language}");
            assert!(painted_has(&h, want), "{theme:?}, {language}: {:?}", painted(&h));
            assert!(!alive(&h, &hands) && gens.iter().all(|g| !alive(&h, g)), "{theme:?}, {language}: it went with both generalizations");
            undo(&mut h);
            assert!(alive(&h, &hands) && gens.iter().all(|g| alive(&h, g)), "{theme:?}, {language}: one Undo brings all three back");
        }
        h.state_mut().state.language = "en".into();
        h.run();
        h.state_mut().session.as_mut().unwrap().execute("element.remove", &serde_json::json!({ "ids": [gens[1]] })).unwrap();
        remove(&mut h);
        assert_eq!(toast(&h), Some(("Hands up removed · 1 relationship removed · the sketch saw 1 go".into(), true)), "{theme:?}");
        undo(&mut h);
        undo(&mut h);
        let s = h.state_mut().session.as_mut().unwrap();
        let attribute = s.execute("sketch.attribute.add", &serde_json::json!({ "class": hands, "name": "kept" })).unwrap().value["id"].clone();
        let attribute = attribute.as_str().unwrap().to_string();
        remove(&mut h);
        let asked = h.state().explorer.delete.clone().unwrap_or_else(|| panic!("{theme:?}: its attribute goes with it, so the dialog asks"));
        assert_eq!(asked.removal.handed_up, ["Hands up hands up in the sketch."], "{theme:?}");
        assert!(painted_has(&h, "Hands up hands up in the sketch."), "{theme:?}: {:?}", painted(&h));
        let at = rect_of(&h, "workspace.explorer.delete.confirm").center();
        click(&mut h, at);
        assert_eq!(toast(&h), Some(("Hands up removed · 2 relationships removed · the sketch saw 1 go".into(), true)), "{theme:?}");
        undo(&mut h);
        assert!([&hands, &attribute].into_iter().chain(&gens).all(|o| alive(&h, o)), "{theme:?}: one Undo brings everything back");
        let d = h.state().canvas.active.unwrap().to_string();
        let p = serde_json::json!({ "diagram": d, "element": hands, "x": 900, "y": 600 });
        let node = h.state_mut().session.as_mut().unwrap().execute("diagram.place", &p).unwrap().value["id"].as_str().unwrap().to_string();
        let [node, element] = [&node, &hands].map(|id| archforge_mof::Uuid::parse(id).unwrap());
        crate::editing::ask_delete(h.state_mut(), node, element);
        h.run();
        let asked = h.state().explorer.delete.clone().unwrap_or_else(|| panic!("{theme:?}: Delete from the model asks"));
        assert_eq!(asked.removal.handed_up, ["Hands up hands up in the sketch."], "{theme:?}");
        only_what_every_notation_is_asked();
    }
}

#[test]
fn a_row_properties_selects_opens_the_rows_its_notation_names() {
    use std::collections::BTreeSet;
    let find = |h: &Harness<'static, Shell>, name: &str| {
        let st = h.state().session.as_ref().unwrap().doc();
        st.uuid(st.alive().find(|o| archforge_core::name_of(st, *o) == name).unwrap()).unwrap()
    };
    let (mut h, customer) = table_harness();
    let (customer, email) = (archforge_mof::Uuid::parse(&customer).unwrap(), find(&h, "email"));
    let schema = {
        let st = h.state().session.as_ref().unwrap().doc();
        st.uuid(st.container(st.by_uuid(customer).unwrap()).unwrap().unwrap().0).unwrap()
    };
    let (association, generalization) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
        let order = id(s.execute("sketch.class.add", &serde_json::json!({ "package": schema.to_string(), "name": "Order" })).unwrap().value);
        let a = serde_json::json!({ "from": customer.to_string(), "to": order.to_string(), "name": "places" });
        let association = id(s.execute("sketch.association.add", &a).unwrap().value);
        let g = serde_json::json!({ "specific": customer.to_string(), "general": order.to_string() });
        (association, id(s.execute("sketch.inherit.add", &g).unwrap().value))
    };
    for (what, element, rows) in [
        ("an attribute", email, BTreeSet::from([customer, schema])),
        ("a generalization", generalization, BTreeSet::from([customer, schema])),
        ("an association", association, BTreeSet::from([schema])),
    ] {
        h.state_mut().explorer.expanded.clear();
        h.state_mut().cx(|cx| archforge_shell_api::panels::select_element_cx(cx, element));
        assert_eq!(h.state().explorer.expanded.iter().copied().collect::<BTreeSet<_>>(), rows, "{what}");
    }
    let (mut h, ..) = sketch_harness();
    let (sales, party) = (find(&h, "sales"), find(&h, "Party"));
    h.state_mut().explorer.expanded.clear();
    h.state_mut().cx(|cx| archforge_shell_api::panels::select_element_cx(cx, party));
    assert_eq!(h.state().explorer.expanded.iter().copied().collect::<Vec<_>>(), [sales], "the class's package");
    assert_eq!(h.state().session.as_ref().unwrap().view().selection.len(), 1, "and it is selected");
}

fn type_into(h: &mut Harness<'static, Shell>, id: &str, text: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
    h.event(egui::Event::Text(text.into()));
    h.run();
}

fn text_boxes(h: &Harness<'static, Shell>) -> Vec<(String, egui::Rect)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match s {
            egui::Shape::Text(t) => out.push((t.galley.text().to_string(), egui::Rect::from_min_size(t.pos, t.galley.size()))),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

fn rect_shapes(h: &Harness<'static, Shell>) -> Vec<(egui::Rect, egui::Color32, egui::Color32)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(egui::Rect, egui::Color32, egui::Color32)>) {
        match s {
            egui::Shape::Rect(r) => out.push((r.rect, r.fill, r.stroke.color)),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

fn level_lines(h: &Harness<'static, Shell>) -> Vec<(f32, f32, f32, f32, egui::Color32)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(f32, f32, f32, f32, egui::Color32)>) {
        match s {
            egui::Shape::LineSegment { points: [a, b], stroke } if (a.y - b.y).abs() < 0.01 => {
                out.push((a.x.min(b.x), a.x.max(b.x), a.y, stroke.width, stroke.color));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

fn chat_harness(theme: ThemeKind, ready: bool) -> (Harness<'static, Shell>, crate::chat_fixture::Rig) {
    crate::i18n::set_language("en");
    let mut shell = Shell::new(Services { ids: Some(test_ids()), ..Services::default() }, NOTATIONS, &SCREENS);
    shell.state.theme = theme;
    shell.open_project(crate::Opened { name: "Commerce platform".into(), path: "/tmp/Commerce platform.archforge".into(), ..Default::default() });
    let rig = crate::chat_fixture::sample(&mut shell, ready, open_sample, (archforge_mof::toy::CLASS, "Order")).unwrap();
    let h = harness_over(shell);
    (h, rig)
}

fn ask_in_chat(h: &mut Harness<'static, Shell>, text: &str) {
    let at = rect_of(h, "workspace.chat.composer").center();
    click(h, at);
    h.event(egui::Event::Text(text.into()));
    h.run();
    key(h, egui::Key::Enter, egui::Modifiers::NONE);
    h.ctx.memory_mut(|m| m.surrender_focus(crate::widgets::egui_id("workspace.chat.composer")));
    h.run();
}

fn chat_event(h: &mut Harness<'static, Shell>, rig: &crate::chat_fixture::Rig, event: crate::chat::ChatEvent) {
    let key = crate::chat_fixture::key(h.state());
    assert!(rig.agents.emit(&key, event), "the shell takes the conversation's events");
    h.run();
}

fn painted_times(h: &Harness<'static, Shell>, text: &str) -> usize {
    painted(h).iter().filter(|t| t.as_str() == text).count()
}

fn kept_chat(h: &Harness<'static, Shell>, rig: &crate::chat_fixture::Rig) -> crate::chat_store::fake::Kept {
    let id = h.state().chat_panel.chat.as_ref().map(|c| c.id).unwrap();
    rig.store.kept(id).unwrap()
}

fn chat_calls(rig: &crate::chat_fixture::Rig) -> (usize, usize, usize, usize) {
    use std::sync::atomic::Ordering::Relaxed;
    let c = &rig.agents.calls;
    (c.start.load(Relaxed), c.send.load(Relaxed), c.stop.load(Relaxed), c.end.load(Relaxed))
}

#[test]
fn chat_settles_once_the_turn_has_ended_and_its_end_is_written() {
    use crate::hold::ChatSettling::{Settled, Waiting};
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    ask_in_chat(&mut h, "A long question");
    let key = crate::chat_fixture::key(h.state());
    let id = h.state().chat_panel.chat.as_ref().unwrap().id;
    h.state_mut().begin_hold().unwrap();
    assert_eq!((h.state_mut().settle_chat(), h.state_mut().settle_chat()), (Waiting, Waiting));
    assert_eq!(chat_calls(&rig).2, 1, "the turn was stopped once");
    h.state_mut().chat_panel.menu = true;
    assert_eq!(h.state_mut().settle_chat(), Waiting);
    assert!(h.state().chat_panel.menu, "only the first look leaves the conversation");
    rig.store.hold.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(rig.agents.emit(&key, crate::chat::ChatEvent::TurnEnded(crate::chat::TurnEnd::Stopped)));
    h.run_steps(3);
    assert_eq!(h.state_mut().settle_chat(), Waiting, "its end has not been written");
    rig.store.release();
    h.run_steps(3);
    assert_eq!(h.state_mut().settle_chat(), Settled);
    assert_eq!(rig.store.kept(id).unwrap().turns[0].outcome, crate::chat_store::Outcome::Stopped);
}

#[test]
fn chat_that_does_not_settle_in_time_ends_the_hold_as_failed() {
    use crate::hold::{
        CHAT_SETTLE_LIMIT,
        ChatSettling::{Refused, Waiting},
    };
    use std::sync::atomic::Ordering;
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    assert_eq!(h.state_mut().settle_chat(), Refused, "there is no hold");
    rig.store.hold.store(true, Ordering::SeqCst);
    ask_in_chat(&mut h, "A question its project never answers");
    h.state_mut().begin_hold().unwrap();
    h.state_mut().close_tab(0);
    assert_eq!(h.state_mut().settle_chat(), Waiting);
    rig.now.fetch_add(CHAT_SETTLE_LIMIT - 1, Ordering::Relaxed);
    assert_eq!(h.state_mut().settle_chat(), Waiting, "within the limit");
    rig.now.fetch_add(1, Ordering::Relaxed);
    assert_eq!(h.state_mut().settle_chat(), Refused);
    assert!(!h.state().is_held());
    h.run_steps(3);
    assert!(h.state().ask.is_some(), "the close that waited asks again");
}

#[test]
fn while_held_a_question_starts_no_turn_and_the_composer_refuses() {
    use crate::chat_panel::TurnState;
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    rig.store.hold.store(true, std::sync::atomic::Ordering::SeqCst);
    ask_in_chat(&mut h, "Asked before the hold");
    let (started, sent) = (chat_calls(&rig).0, chat_calls(&rig).1);
    h.state_mut().begin_hold().unwrap();
    rig.store.release();
    h.run_steps(4);
    assert_eq!((chat_calls(&rig).0, chat_calls(&rig).1), (started, sent), "the question reached no program");
    assert_eq!(h.state().chat_panel.chat.as_ref().unwrap().turns.last().unwrap().state, TurnState::Stopped);
    let writes = rig.store.log.lock().unwrap().len();
    h.state_mut().chat_panel.draft = "Asked during the hold".into();
    crate::chat_panel::send(h.state_mut());
    h.run_steps(3);
    assert_eq!(rig.store.log.lock().unwrap().len(), writes, "the composer took nothing");
    assert_eq!(h.state().chat_panel.draft, "Asked during the hold", "and the text stays");
    h.state_mut().end_hold();
    crate::chat_panel::send(h.state_mut());
    h.run_steps(4);
    assert!(rig.store.log.lock().unwrap().len() > writes, "after the hold it goes");
    assert_eq!(chat_calls(&rig).1, sent + 1);
}

#[test]
fn a_deletion_on_its_way_is_waited_for_only_in_its_own_project() {
    use crate::hold::ChatSettling::{Settled, Waiting};
    let start_deleting = || {
        let (mut h, rig, chats) = chat_history(ThemeKind::Light);
        rig.store.hold.store(true, std::sync::atomic::Ordering::SeqCst);
        crate::chat_delete::ask(h.state_mut(), chats[2], 2);
        crate::chat_delete::confirm(h.state_mut());
        h.run_steps(3);
        (h, rig)
    };
    let (mut h, rig) = start_deleting();
    h.state_mut().begin_hold().unwrap();
    assert_eq!(h.state_mut().settle_chat(), Waiting);
    rig.store.release();
    h.run_steps(3);
    assert_eq!(h.state_mut().settle_chat(), Settled);
    let (mut h, _rig) = start_deleting();
    h.state_mut().open_project(crate::Opened { name: "Second".into(), path: "/tmp/Second.archforge".into(), ..Default::default() });
    h.run_steps(4);
    h.state_mut().begin_hold().unwrap();
    assert_eq!(h.state_mut().settle_chat(), Settled, "the other project's deletion is not this one's");
}

fn failed_turn(kind: crate::chat::FailureKind) -> crate::chat::ChatEvent {
    crate::chat::ChatEvent::TurnEnded(crate::chat::TurnEnd::Failed(crate::chat::ChatFailure { kind, detail: "x".into(), reset: None }))
}

fn earlier_agent_choices(on: bool) -> crate::ai_agents::AgentPrefs {
    let file = format!(r#"{{"agents":{{"default_agent":"Claude","claude_model":"sonnet","chat_uses_model":{on}}}}}"#);
    serde_json::from_str::<UiState>(&file).unwrap().agents
}

#[test]
fn a_new_conversation_is_ready_to_ask_as_soon_as_the_default_agent_is_set_up() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        h.state_mut().state.agents = earlier_agent_choices(false);
        h.run();
        assert_eq!(crate::chat_panel::set_up(h.state(), crate::ai_agents::Provider::Claude), Some(true), "{theme:?}");
        assert!(!painted_has(&h, "No agent set up yet"), "{theme:?}: {:?}", painted(&h));
        let found = ids(&h);
        for id in ["workspace.chat.composer", "workspace.chat.send", "workspace.chat.badge"] {
            assert!(found.iter().any(|i| i == id), "{theme:?}: {id} in {found:?}");
        }
        ask_in_chat(&mut h, "Describe Customer.");
        assert_eq!((chat_calls(&rig).0, chat_calls(&rig).1), (1, 1), "{theme:?}: started and sent");
        let started = rig.agents.started.lock().unwrap().last().map(|s| (s.provider, s.allow_changes));
        assert_eq!(started, Some((crate::ai_agents::Provider::Claude, false)), "{theme:?}: Claude, read-only");
        assert!(sent_texts(&rig).last().is_some_and(|t| t.starts_with("Describe Customer.")), "{theme:?}");
    }
}

#[test]
fn without_an_agent_set_up_chat_shows_only_the_setup_prompt() {
    const PROMPT: &str = "Chat answers with Claude or Codex, run by the program installed on this computer. Set one up in Settings.";
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, false);
        h.state_mut().state.agents = earlier_agent_choices(true);
        h.run();
        assert_eq!(crate::chat_panel::set_up(h.state(), crate::ai_agents::Provider::Claude), Some(false), "{theme:?}");
        for text in ["No agent set up yet", PROMPT, "Configure agent"] {
            assert!(painted_has(&h, text), "{theme:?}: {text} in {:?}", painted(&h));
        }
        let found = ids(&h);
        assert!(found.iter().any(|i| i == "workspace.chat.configure"), "{theme:?}");
        for absent in ["workspace.chat.new", "workspace.chat.composer", "workspace.chat.send", "workspace.chat.badge"] {
            assert!(!found.iter().any(|i| i == absent), "{theme:?}: {absent} with no agent set up");
        }
        assert_eq!(chat_calls(&rig), (0, 0, 0, 0), "{theme:?}: nothing started");
    }
}

#[test]
fn chat_is_ready_exactly_when_the_default_agent_is() {
    use crate::ai_agents::{CodexSignIn, Provider};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        h.state_mut().agents.refused[0] = Some("401 invalid x-api-key".into());
        h.run();
        assert_eq!(crate::chat_panel::set_up(h.state(), Provider::Claude), Some(false), "{theme:?}: a refused key");
        assert!(painted_has(&h, "No agent set up yet"), "{theme:?}: {:?}", painted(&h));
        assert!(!ids(&h).iter().any(|i| i == "workspace.chat.composer"), "{theme:?}");
        h.state_mut().state.agents.default_agent = Provider::Codex;
        h.state_mut().state.agents.codex_sign_in = CodexSignIn::ChatGpt;
        h.run();
        assert!(h.state().agents.codex.is_none(), "{theme:?}: Codex's sign-in is not read yet");
        assert_eq!(crate::chat_panel::set_up(h.state(), Provider::Codex), Some(true), "{theme:?}: Codex is ready");
        assert!(ids(&h).iter().any(|i| i == "workspace.chat.composer"), "{theme:?}");
        assert_eq!(chat_calls(&rig), (0, 0, 0, 0), "{theme:?}: nothing started");
    }
}

#[test]
fn the_chat_icon_opens_configure_agent_without_an_agent_and_a_ready_conversation_with_one() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _rig) = chat_harness(theme, false);
        assert_eq!(h.state().state.panel, crate::state::Panel::Agent);
        assert!(painted_has(&h, "No agent set up yet") && painted_has(&h, "Configure agent"), "{theme:?}: {:?}", painted(&h));
        let found = ids(&h);
        assert!(found.iter().any(|i| i == "workspace.chat.history"), "{theme:?}");
        for absent in ["workspace.chat.new", "workspace.chat.composer", "workspace.chat.send", "workspace.chat.badge"] {
            assert!(!found.iter().any(|i| i == absent), "{theme:?}: {absent} in B1");
        }
        let at = rect_of(&h, "workspace.chat.configure").center();
        click(&mut h, at);
        assert_eq!(h.state().settings.as_ref().map(|d| d.section), Some(crate::settings::Section::Agents), "{theme:?}");

        let (mut h, _rig) = chat_harness(theme, true);
        for text in ["Ask about Commerce platform", "These and everything the agent reads are sent to the provider.", "Allow changes to the model"] {
            assert!(painted_has(&h, text), "{theme:?}: {text} in {:?}", painted(&h));
        }
        assert!(painted_has(&h, "Claude · Sonnet"), "{theme:?}: the badge names the model asked for");
        let found = ids(&h);
        for id in [
            "workspace.chat.history",
            "workspace.chat.new",
            "workspace.chat.composer",
            "workspace.chat.send",
            "workspace.chat.badge",
            "workspace.chat.allow-changes",
            "workspace.chat.chip.project.remove",
            "workspace.chat.chip.diagram.remove",
            "workspace.chat.chip.selection.remove",
        ] {
            assert!(found.iter().any(|i| i == id), "{theme:?}: {id} in {found:?}");
        }
        assert!(!h.state().chat_panel.chat.as_ref().unwrap().allow_changes, "a conversation starts read-only");
        assert!(!found.iter().any(|i| i.starts_with("workspace.properties.") || i.starts_with("workspace.skills.")), "{theme:?}");
        let at = rect_of(&h, "workspace.panels.properties").center();
        click(&mut h, at);
        assert!(painted(&h).iter().any(|t| t == "Order"));
        let chat = h.state().chat_panel.chat.as_ref().map(|c| c.id);
        let at = rect_of(&h, "workspace.panels.agent").center();
        click(&mut h, at);
        assert_eq!(h.state().chat_panel.chat.as_ref().map(|c| c.id), chat);
        click(&mut h, at);
        assert!(h.state().state.panel_collapsed);
    }
}

#[test]
fn enter_sends_only_with_no_modifier_held_on_the_press() {
    use egui::Modifiers as M;
    in_both_appearances(|theme| {
        let (mut h, rig) = chat_harness(theme, true);
        let at = rect_of(&h, "workspace.chat.composer").center();
        click(&mut h, at);
        h.event(egui::Event::Text("One".into()));
        h.run();
        for more in [M::ALT, M::SHIFT | M::ALT, M::CTRL, M::MAC_CMD | M::COMMAND, M::CTRL | M::COMMAND] {
            key(&mut h, egui::Key::Enter, more);
            assert_eq!(chat_calls(&rig).1, 0, "{theme:?}: {more:?} sends nothing");
        }
        for pressed in [true, false] {
            h.event(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: M::SHIFT });
        }
        h.run();
        assert_eq!(chat_calls(&rig).1, 0, "{theme:?}: the press held Shift");
        assert_eq!(h.state().chat_panel.draft, "One\n\n", "{theme:?}: Shift with Alt and Shift each started a line");
        key(&mut h, egui::Key::Enter, M::NONE);
        assert_eq!(chat_calls(&rig).1, 1, "{theme:?}: Enter alone sends");
    });
}

#[test]
fn a_codex_sign_in_expired_card_reads_the_sign_in_again() {
    use crate::ai_agents::{CodexAccount, Provider};
    use crate::chat::{ChatEvent, ChatFailure, FailureKind, TurnEnd};
    use std::sync::atomic::Ordering::Relaxed;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        *rig.agents.account.lock().unwrap() = Ok(CodexAccount::SignedIn { email: "you@example.com".into(), plan: None });
        h.state_mut().state.agents.default_agent = Provider::Codex;
        h.run();
        ask_in_chat(&mut h, "Hello");
        assert_eq!(rig.agents.started.lock().unwrap().last().map(|s| s.provider), Some(Provider::Codex));
        let reads = rig.agents.calls.account.load(Relaxed);
        assert_eq!(h.state().agents.codex, Some(Ok(CodexAccount::SignedIn { email: "you@example.com".into(), plan: None })));
        *rig.agents.account.lock().unwrap() = Ok(CodexAccount::Expired { email: String::new() });
        let expired = ChatFailure { kind: FailureKind::SignInExpired, detail: "x".into(), reset: None };
        chat_event(&mut h, &rig, ChatEvent::TurnEnded(TurnEnd::Failed(expired)));
        assert!(painted_has(&h, "Sign-in expired"));
        assert_eq!(rig.agents.calls.account.load(Relaxed), reads + 1, "{theme:?}: the card read the sign-in again");
        h.run();
        assert_eq!(h.state().agents.codex, Some(Ok(CodexAccount::Expired { email: "you@example.com".into() })), "expired, its email kept");
        *rig.agents.account.lock().unwrap() = Ok(CodexAccount::SignedIn { email: "you@example.com".into(), plan: None });
        crate::ai_agents::reread_account(h.state_mut());
        h.run();
        assert_eq!(rig.agents.calls.account.load(Relaxed), reads + 2);
        assert_eq!(h.state().agents.codex, Some(Ok(CodexAccount::Expired { email: "you@example.com".into() })), "still expired");
    }
}

#[test]
fn a_parked_codex_conversations_sign_in_expired_card_reads_the_sign_in_again() {
    use crate::ai_agents::{CodexAccount, Provider};
    use crate::chat::{ChatEvent, ChatFailure, FailureKind, TurnEnd};
    use std::sync::atomic::Ordering::Relaxed;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        *rig.agents.account.lock().unwrap() = Ok(CodexAccount::SignedIn { email: "you@example.com".into(), plan: None });
        h.state_mut().state.agents.default_agent = Provider::Codex;
        h.run();
        ask_in_chat(&mut h, "Hello");
        let key = crate::chat_fixture::key(h.state());
        let first = h.state().active.unwrap();
        h.state_mut().open_project(crate::Opened { name: "Second".into(), path: "/tmp/Second.archforge".into(), ..Default::default() });
        h.run();
        assert!(h.state().tabs[first].parked.as_ref().is_some_and(|p| p.chat_panel.chat.is_some()), "{theme:?}: parked");
        let reads = rig.agents.calls.account.load(Relaxed);
        *rig.agents.account.lock().unwrap() = Ok(CodexAccount::Expired { email: String::new() });
        let expired = ChatFailure { kind: FailureKind::SignInExpired, detail: "x".into(), reset: None };
        assert!(rig.agents.emit(&key, ChatEvent::TurnEnded(TurnEnd::Failed(expired))));
        h.run();
        h.run();
        assert_eq!(rig.agents.calls.account.load(Relaxed), reads + 1, "{theme:?}: the parked card read the sign-in again");
        assert_eq!(h.state().agents.codex, Some(Ok(CodexAccount::Expired { email: "you@example.com".into() })), "{theme:?}");
    }
}

#[test]
fn while_the_agent_retries_the_turn_says_so_with_the_attempt_and_stop_stays() {
    use crate::chat::{ChatEvent, FailureKind};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        ask_in_chat(&mut h, "Explain how Payment relates to Order.");
        assert!(!painted(&h).iter().any(|t| t.contains("Trying again")));
        chat_event(&mut h, &rig, ChatEvent::Retrying { attempt: 1, max: Some(10) });
        assert!(painted_has(&h, "No answer from Claude's provider yet. Trying again, attempt 1 of 10…"), "{theme:?}: {:?}", painted(&h));
        chat_event(&mut h, &rig, ChatEvent::Retrying { attempt: 2, max: Some(10) });
        assert!(painted_has(&h, "Trying again, attempt 2 of 10…") && !painted_has(&h, "attempt 1 of 10…"));
        assert!(ids(&h).iter().any(|i| i == "workspace.chat.stop"), "{theme:?}: Stop stays");
        chat_event(&mut h, &rig, ChatEvent::Text { delta: "Payment is".into() });
        assert!(!painted(&h).iter().any(|t| t.contains("Trying again")));
        chat_event(&mut h, &rig, ChatEvent::Retrying { attempt: 3, max: None });
        assert!(painted_has(&h, "No answer from Claude's provider yet. Trying again, attempt 3…"), "no most said: none shown");
        chat_event(&mut h, &rig, failed_turn(FailureKind::Network));
        assert!(painted_has(&h, "Connection lost"));
        assert!(!painted(&h).iter().any(|t| t.contains("Trying again")));
        ask_in_chat(&mut h, "And Invoice?");
        chat_event(&mut h, &rig, ChatEvent::Retrying { attempt: 0, max: Some(10) });
        assert!(painted_has(&h, "No answer from Claude's provider yet. Trying again…"), "no attempt reported: none said");
        let at = rect_of(&h, "workspace.chat.stop").center();
        click(&mut h, at);
        assert_eq!(chat_calls(&rig).2, 1, "Stop asks the program to stop");
        assert!(!painted(&h).iter().any(|t| t.contains("Trying again")), "once Stop is asked, it no longer says it tries again");
    }
}

#[test]
fn choosing_the_conversation_shown_from_conversations_brings_it_back_read_only() {
    use crate::chat::ChatEvent;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        let at = rect_of(&h, "workspace.chat.allow-changes").center();
        click(&mut h, at);
        assert!(h.state().chat_panel.chat.as_ref().unwrap().allow_changes, "{theme:?}");
        ask_in_chat(&mut h, "Describe Customer.");
        chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
        assert_eq!(rig.agents.started.lock().unwrap().last().map(|s| s.allow_changes), Some(true), "{theme:?}");
        let shown = h.state().chat_panel.chat.as_ref().unwrap().id;
        let at = rect_of(&h, "workspace.chat.history").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.chat.history.0").center();
        click(&mut h, at);
        h.run();
        let chat = h.state().chat_panel.chat.as_ref().unwrap();
        assert_eq!(chat.id, shown, "{theme:?}: the same conversation");
        assert!(!chat.allow_changes, "{theme:?}: back read-only");
        assert_eq!(h.state().chat_panel.view, crate::chat_panel::View::Conversation, "{theme:?}");
        assert_eq!(chat_calls(&rig).3, 1, "{theme:?}: its program, started with changes allowed, ended");
        ask_in_chat(&mut h, "And Product?");
        let started = rig.agents.started.lock().unwrap().clone();
        assert_eq!(started.len(), 2, "{theme:?}: started again");
        assert_eq!(started.last().map(|s| (s.allow_changes, s.resume)), Some((false, true)), "{theme:?}: read-only, resumed");
    }
}

#[test]
fn a_question_asked_while_the_reopened_conversations_program_ends_starts_it_read_only() {
    use crate::chat::ChatEvent;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        let at = rect_of(&h, "workspace.chat.allow-changes").center();
        click(&mut h, at);
        ask_in_chat(&mut h, "Describe Customer.");
        chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
        let key = crate::chat_fixture::key(h.state());
        rig.agents.hold_ends.store(true, std::sync::atomic::Ordering::Relaxed);
        let at = rect_of(&h, "workspace.chat.history").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.chat.history.0").center();
        click(&mut h, at);
        h.run();
        assert_eq!(h.state().chat_panel.chat.as_ref().map(|c| c.session), Some(crate::chat_panel::Session::Ending), "{theme:?}");
        ask_in_chat(&mut h, "And Product?");
        assert_eq!(chat_calls(&rig).0, 1, "{theme:?}: the question waits for the end");
        rig.agents.hold_ends.store(false, std::sync::atomic::Ordering::Relaxed);
        rig.agents.running.lock().unwrap().retain(|k| *k != key);
        chat_event(&mut h, &rig, ChatEvent::Ended { failure: None });
        let started = rig.agents.started.lock().unwrap().clone();
        assert_eq!(started.len(), 2, "{theme:?}: started again once ended");
        assert_eq!(started.last().map(|s| s.allow_changes), Some(false), "{theme:?}: read-only");
        assert!(sent_texts(&rig).last().is_some_and(|t| t.starts_with("And Product?")), "{theme:?}");
    }
}

#[test]
fn stop_keeps_the_reply_so_far_marked_cut_off_and_keeps_it_in_the_project() {
    use crate::chat::ChatEvent;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        ask_in_chat(&mut h, "Explain how Payment relates to Order.");
        chat_event(&mut h, &rig, ChatEvent::Text { delta: "Payment is linked to Order by".into() });
        let at = rect_of(&h, "workspace.chat.stop").center();
        click(&mut h, at);
        assert_eq!(chat_calls(&rig).2, 1, "{theme:?}: the program is asked to stop the turn");
        click(&mut h, at);
        assert_eq!(chat_calls(&rig).2, 1, "{theme:?}: once");
        chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Stopped));
        assert!(painted_has(&h, "Payment is linked to Order by") && !painted_has(&h, "▍"), "{theme:?}: the reply so far stays");
        assert!(painted_has(&h, "Stopped. Nothing was changed."), "{theme:?}");
        let chat = kept_chat(&h, &rig);
        assert_eq!(chat.turns[0].outcome, crate::chat_store::Outcome::Stopped);
        assert!(
            matches!(&chat.messages[1].body, crate::chat_store::StoredBody::Reply { text, complete: false, .. } if text == "Payment is linked to Order by"),
            "{theme:?}: kept, marked cut off: {:?}",
            chat.messages
        );
        assert!(ids(&h).iter().any(|i| i == "workspace.chat.send"), "{theme:?}: Send is back");
        ask_in_chat(&mut h, "And Customer?");
        rig.agents.running.lock().unwrap().clear();
        let at = rect_of(&h, "workspace.chat.stop").center();
        click(&mut h, at);
        assert_eq!(kept_chat(&h, &rig).turns[1].outcome, crate::chat_store::Outcome::Stopped, "{theme:?}");
    }
}

#[test]
fn send_again_runs_the_failed_turn_in_place_and_its_question_shows_and_is_kept_once() {
    use crate::chat::{ChatEvent, FailureKind};
    use crate::chat_store::{Outcome, StoredBody};
    let question = "Which classes have no description yet?";
    let questions = |chat: &crate::chat_store::fake::Kept| -> Vec<String> {
        chat.messages.iter().filter_map(|m| if let StoredBody::Question { text, .. } = &m.body { Some(text.clone()) } else { None }).collect()
    };
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    ask_in_chat(&mut h, question);
    chat_event(&mut h, &rig, failed_turn(FailureKind::Other));
    assert!(painted_has(&h, "No answer") && painted_has(&h, "Claude stopped before answering. Nothing was changed."), "{:?}", painted(&h));
    let at = rect_of(&h, "workspace.chat.turn.1.retry").center();
    click(&mut h, at);
    let chat = kept_chat(&h, &rig);
    assert_eq!((chat.turns.len(), chat.turns[0].outcome), (1, Outcome::Running), "the same turn runs again");
    assert_eq!(questions(&chat), [question], "the question is kept once");
    assert_eq!(painted_times(&h, question), 1, "and shown once");
    assert_eq!(chat_calls(&rig).1, 2, "the agent gets it again");
    assert!(rig.store.log.lock().unwrap().contains(&"rerun"));
    chat_event(&mut h, &rig, ChatEvent::Message { text: "Five of them.".into() });
    chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
    assert_eq!(kept_chat(&h, &rig).turns.len(), 1);
    assert!(!ids(&h).iter().any(|i| i == "workspace.chat.turn.1.retry"), "a completed turn is not sent again");

    let second = "List the classes without one.";
    ask_in_chat(&mut h, second);
    chat_event(&mut h, &rig, failed_turn(FailureKind::Network));
    assert_eq!(h.state().chat_panel.draft, second, "back in the composer");
    assert!(painted_has(&h, "Connection lost") && painted_has(&h, "Your message is back in the box below"), "{:?}", painted(&h));
    let at = rect_of(&h, "workspace.chat.composer").center();
    click(&mut h, at);
    key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
    h.event(egui::Event::Text("List every class without one.".into()));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    let chat = kept_chat(&h, &rig);
    assert_eq!(chat.turns.len(), 2, "no new turn");
    assert_eq!(questions(&chat), [question, "List every class without one."], "the edited question replaced the kept one");
    assert_eq!((painted_times(&h, second), painted_times(&h, "List every class without one.")), (0, 1));
    assert_eq!(h.state().chat_panel.draft, "");
}

#[test]
fn the_draft_survives_a_lost_connection_and_a_project_that_refuses_the_question() {
    use crate::chat::FailureKind;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        *rig.store.refuse.lock().unwrap() = Some("the disk is full".into());
        ask_in_chat(&mut h, "Which classes have no description yet?");
        assert_eq!(h.state().chat_panel.draft, "Which classes have no description yet?", "{theme:?}");
        assert!(painted_has(&h, "This conversation could not be saved: the disk is full"), "{theme:?}: {:?}", painted(&h));
        assert_eq!(chat_calls(&rig), (0, 0, 0, 0), "{theme:?}: nothing reached the agent");
        *rig.store.refuse.lock().unwrap() = None;
        h.state_mut().chat_panel.draft.clear();
        ask_in_chat(&mut h, &format!("Why does {} fail?", crate::chat_fixture::KEY));
        assert!(painted_has(&h, "This question holds your saved Claude API key, so it was neither sent nor saved."), "{theme:?}");
        assert!(h.state().chat_panel.draft.contains(crate::chat_fixture::KEY), "{theme:?}: kept for the person to edit");
        assert!(rig.store.chats.lock().unwrap().iter().all(|c| !c.row.title.contains(crate::chat_fixture::KEY)));
        assert_eq!(chat_calls(&rig), (0, 0, 0, 0), "{theme:?}");
        h.state_mut().chat_panel.draft.clear();
        ask_in_chat(&mut h, "Which classes have no description yet?");
        assert_eq!(h.state().chat_panel.draft, "");
        let at = rect_of(&h, "workspace.chat.composer").center();
        click(&mut h, at);
        h.event(egui::Event::Text("And the next one".into()));
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(chat_calls(&rig).1, 1, "{theme:?}: Enter waits for the reply");
        assert!(painted_has(&h, "Stop the reply first"), "{theme:?}");
        chat_event(&mut h, &rig, failed_turn(FailureKind::Network));
        assert_eq!(h.state().chat_panel.draft, "And the next one", "{theme:?}: the draft typed meanwhile is kept");
        assert_eq!(painted_times(&h, "Which classes have no description yet?"), 1, "{theme:?}: the question stays in its bubble");
        assert!(painted_has(&h, "The network went away before Claude answered."), "{theme:?}");
    }
}

#[test]
fn the_badge_names_the_model_and_a_changed_setting_never_switches_a_running_conversation() {
    use crate::ai_agents::Provider;
    use crate::chat::ChatEvent;
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    h.state_mut().state.agents.claude_model = "opus".into();
    h.run();
    assert!(painted_has(&h, "Claude · Opus"));
    h.state_mut().state.agents.claude_model = "sonnet".into();
    h.run();
    ask_in_chat(&mut h, "Hello");
    chat_event(&mut h, &rig, ChatEvent::Started { model: crate::chat_fixture::NAMED.into(), access: true });
    chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
    h.state_mut().state.agents.default_agent = Provider::Codex;
    h.state_mut().state.agents.claude_model = "opus".into();
    h.run();
    assert!(painted_has(&h, "Claude · Sonnet 4.5"), "{:?}", painted(&h));
    ask_in_chat(&mut h, "And again");
    assert_eq!(chat_calls(&rig), (1, 2, 0, 0), "the same program, no new start");
    chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
    ask_in_chat(&mut h, "Third");
    for id in ["workspace.chat.badge", "workspace.chat.allow-changes", "workspace.chat.new", "workspace.chat.history"] {
        let at = rect_of(&h, id).center();
        click(&mut h, at);
    }
    let shown = h.state().chat_panel.chat.as_ref().unwrap();
    assert!(!h.state().chat_panel.menu && !shown.allow_changes && shown.turns.len() == 3, "nothing changed while it ran");
    assert_eq!(h.state().chat_panel.view, crate::chat_panel::View::Conversation);
    chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
    let at = rect_of(&h, "workspace.chat.badge").center();
    click(&mut h, at);
    assert!(h.state().chat_panel.menu);
    let items: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with("workspace.chat.badge.")).collect();
    assert_eq!(items.len(), Provider::Claude.models().len(), "{items:?}");
    let opus = Provider::Claude.models().iter().position(|(m, _)| *m == "opus").unwrap();
    let at = rect_of(&h, &format!("workspace.chat.badge.{opus}")).center();
    click(&mut h, at);
    assert_eq!(chat_calls(&rig).3, 1, "the idle program ended");
    assert!(painted_has(&h, "Claude · Opus"));
    assert!(rig.store.log.lock().unwrap().contains(&"model"));
    assert_eq!(h.state().chat_panel.chat.as_ref().unwrap().session, crate::chat_panel::Session::Off, "its end came");
    ask_in_chat(&mut h, "Fourth");
    let started = rig.agents.started.lock().unwrap().clone();
    assert_eq!(started.len(), 2);
    assert_eq!((started[1].provider, started[1].model.as_str(), started[1].resume), (Provider::Claude, "opus", true));
}

#[test]
fn only_a_web_link_in_a_reply_opens_and_only_after_its_confirmation() {
    use crate::chat::ChatEvent;
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    ask_in_chat(&mut h, "Where are the docs?");
    let reply =
        "See [the docs](https://example.org/docs), [this](javascript:alert(1)), [mail](mailto:a@example.org) and [that](https://user@example.org/).";
    chat_event(&mut h, &rig, ChatEvent::Message { text: reply.into() });
    chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
    let links: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with("workspace.chat.link.")).collect();
    assert_eq!(links, ["workspace.chat.link.0"], "only the web address is a link");
    let press = |h: &mut Harness<'static, Shell>, id: &str| {
        let at = rect_of(h, id).center();
        h.event(egui::Event::PointerMoved(at));
        h.run_steps(8);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.step();
    };
    press(&mut h, "workspace.chat.link.0");
    assert!(!h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::OpenUrl(_))), "nothing opens yet");
    h.run_steps(8);
    assert_eq!(h.state().chat_panel.link.as_deref(), Some("https://example.org/docs"));
    press(&mut h, "workspace.chat.link.open");
    let opened: Vec<String> = h
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| if let egui::OutputCommand::OpenUrl(u) = c { Some(u.url.clone()) } else { None })
        .collect();
    assert_eq!(opened, ["https://example.org/docs"]);
    h.run_steps(8);
    assert_eq!(h.state().chat_panel.link, None);
}

mod chat_keys {
    use egui::{Key, Modifiers};
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::*;
    use crate::chat::{ChatEvent, TurnEnd};

    fn long_chat(theme: ThemeKind) -> (Harness<'static, Shell>, crate::chat_fixture::Rig) {
        long_chat_in(theme, false)
    }

    fn long_chat_in(theme: ThemeKind, wider: bool) -> (Harness<'static, Shell>, crate::chat_fixture::Rig) {
        let (mut h, rig) = chat_harness(theme, true);
        if wider {
            widen(&mut h);
        }
        let filler = "The order keeps its lines, and each line names a product and how many. ".repeat(6);
        for n in 0..6 {
            ask_in_chat(&mut h, &format!("Question {n}"));
            let text = format!(
                "See [a](https://example.org/{n}/a) first.\n\n{filler}\n\nThen [b](https://example.org/{n}/b) and [c](https://example.org/{n}/c)."
            );
            chat_event(&mut h, &rig, ChatEvent::Message { text });
            chat_event(&mut h, &rig, ChatEvent::TurnEnded(TurnEnd::Completed));
        }
        assert!(h.state().chat_panel.at_end && scroll(&h) > 0.0 && !has_id(&h, &link(0)), "{theme:?}: at the end, the first link out of view");
        (h, rig)
    }

    fn link(n: usize) -> String {
        format!("workspace.chat.link.{n}")
    }

    fn scroll(h: &Harness<'static, Shell>) -> f32 {
        h.state().chat_panel.scroll
    }

    fn whole(h: &Harness<'static, Shell>, id: &str) -> bool {
        has_id(h, id) && h.state().chat_panel.area.unwrap().contains_rect(rect_of(h, id))
    }

    fn press_to(h: &mut Harness<'static, Shell>, key_: Key, to: f32, id: &str) {
        key(h, key_, Modifiers::NONE);
        assert_eq!(scroll(h), to, "{key_:?}");
        assert!(focused_on(h, id), "{key_:?} left the keyboard on {id}");
    }

    #[test]
    fn the_page_keys_scroll_the_transcript_while_a_link_has_the_keyboard() {
        in_both_appearances(|theme| {
            let (mut h, _rig) = long_chat(theme);
            let room = scroll(&h);
            let page = h.state().chat_panel.area.unwrap().height() - crate::ux::types::UI.line;
            key(&mut h, Key::PageUp, Modifiers::NONE);
            assert_eq!(scroll(&h), room, "{theme:?}: with the keyboard nowhere");
            let last = link(17);
            focus_on(&mut h, &last);
            assert!(whole(&h, &last) && scroll(&h) == room, "{theme:?}: the last link shows, nothing moved");
            h.key_down(Key::PageUp);
            h.step();
            h.step();
            let asked = h.ctx.repaint_causes().iter().any(|c| c.file.ends_with("chat_view.rs"));
            assert!(asked, "{theme:?}: Page Up asks for the frame that draws it: {:?}", h.ctx.repaint_causes());
            h.key_up(Key::PageUp);
            h.run();
            assert_eq!(scroll(&h), room - page, "{theme:?}: Page Up");
            press_to(&mut h, Key::PageUp, (room - 2.0 * page).max(0.0), &last);
            press_to(&mut h, Key::Home, 0.0, &last);
            press_to(&mut h, Key::PageDown, page, &last);
            press_to(&mut h, Key::End, room, &last);
            key(&mut h, Key::Home, Modifiers::CTRL.plus(Modifiers::COMMAND));
            assert_eq!(scroll(&h), room, "{theme:?}: not with the control key as Windows and Linux send it");
            key(&mut h, Key::Enter, Modifiers::NONE);
            assert!(h.state().chat_panel.link.is_some() && focused_on(&h, &last), "{theme:?}: Enter asks before the link opens");
            key(&mut h, Key::Home, Modifiers::NONE);
            assert_eq!(scroll(&h), room, "{theme:?}: not while the link's confirmation is open");
            key(&mut h, Key::Escape, Modifiers::NONE);
            assert!(h.state().chat_panel.link.is_none(), "{theme:?}: Escape closes it");
            focus_on(&mut h, &last);
            press_to(&mut h, Key::Home, 0.0, &last);
            h.state_mut().in_window_menu = true;
            key(&mut h, Key::F10, Modifiers::NONE);
            assert!(h.state().menu_bar.open.is_some() && focused_on(&h, &last), "{theme:?}: F10 opens the bar's first menu");
            for key_ in [Key::PageDown, Key::End] {
                key(&mut h, key_, Modifiers::NONE);
                assert_eq!(scroll(&h), 0.0, "{theme:?}: {key_:?} with the menu bar open");
            }
            key(&mut h, Key::Escape, Modifiers::NONE);
            for pointer in [true, false] {
                press_to(&mut h, Key::Home, 0.0, &last);
                open_file_with(&mut h, Key::PageDown, Modifiers::NONE, pointer);
                assert_eq!(scroll(&h), 0.0, "{theme:?}: with the click that opens the menu bar, by the pointer: {pointer}");
                key(&mut h, Key::Escape, Modifiers::NONE);
                assert!(h.state().menu_bar.open.is_none(), "{theme:?}: Escape closed the menu bar, by the pointer: {pointer}");
                assert!(focused_on(&h, &last), "{theme:?}: back on the link");
            }
            h.state_mut().in_window_menu = false;
            focus_on(&mut h, &last);
            key(&mut h, Key::End, Modifiers::NONE);
            assert_eq!(scroll(&h), room, "{theme:?}: End with the menu bar closed");
            let at = rect_of(&h, "workspace.chat.composer").center();
            click(&mut h, at);
            h.event(egui::Event::Text("abc".into()));
            for (key_, typed, reads) in [(Key::Home, "x", "xabc"), (Key::End, "y", "xabcy"), (Key::PageUp, "", "xabcy")] {
                key(&mut h, key_, Modifiers::NONE);
                h.event(egui::Event::Text(typed.into()));
                h.run();
                assert_eq!((h.state().chat_panel.draft.as_str(), scroll(&h)), (reads, room), "{theme:?}: {key_:?} in the composer");
            }
        });
    }

    fn widen(h: &mut Harness<'static, Shell>) {
        let mut fonts = h.ctx.fonts(|f| f.definitions().clone());
        fonts.families.entry(egui::FontFamily::Name("ux-regular".into())).or_default().insert(0, "Hack".into());
        h.state_mut().fonts.give_next(fonts);
        h.step();
        let first = |h: &Harness<'static, Shell>| h.ctx.fonts(|f| f.definitions().families[&egui::FontFamily::Name("ux-regular".into())][0].clone());
        assert_ne!(first(h), "Hack", "the pass they are given in draws with the fonts before");
        h.run();
        assert_eq!(first(h), "Hack");
    }

    #[test]
    fn replies_are_laid_out_again_when_the_fonts_change() {
        in_both_appearances(|theme| {
            let reached = |wider_first: bool| {
                let (mut h, _rig) = long_chat_in(theme, wider_first);
                if !wider_first {
                    widen(&mut h);
                }
                focus_on(&mut h, &link(17));
                key(&mut h, Key::End, Modifiers::NONE);
                focus_on(&mut h, &link(1));
                assert!(whole(&h, &link(1)), "{theme:?}: the link is in view");
                let links = ids(&h).into_iter().filter(|i| i.starts_with("workspace.chat.link.")).map(|i| (rect_of(&h, &i), i));
                (scroll(&h), links.collect::<Vec<_>>())
            };
            assert_eq!(reached(false), reached(true), "{theme:?}: as laid out in the new fonts from the start");
        });
    }

    #[test]
    fn a_page_key_moves_at_least_a_line_in_a_short_transcript() {
        in_both_appearances(|theme| {
            let (mut h, _rig) = long_chat(theme);
            h.state_mut().chat_panel.draft = "1\n2\n3\n4\n5\n6".into();
            let line = crate::ux::types::UI.line;
            let short = |h: &Harness<'static, Shell>| h.state().chat_panel.area.unwrap().height() < 2.0 * line;
            for height in (400..1000).rev().step_by(8) {
                h.set_size(egui::vec2(1600.0, height as f32));
                h.run_steps(2);
                if short(&h) {
                    break;
                }
            }
            assert!(short(&h), "{theme:?}: a short transcript, {:?}", h.state().chat_panel.area);
            focus_on(&mut h, &link(17));
            let at = scroll(&h);
            assert!(at > line, "{theme:?}: room to move up ({at})");
            key(&mut h, Key::PageUp, Modifiers::NONE);
            assert_eq!(at - scroll(&h), line, "{theme:?}: Page Up moved a line");
        });
    }

    #[test]
    fn tab_and_shift_tab_reach_every_link_and_the_transcript_follows() {
        in_both_appearances(|theme| {
            let (mut h, _rig) = long_chat(theme);
            let order = (0..18).map(link).collect::<Vec<_>>();
            for back in [false, true] {
                let order: Vec<&String> = if back { order.iter().rev().collect() } else { order.iter().collect() };
                focus_on(&mut h, order[0]);
                assert!(whole(&h, order[0]), "{theme:?}: {} followed", order[0]);
                let mut landed = vec![order[0].clone()];
                while landed.len() < order.len() {
                    key(&mut h, Key::Tab, if back { Modifiers::SHIFT } else { Modifiers::NONE });
                    let on = order.iter().find(|id| focused_on(&h, id));
                    landed.push(on.map_or_else(|| format!("{:?}", h.ctx.memory(|m| m.focused())), |id| (*id).clone()));
                    if let Some(on) = on {
                        assert!(whole(&h, on), "{theme:?}: {on} in view, after {:?}", &landed[..landed.len() - 1]);
                    }
                }
                assert_eq!(landed.iter().collect::<Vec<_>>(), order, "{theme:?}: every link in turn");
            }
        });
    }

    #[test]
    fn tab_and_end_in_one_frame_bring_the_link_into_view_from_the_end() {
        in_both_appearances(|theme| {
            let (mut h, _rig) = long_chat(theme);
            let room = scroll(&h);
            focus_on(&mut h, &link(16));
            press_to(&mut h, Key::Home, 0.0, &link(16));
            for pressed in [true, false] {
                for key_ in [Key::Tab, Key::End] {
                    let event = egui::Event::Key { key: key_, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
                    h.input_mut().events.push(event);
                }
                h.step();
            }
            h.run();
            assert!(focused_on(&h, &link(17)) && whole(&h, &link(17)), "{theme:?}: the link Tab moved to is in view");
            assert!(scroll(&h) > room / 2.0, "{theme:?}: near the end, not the start ({} of {room})", scroll(&h));
        });
    }

    #[test]
    fn a_reply_coming_in_leaves_the_place_the_keys_paged_to() {
        in_both_appearances(|theme| {
            let (mut h, rig) = long_chat(theme);
            ask_in_chat(&mut h, "Question 6");
            chat_event(&mut h, &rig, ChatEvent::Text { delta: "Reading the model.".into() });
            let last = link(17);
            focus_on(&mut h, &last);
            let more = "\n\nThe order keeps its lines, and each line names a product and how many.";
            h.key_down(Key::PageUp);
            h.step();
            let paged = scroll(&h);
            assert!(rig.agents.emit(&crate::chat_fixture::key(h.state()), ChatEvent::Text { delta: more.into() }));
            h.key_up(Key::PageUp);
            h.run();
            assert!(!h.state().chat_panel.at_end, "{theme:?}: paged up off the end");
            assert!(scroll(&h) == paged && focused_on(&h, &last), "{theme:?}: the place stays as the reply grows");
            key(&mut h, Key::End, Modifiers::NONE);
            let end = scroll(&h);
            assert!(end > paged && h.state().chat_panel.at_end && focused_on(&h, &last), "{theme:?}: End went to the end");
            chat_event(&mut h, &rig, ChatEvent::Text { delta: more.into() });
            assert!(scroll(&h) > end && h.state().chat_panel.at_end, "{theme:?}: at the end, the end stays in view");
            focus_on(&mut h, &link(16));
            key(&mut h, Key::End, Modifiers::NONE);
            assert!(h.state().chat_panel.at_end && focused_on(&h, &link(16)), "{theme:?}: on link 16 at the end");
            assert!(rig.agents.emit(&crate::chat_fixture::key(h.state()), ChatEvent::Text { delta: more.repeat(30) }));
            h.key_down(Key::Tab);
            h.step();
            h.key_up(Key::Tab);
            h.run();
            assert!(focused_on(&h, &link(17)) && whole(&h, &link(17)), "{theme:?}: the link is in view after the long piece");
        });
    }

    const STOP: &str = "workspace.chat.transcript";

    fn boxes(h: &Harness<'static, Shell>) -> usize {
        ids(h).into_iter().filter(|i| i.starts_with("workspace.canvas.node.")).count()
    }

    fn ringed(h: &Harness<'static, Shell>) -> bool {
        let (focus, area) = (crate::ux::palette(h.state().state.theme.is_dark()).focus, h.state().chat_panel.area.unwrap());
        let ring = |s: &egui::Shape| matches!(s, egui::Shape::Rect(r) if r.stroke.color == egui::Color32::from(focus) && r.rect == area.shrink(2.0));
        h.output().shapes.iter().any(|c| ring(&c.shape))
    }

    fn plain_chat(theme: ThemeKind) -> (Harness<'static, Shell>, crate::chat_fixture::Rig) {
        let (mut h, rig) = chat_harness(theme, true);
        let text = "The order keeps its lines, and each line names a product and how many. ".repeat(6);
        for n in 0..6 {
            ask_in_chat(&mut h, &format!("Question {n}"));
            chat_event(&mut h, &rig, ChatEvent::Message { text: text.clone() });
            chat_event(&mut h, &rig, ChatEvent::TurnEnded(TurnEnd::Completed));
        }
        let no_link = !ids(&h).iter().any(|i| i.starts_with("workspace.chat.link."));
        assert!(h.state().chat_panel.at_end && scroll(&h) > 0.0 && no_link, "{theme:?}: at the end, no link in it");
        (h, rig)
    }

    #[test]
    fn the_transcript_takes_the_keyboard_for_its_page_keys_with_no_link_in_it() {
        in_both_appearances(|theme| {
            let (mut h, _rig) = plain_chat(theme);
            let (room, boxes_before) = (scroll(&h), boxes(&h));
            let page = h.state().chat_panel.area.unwrap().height() - crate::ux::types::UI.line;
            let node = h.get_by_label("Conversation").accesskit_node();
            assert_eq!(node.role(), egui::accesskit::Role::Log, "{theme:?}: a screen reader hears what it is");
            h.event(egui::Event::PointerMoved(egui::pos2(10.0, 600.0)));
            focus_on(&mut h, "workspace.chat.badge");
            assert!(!ringed(&h), "{theme:?}: no ring while the badge has the keyboard");
            for _ in 0..8 {
                if focused_on(&h, STOP) {
                    break;
                }
                key(&mut h, Key::Tab, Modifiers::NONE);
            }
            assert!(focused_on(&h, STOP) && ringed(&h), "{theme:?}: Tab reached the transcript, ringed, not {:?}", focused(&h));
            assert_eq!(scroll(&h), room, "{theme:?}: the keyboard coming to it moved nothing");
            h.key_down(Key::PageUp);
            h.step();
            h.step();
            let asked = h.ctx.repaint_causes().iter().any(|c| c.file.ends_with("chat_view.rs"));
            assert!(asked, "{theme:?}: Page Up asks for the frame that draws it: {:?}", h.ctx.repaint_causes());
            h.key_up(Key::PageUp);
            h.run();
            assert_eq!(scroll(&h), room - page, "{theme:?}: Page Up");
            press_to(&mut h, Key::Home, 0.0, STOP);
            press_to(&mut h, Key::PageDown, page, STOP);
            press_to(&mut h, Key::End, room, STOP);
            h.state_mut().canvas.focused = true;
            key(&mut h, Key::Delete, Modifiers::NONE);
            assert!(focused_on(&h, STOP) && boxes(&h) == boxes_before, "{theme:?}: Delete left the canvas alone");
            h.state_mut().in_window_menu = true;
            key(&mut h, Key::F10, Modifiers::NONE);
            assert!(h.state().menu_bar.open.is_some() && focused_on(&h, STOP), "{theme:?}: F10 opens the bar's first menu");
            key(&mut h, Key::Home, Modifiers::NONE);
            assert_eq!(scroll(&h), room, "{theme:?}: Home with the menu bar open");
            key(&mut h, Key::Escape, Modifiers::NONE);
            for pointer in [true, false] {
                focus_on(&mut h, STOP);
                open_file_with(&mut h, Key::Home, Modifiers::NONE, pointer);
                assert_eq!(scroll(&h), room, "{theme:?}: with the click that opens the menu bar, by the pointer: {pointer}");
                key(&mut h, Key::Escape, Modifiers::NONE);
                assert!(h.state().menu_bar.open.is_none(), "{theme:?}: Escape closed the menu bar, by the pointer: {pointer}");
            }
            h.state_mut().in_window_menu = false;
            focus_on(&mut h, "workspace.chat.composer");
            h.event(egui::Event::Text("abc".into()));
            key(&mut h, Key::Home, Modifiers::NONE);
            h.event(egui::Event::Text("x".into()));
            h.run();
            assert_eq!((h.state().chat_panel.draft.as_str(), scroll(&h)), ("xabc", room), "{theme:?}: Home in the composer");
            h.ctx.memory_mut(|m| m.surrender_focus(crate::widgets::egui_id("workspace.chat.composer")));
            h.state_mut().canvas.focused = true;
            key(&mut h, Key::Delete, Modifiers::NONE);
            assert!(boxes(&h) < boxes_before, "{theme:?}: Delete took Order off the diagram");
        });
    }

    fn long_history(theme: ThemeKind) -> (Harness<'static, Shell>, crate::chat_fixture::Rig) {
        use crate::chat_store::{Row, fake::Kept};
        let (mut h, rig) = chat_harness(theme, true);
        for n in 0..19_u64 {
            let id = (h.state().services.ids.clone().unwrap())();
            let (origin, title) = (format!("Chat {}", n + 6), format!("An older question {n}"));
            let row = Row {
                id,
                origin,
                title,
                provider: crate::ai_agents::Provider::Claude,
                model: "sonnet".into(),
                updated_at: 1_793_000_000 - n * 3600,
                messages: 2,
                removed: Default::default(),
            };
            rig.store.hold(Kept { row, turns: Vec::new(), messages: Vec::new(), calls: Vec::new(), ends: Vec::new() });
        }
        crate::chat_fixture::history(h.state_mut(), &rig).unwrap();
        h.run();
        assert!(has_id(&h, &row(0)) && !has_id(&h, &row(23)), "{theme:?}: the last row under the fold");
        (h, rig)
    }

    fn row(i: usize) -> String {
        format!("workspace.chat.history.{i}")
    }

    fn row_whole(h: &Harness<'static, Shell>, i: usize) -> bool {
        let (r, foot) = (rect_of(h, &row(i)), rect_of(h, "workspace.panel.resize").bottom());
        let first = r.top() - i as f32 * 50.0 + h.state().chat_panel.history_scroll;
        r.top() >= first && r.bottom() <= foot
    }

    fn press_to_row(h: &mut Harness<'static, Shell>, key_: Key, to: usize) {
        key(h, key_, Modifiers::NONE);
        assert!(focused_on(h, &row(to)) && row_whole(h, to), "{key_:?}: on {:?}, not row {to}", focused(h));
    }

    #[test]
    fn the_page_keys_move_the_keyboard_through_the_history() {
        in_both_appearances(|theme| {
            let (mut h, _rig) = long_history(theme);
            let scroll = |h: &Harness<'static, Shell>| h.state().chat_panel.history_scroll;
            key(&mut h, Key::End, Modifiers::NONE);
            assert!(scroll(&h) == 0.0 && focused(&h).is_none(), "{theme:?}: with the keyboard nowhere");
            let top = rect_of(&h, &row(0)).top();
            focus_on(&mut h, &row(0));
            for (key_, to) in [(Key::PageDown, 14), (Key::PageDown, 23), (Key::Home, 0), (Key::End, 23), (Key::PageUp, 9), (Key::PageUp, 0)] {
                press_to_row(&mut h, key_, to);
            }
            assert_eq!(scroll(&h), 0.0, "{theme:?}: back at the top");
            press_to_row(&mut h, Key::End, 23);
            h.key_down(Key::Home);
            h.step();
            assert_eq!(rect_of(&h, &row(0)).top(), top, "{theme:?}: Home's own frame draws the list from its top");
            h.key_up(Key::Home);
            h.run();
            key(&mut h, Key::End, Modifiers::CTRL.plus(Modifiers::COMMAND));
            assert!(focused_on(&h, &row(0)) && scroll(&h) == 0.0, "{theme:?}: not with the control key");
            for (key_, modifiers, menu) in [(Key::F10, Modifiers::SHIFT, true), (Key::Backspace, Modifiers::NONE, false)] {
                key(&mut h, key_, modifiers);
                focus_on(&mut h, &row(0));
                let open = if menu { h.state().chat_panel.row_menu.is_some() } else { h.state().chat_panel.ask.is_some() };
                assert!(open, "{theme:?}: {key_:?} opens over the row, the keyboard on {:?}", focused(&h));
                key(&mut h, Key::End, Modifiers::NONE);
                assert!(scroll(&h) == 0.0 && !has_id(&h, &row(23)), "{theme:?}: not with what {key_:?} opened");
                key(&mut h, Key::Escape, Modifiers::NONE);
                h.run();
                let closed = h.state().chat_panel.row_menu.is_none() && h.state().chat_panel.ask.is_none();
                assert!(closed && focused_on(&h, &row(0)), "{theme:?}: Escape gives the row the keyboard back");
            }
            h.state_mut().in_window_menu = true;
            key(&mut h, Key::F10, Modifiers::NONE);
            assert!(h.state().menu_bar.open.is_some() && focused_on(&h, &row(0)), "{theme:?}: F10 opens the bar's first menu");
            key(&mut h, Key::End, Modifiers::NONE);
            assert_eq!(scroll(&h), 0.0, "{theme:?}: not with the menu bar open");
            key(&mut h, Key::Escape, Modifiers::NONE);
            focus_on(&mut h, &row(0));
            for pointer in [true, false] {
                open_file_with(&mut h, Key::End, Modifiers::NONE, pointer);
                assert_eq!(scroll(&h), 0.0, "{theme:?}: not in the frame of the click that opens the bar, by the pointer: {pointer}");
                key(&mut h, Key::Escape, Modifiers::NONE);
                focus_on(&mut h, &row(0));
            }
            press_to_row(&mut h, Key::End, 23);
        });
    }

    #[test]
    fn tab_and_shift_tab_reach_every_row_of_the_history_and_it_follows() {
        in_both_appearances(|theme| {
            let (mut h, _rig) = long_history(theme);
            focus_on(&mut h, &row(0));
            h.key_down(Key::Tab);
            h.step();
            h.step();
            let asked = h.ctx.repaint_causes().iter().any(|c| c.file.ends_with("chat_view.rs"));
            assert!(asked, "{theme:?}: Tab asks for the frame that follows it: {:?}", h.ctx.repaint_causes());
            h.key_up(Key::Tab);
            h.run();
            let forth = (0..24).map(row).collect::<Vec<_>>();
            let back = (0..24).rev().map(row).collect::<Vec<_>>();
            for (order, shift) in [(&forth, false), (&back, true)] {
                focus_on(&mut h, &order[0]);
                let mut landed = vec![order[0].clone()];
                while landed.len() < order.len() {
                    key(&mut h, Key::Tab, if shift { Modifiers::SHIFT } else { Modifiers::NONE });
                    let on = focused(&h).unwrap_or_default();
                    let at = (0..24).find(|&i| on == row(i));
                    assert!(at.is_some_and(|i| row_whole(&h, i)), "{theme:?}: {on} in view, after {landed:?}");
                    landed.push(on);
                }
                assert_eq!(&landed, order, "{theme:?}: every row in turn, Shift: {shift}");
            }
            for (to, dy, key_) in [(0, -20.0, Key::Home), (23, 20.0, Key::End)] {
                press_to_row(&mut h, key_, to);
                let at = rect_of(&h, &row(to)).center();
                h.event(egui::Event::PointerMoved(at));
                let (unit, phase, source) = (egui::MouseWheelUnit::Point, egui::TouchPhase::Move, egui::MouseWheelSource::Wheel);
                h.event(egui::Event::MouseWheel { unit, delta: egui::vec2(0.0, dy), modifiers: Modifiers::NONE, phase, source });
                h.run_steps(12);
                h.run();
                assert!(focused_on(&h, &row(to)) && !row_whole(&h, to), "{theme:?}: the wheel cut row {to}, the keyboard on it");
                press_to_row(&mut h, key_, to);
            }
            h.event(egui::Event::PointerMoved(egui::pos2(10.0, 600.0)));
            for (from, scroll, shift, to) in [(15, 19.0, false, 16), (5, 249.0, true, 4)] {
                focus_on(&mut h, &row(from));
                h.state_mut().chat_panel.history_scroll = scroll;
                h.run();
                assert!(row_whole(&h, from) && !has_id(&h, &row(to)), "{theme:?}: row {to} just out of view");
                key(&mut h, Key::Tab, if shift { Modifiers::SHIFT } else { Modifiers::NONE });
                assert!(focused_on(&h, &row(to)) && row_whole(&h, to), "{theme:?}: Tab reached row {to}, Shift: {shift}");
            }
        });
    }

    #[test]
    fn in_the_smallest_window_tab_and_the_page_keys_reach_every_row_of_the_history() {
        in_both_appearances(|theme| {
            let (mut h, _rig, _) = chat_history(theme);
            h.set_size(egui::vec2(1600.0, 400.0));
            h.run();
            assert!(row_whole(&h, 2) && !row_whole(&h, 3) && !has_id(&h, &row(4)), "{theme:?}: the fourth row cut, the fifth out of view");
            focus_on(&mut h, &row(2));
            press_to_row(&mut h, Key::Tab, 3);
            press_to_row(&mut h, Key::Tab, 4);
            press_to_row(&mut h, Key::Home, 0);
            press_to_row(&mut h, Key::End, 4);
            press_to_row(&mut h, Key::Home, 0);
            if let Some(Ok(rows)) = h.state_mut().chat_panel.history.as_mut() {
                rows[1].entry = Err("its provider is not one Archforge knows".into());
                rows[2].entry = Err("its provider is not one Archforge knows".into());
            }
            h.run();
            press_to_row(&mut h, Key::PageDown, 3);
            press_to_row(&mut h, Key::PageUp, 0);
        });
    }

    #[test]
    fn tab_and_shift_tab_reach_the_next_readable_row_past_unreadable_ones() {
        in_both_appearances(|theme| {
            let (mut h, _rig) = long_history(theme);
            h.set_size(egui::vec2(1600.0, 400.0));
            h.event(egui::Event::PointerMoved(egui::pos2(10.0, 600.0)));
            if let Some(Ok(rows)) = h.state_mut().chat_panel.history.as_mut() {
                for listed in &mut rows[3..7] {
                    listed.entry = Err("its provider is not one Archforge knows".into());
                }
            }
            h.run();
            focus_on(&mut h, &row(2));
            assert!(row_whole(&h, 2) && !has_id(&h, &row(7)), "{theme:?}: the eighth row far under the list's foot");
            press_to_row(&mut h, Key::Tab, 7);
            assert!(!has_id(&h, &row(2)), "{theme:?}: the third row far above the list's top");
            key(&mut h, Key::Tab, Modifiers::SHIFT);
            assert!(focused_on(&h, &row(2)) && row_whole(&h, 2), "{theme:?}: Shift+Tab is back on the third row, not {:?}", focused(&h));
        });
    }
}

#[test]
fn the_history_lists_the_projects_conversations_and_opens_one_whole_and_read_only() {
    use crate::chat::ChatEvent;
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    let at = rect_of(&h, "workspace.chat.allow-changes").center();
    click(&mut h, at);
    ask_in_chat(&mut h, "First question");
    chat_event(&mut h, &rig, ChatEvent::Message { text: "First answer".into() });
    chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
    let first = h.state().chat_panel.chat.as_ref().unwrap().id;
    let at = rect_of(&h, "workspace.chat.new").center();
    click(&mut h, at);
    assert!(painted_has(&h, "Ask about Commerce platform"), "a new conversation");
    ask_in_chat(&mut h, "Second question");
    chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
    let at = rect_of(&h, "workspace.chat.history").center();
    click(&mut h, at);
    assert!(painted_has(&h, "SAVED WITH COMMERCE PLATFORM"), "{:?}", painted(&h));
    assert!(painted_has(&h, "Conversations are kept in the project, so they travel with it and never show in another project."));
    let rows: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with("workspace.chat.history.")).collect();
    assert_eq!(rows.len(), 2);
    assert!(painted_has(&h, "Today 14:26 · Claude · 2 messages") && painted_has(&h, "Today 14:26 · Claude · 1 message"), "{:?}", painted(&h));
    let at = rect_of(&h, "workspace.chat.history.1").center();
    click(&mut h, at);
    let shown = h.state().chat_panel.chat.as_ref().unwrap();
    assert_eq!((shown.id, shown.turns.len(), shown.allow_changes), (first, 1, false));
    assert!(painted_has(&h, "First question") && painted_has(&h, "First answer"), "{:?}", painted(&h));
    let starts = chat_calls(&rig).0;
    ask_in_chat(&mut h, "Go on");
    let started = rig.agents.started.lock().unwrap().clone();
    assert_eq!(started.len(), starts + 1);
    let last = started.last().unwrap();
    assert_eq!((last.origin.as_str(), last.resume, last.allow_changes), ("Chat 1", true, false));
    assert_eq!(kept_chat(&h, &rig).turns.len(), 2, "its turns go on from where they were");
}

#[test]
fn a_removed_chip_stays_removed_when_the_conversation_is_opened_again() {
    use crate::chat::ChatEvent;
    use crate::chat_panel::Chip;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        let at = rect_of(&h, "workspace.chat.chip.diagram.remove").center();
        click(&mut h, at);
        ask_in_chat(&mut h, "Which classes have no description yet?");
        assert_eq!(*rig.store.log.lock().unwrap(), ["create", "chips", "ask"], "{theme:?}: kept once the conversation is made");
        chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
        let first = h.state().chat_panel.chat.as_ref().unwrap().id;
        assert_eq!(rig.store.kept(first).unwrap().row.removed, std::collections::BTreeSet::from([Chip::Diagram]), "{theme:?}");
        let at = rect_of(&h, "workspace.chat.new").center();
        click(&mut h, at);
        assert!(ids(&h).iter().any(|i| i == "workspace.chat.chip.diagram.remove"), "{theme:?}: a new conversation has every chip");
        ask_in_chat(&mut h, "Second question");
        chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
        let at = rect_of(&h, "workspace.chat.history").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.chat.history.1").center();
        click(&mut h, at);
        h.run();
        assert_eq!(h.state().chat_panel.chat.as_ref().map(|c| c.id), Some(first), "{theme:?}");
        let shown = ids(&h);
        assert!(!shown.iter().any(|i| i == "workspace.chat.chip.diagram.remove"), "{theme:?}: still removed");
        assert!(shown.iter().any(|i| i == "workspace.chat.chip.project.remove"), "{theme:?}: the others stay");
        ask_in_chat(&mut h, "Go on");
        let sent = sent_texts(&rig).last().cloned().unwrap_or_default();
        assert!(sent.starts_with("Go on") && sent.contains("project \"Commerce platform\""), "{theme:?}: {sent}");
        assert!(!sent.contains("open diagram"), "{theme:?}: the removed chip is not sent: {sent}");
    }
}

#[test]
fn putting_a_removed_chip_back_is_kept_with_the_conversation() {
    use crate::chat::ChatEvent;
    use crate::chat_panel::Chip;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        ask_in_chat(&mut h, "Describe Order.");
        chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
        let first = h.state().chat_panel.chat.as_ref().unwrap().id;
        let at = rect_of(&h, "workspace.chat.chip.selection.remove").center();
        click(&mut h, at);
        assert_eq!(rig.store.log.lock().unwrap().last().copied(), Some("chips"), "{theme:?}: kept at once");
        assert_eq!(rig.store.kept(first).unwrap().row.removed, std::collections::BTreeSet::from([Chip::Selection]), "{theme:?}");
        crate::chat_panel::set_chip(h.state_mut(), Chip::Selection, false);
        h.run();
        assert!(rig.store.kept(first).unwrap().row.removed.is_empty(), "{theme:?}: put back, and kept so");
        let writes = rig.store.log.lock().unwrap().len();
        crate::chat_panel::set_chip(h.state_mut(), Chip::Selection, false);
        assert_eq!(rig.store.log.lock().unwrap().len(), writes, "{theme:?}: nothing changed, nothing written");
        let at = rect_of(&h, "workspace.chat.new").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.chat.history").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.chat.history.0").center();
        click(&mut h, at);
        h.run();
        assert_eq!(h.state().chat_panel.chat.as_ref().map(|c| c.id), Some(first), "{theme:?}");
        assert!(ids(&h).iter().any(|i| i == "workspace.chat.chip.selection.remove"), "{theme:?}: back");
        ask_in_chat(&mut h, "And Payment?");
        let sent = sent_texts(&rig).last().cloned().unwrap_or_default();
        assert!(sent.contains("selected \"Order\""), "{theme:?}: {sent}");
    }
}

#[test]
fn a_refused_chip_removal_is_kept_again_with_the_next_question() {
    use crate::chat::ChatEvent;
    use crate::chat_panel::Chip;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        ask_in_chat(&mut h, "Describe Order.");
        chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
        let first = h.state().chat_panel.chat.as_ref().unwrap().id;
        *rig.store.refuse.lock().unwrap() = Some("the disk is full".into());
        let at = rect_of(&h, "workspace.chat.chip.diagram.remove").center();
        click(&mut h, at);
        h.run();
        assert!(!ids(&h).iter().any(|i| i == "workspace.chat.chip.diagram.remove"), "{theme:?}: still removed here");
        assert!(painted_has(&h, "This conversation could not be saved: the disk is full"), "{theme:?}: {:?}", painted(&h));
        assert!(rig.store.kept(first).unwrap().row.removed.is_empty(), "{theme:?}: not kept yet");
        *rig.store.refuse.lock().unwrap() = None;
        ask_in_chat(&mut h, "And Payment?");
        let log = rig.store.log.lock().unwrap().clone();
        assert_eq!(log[log.len() - 2..], ["chips", "ask"], "{theme:?}: {log:?}");
        assert_eq!(rig.store.kept(first).unwrap().row.removed, std::collections::BTreeSet::from([Chip::Diagram]), "{theme:?}");
        let sent = sent_texts(&rig).last().cloned().unwrap_or_default();
        assert!(sent.starts_with("And Payment?") && !sent.contains("open diagram"), "{theme:?}: {sent}");
    }
}

fn refuse_held(rig: &crate::chat_fixture::Rig, why: &str) {
    for (_, tx) in rig.store.held.lock().unwrap().drain(..) {
        let _ = tx.send(Err(crate::chat_store::Refusal::Failed(why.into())));
    }
}

#[test]
fn a_question_waits_for_an_unanswered_chip_removal_and_stays_when_it_is_refused() {
    use crate::chat::ChatEvent;
    use crate::chat_panel::Chip;
    use std::sync::atomic::Ordering::SeqCst;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        ask_in_chat(&mut h, "Describe Order.");
        chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
        let first = h.state().chat_panel.chat.as_ref().unwrap().id;
        let sent = sent_texts(&rig).len();
        let asks = |rig: &crate::chat_fixture::Rig| rig.store.log.lock().unwrap().iter().filter(|k| **k == "ask").count();
        let asked = asks(&rig);
        rig.store.hold.store(true, SeqCst);
        let at = rect_of(&h, "workspace.chat.chip.diagram.remove").center();
        click(&mut h, at);
        ask_in_chat(&mut h, "And Payment?");
        let log = rig.store.log.lock().unwrap().clone();
        assert_eq!(log[log.len() - 2..], ["chips", "chips"], "{theme:?}: the set is kept again first, the question waits: {log:?}");
        assert_eq!(sent_texts(&rig).len(), sent, "{theme:?}: nothing sent yet");
        refuse_held(&rig, "the disk is full");
        rig.store.hold.store(false, SeqCst);
        h.run();
        assert!(painted_has(&h, "This conversation could not be saved: the disk is full"), "{theme:?}: {:?}", painted(&h));
        assert_eq!(h.state().chat_panel.draft, "And Payment?", "{theme:?}");
        assert_eq!(asks(&rig), asked, "{theme:?}: the question was not written");
        assert_eq!(sent_texts(&rig).len(), sent, "{theme:?}: not sent");
        assert!(rig.store.kept(first).unwrap().row.removed.is_empty(), "{theme:?}");
        crate::chat_panel::send(h.state_mut());
        for _ in 0..3 {
            h.run();
        }
        let log = rig.store.log.lock().unwrap().clone();
        assert_eq!(log[log.len() - 2..], ["chips", "ask"], "{theme:?}: {log:?}");
        assert_eq!(rig.store.kept(first).unwrap().row.removed, std::collections::BTreeSet::from([Chip::Diagram]), "{theme:?}");
        let last = sent_texts(&rig).last().cloned().unwrap_or_default();
        assert!(last.starts_with("And Payment?") && !last.contains("open diagram"), "{theme:?}: {last}");
    }
}

#[test]
fn a_late_refused_chip_removal_is_said_without_other_input() {
    use crate::chat::ChatEvent;
    use std::sync::atomic::Ordering::SeqCst;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        ask_in_chat(&mut h, "Describe Order.");
        chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
        rig.store.hold.store(true, SeqCst);
        let at = rect_of(&h, "workspace.chat.chip.diagram.remove").center();
        click(&mut h, at);
        assert!(crate::chat_panel::waiting(h.state()), "{theme:?}: the panel keeps looking while the removal is unanswered");
        refuse_held(&rig, "the disk is full");
        rig.store.hold.store(false, SeqCst);
        h.run();
        assert!(painted_has(&h, "This conversation could not be saved: the disk is full"), "{theme:?}: {:?}", painted(&h));
        assert!(!crate::chat_panel::waiting(h.state()), "{theme:?}: answered");
    }
}

fn chat_history(theme: ThemeKind) -> (Harness<'static, Shell>, crate::chat_fixture::Rig, Vec<archforge_mof::Uuid>) {
    let (mut h, rig) = chat_harness(theme, true);
    let chats = crate::chat_fixture::history(h.state_mut(), &rig).unwrap();
    h.run();
    (h, rig, chats)
}

fn point_at(h: &mut Harness<'static, Shell>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    h.run();
}

fn focused(h: &Harness<'static, Shell>) -> Option<String> {
    let id = h.ctx.memory(|m| m.focused())?;
    h.state().widgets().iter().find(|w| crate::widgets::egui_id(&w.id) == id).map(|w| w.id.clone())
}

fn focus_on(h: &mut Harness<'static, Shell>, id: &str) {
    h.ctx.memory_mut(|m| m.request_focus(crate::widgets::egui_id(id)));
    h.run();
}

fn later(h: &mut Harness<'static, Shell>, rig: &crate::chat_fixture::Rig, secs: u64) {
    rig.now.fetch_add(secs, std::sync::atomic::Ordering::Relaxed);
    h.run();
}

fn forgotten(rig: &crate::chat_fixture::Rig) -> Vec<String> {
    rig.agents.forgotten.lock().unwrap().clone()
}

#[test]
fn the_bin_asks_first_and_undo_on_the_toast_brings_the_conversation_back_whole() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig, chats) = chat_history(theme);
        let review = chats[2];
        let whole = rig.store.kept(review).unwrap();
        let undo_label = h.state().session.as_ref().and_then(|s| s.undo_label().map(str::to_string));
        assert!(!ids(&h).iter().any(|i| i == "workspace.chat.history.2.delete"), "no bin before the pointer comes");
        let row = rect_of(&h, "workspace.chat.history.2");
        point_at(&mut h, row.center());
        let bin = rect_of(&h, "workspace.chat.history.2.delete");
        assert!(row.contains(bin.center()) && bin.center().x > row.center().x, "{theme:?}: the bin at the row's right");
        click(&mut h, bin.center());
        for line in [
            "Delete this conversation?",
            "Review the checkout package · 12 messages with Codex, yesterday",
            "It is removed from this project's conversation list.",
            "Cancel",
            "Delete",
        ] {
            assert!(painted_has(&h, line), "{theme:?}: {line:?} in {:?}", painted(&h));
        }
        assert!(painted(&h).iter().any(|t| t.starts_with("It stays in the project's saved history: anyone with a copy")), "{theme:?}");
        assert!(!painted_has(&h, "Its reply in progress stops first."), "no reply runs");
        assert_eq!(focused(&h).as_deref(), Some("workspace.chat.delete.cancel"), "{theme:?}: the focus starts on Cancel");
        for more in NOT_ALONE {
            key(&mut h, egui::Key::Escape, more);
            assert!(h.state().chat_panel.ask.is_some(), "{theme:?}: Escape with {more:?} cancels nothing");
        }
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        h.run();
        assert!(h.state().chat_panel.ask.is_none() && rig.store.kept(review).is_some(), "Escape cancels");
        assert_eq!(focused(&h).as_deref(), Some("workspace.chat.history.2"), "{theme:?}: the focus is back on the row");
        point_at(&mut h, row.center());
        let bin = rect_of(&h, "workspace.chat.history.2.delete");
        click(&mut h, bin.center());
        let at = rect_of(&h, "workspace.chat.delete.confirm").center();
        click(&mut h, at);
        h.run();
        assert!(rig.store.kept(review).is_none(), "{theme:?}: deleted");
        assert_eq!(rig.store.log.lock().unwrap().iter().filter(|k| **k == "delete").count(), 1);
        assert!(!painted(&h).iter().any(|t| t == "Review the checkout package"), "{theme:?}: gone from the list");
        assert!(painted_has(&h, "Review the checkout package deleted · still in the project's saved history"), "{theme:?}: {:?}", painted(&h));
        assert!(painted_has(&h, "Undo"));
        assert_eq!(focused(&h).as_deref(), Some("workspace.chat.history.2"), "{theme:?}: the next row takes the keyboard");
        assert_eq!(h.state().session.as_ref().and_then(|s| s.undo_label().map(str::to_string)), undo_label, "the model's undo is untouched");
        assert_eq!(h.state().chat_panel.chat.as_ref().map(|c| c.id), Some(chats[0]), "the open conversation stays open");
        assert!(forgotten(&rig).is_empty(), "the folder waits while Undo is offered");
        let at = rect_of(&h, "workspace.chat.toast.undo").center();
        click(&mut h, at);
        h.run();
        let back = rig.store.kept(review).unwrap();
        assert_eq!((back.row, back.turns, back.messages), (whole.row.clone(), whole.turns.clone(), whole.messages.clone()), "{theme:?}: whole");
        assert!(!ids(&h).iter().any(|i| i == "workspace.chat.toast"), "the toast is gone");
        h.run();
        assert!(painted(&h).iter().any(|t| t == "Review the checkout package"), "{theme:?}: back in the list");
        assert_eq!(focused(&h).as_deref(), Some("workspace.chat.history.2"), "{theme:?}: in its place, with the keyboard on it");
        later(&mut h, &rig, 60);
        assert!(forgotten(&rig).is_empty(), "{theme:?}: a conversation brought back keeps its folder");
        assert!(!crate::settings::keyboard_last(&h.ctx));
    }
}

#[test]
fn the_menu_and_the_keys_ask_the_same_and_the_folder_goes_only_when_the_toast_closes() {
    let (mut h, rig, chats) = chat_history(ThemeKind::Light);
    let row = rect_of(&h, "workspace.chat.history.0");
    h.state_mut().canvas.focused = true;
    let selected = h.state().session.as_ref().unwrap().view().selection.clone();
    let revision = h.state().session.as_ref().unwrap().revision();
    right_click(&mut h, row.center());
    for k in [egui::Key::ArrowDown, egui::Key::ArrowUp, egui::Key::Backspace] {
        key(&mut h, k, egui::Modifiers::NONE);
    }
    let session = h.state().session.as_ref().unwrap();
    assert_eq!((session.revision(), &session.view().selection), (revision, &selected), "the canvas took none of the menu's keys");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    right_click(&mut h, row.center());
    assert!(ids(&h).iter().any(|i| i == "workspace.chat.history.menu.open") && painted_has(&h, "Delete conversation"), "{:?}", painted(&h));
    let at = rect_of(&h, "workspace.chat.history.menu.delete").center();
    click(&mut h, at);
    assert!(h.state().chat_panel.ask.as_ref().is_some_and(|a| a.chat == chats[0]), "the menu's item asks");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    focus_on(&mut h, "workspace.chat.history.0");
    for (k, more) in [egui::Key::Backspace, egui::Key::Delete, egui::Key::Menu].into_iter().flat_map(|k| NOT_ALONE.map(|m| (k, m))) {
        key(&mut h, k, more);
        let quiet = h.state().chat_panel.ask.is_none() && h.state().chat_panel.row_menu.is_none();
        assert!(quiet && focused(&h).as_deref() == Some("workspace.chat.history.0"), "{k:?} with {more:?}");
    }
    for (k, m, menu) in [
        (egui::Key::Backspace, egui::Modifiers::NONE, false),
        (egui::Key::Delete, egui::Modifiers::NONE, false),
        (egui::Key::Menu, egui::Modifiers::NONE, true),
        (egui::Key::F10, egui::Modifiers::SHIFT, true),
    ] {
        focus_on(&mut h, "workspace.chat.history.0");
        point_at(&mut h, egui::pos2(10.0, 600.0));
        key(&mut h, egui::Key::Tab, egui::Modifiers::SHIFT);
        key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
        assert_eq!(focused(&h).as_deref(), Some("workspace.chat.history.0"));
        assert!(ids(&h).iter().any(|i| i == "workspace.chat.history.0.delete"), "the bin shows on the row the keyboard is on");
        key(&mut h, k, m);
        h.run();
        if menu {
            assert!(
                h.state().chat_panel.row_menu.as_ref().is_some_and(|r| r.chat == chats[0] && r.reached == Some(0)),
                "{k:?} opens the menu, Open reached"
            );
            for (k, more) in [egui::Key::ArrowDown, egui::Key::Enter, egui::Key::Escape].into_iter().flat_map(|k| NOT_ALONE.map(|m| (k, m))) {
                key(&mut h, k, more);
                let open = h.state().chat_panel.row_menu.as_ref().is_some_and(|r| r.reached == Some(0));
                assert!(open && h.state().chat_panel.ask.is_none(), "{k:?} with {more:?}");
            }
            key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
            key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        }
        assert!(h.state().chat_panel.ask.as_ref().is_some_and(|a| a.chat == chats[0]), "{k:?} asks");
        assert!(crate::settings::keyboard_last(&h.ctx), "the keyboard was used last: focus rings show");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(h.state().chat_panel.ask.is_none());
    }
    focus_on(&mut h, "workspace.chat.history.0");
    key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
    key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(focused(&h).as_deref(), Some("workspace.chat.delete.confirm"), "Tab reaches Delete");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    let key_of = chats[0].to_string();
    assert!(rig.store.kept(chats[0]).is_none());
    h.ctx.memory_mut(|m| m.surrender_focus(crate::widgets::egui_id("workspace.chat.history.0")));
    key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
    h.run();
    assert!(rig.store.kept(chats[0]).is_none() && !rig.store.log.lock().unwrap().contains(&"restore"), "⌘Z never restores");
    let at = rect_of(&h, "workspace.chat.new").center();
    click(&mut h, at);
    ask_in_chat(&mut h, "A new question");
    assert_eq!(h.state().chat_panel.chat.as_ref().and_then(|c| c.origin.clone()).as_deref(), Some("Chat 6"));
    let at = rect_of(&h, "workspace.chat.history").center();
    click(&mut h, at);
    let toast = rect_of(&h, "workspace.chat.toast");
    point_at(&mut h, toast.center());
    for _ in 0..6 {
        later(&mut h, &rig, 5);
    }
    assert!(ids(&h).iter().any(|i| i == "workspace.chat.toast"), "held while the pointer is on it");
    point_at(&mut h, egui::pos2(10.0, 600.0));
    focus_on(&mut h, "workspace.chat.toast.undo");
    for _ in 0..6 {
        later(&mut h, &rig, 5);
    }
    assert!(ids(&h).iter().any(|i| i == "workspace.chat.toast"), "held while the keyboard is on Undo");
    h.ctx.memory_mut(|m| m.surrender_focus(crate::widgets::egui_id("workspace.chat.toast.undo")));
    later(&mut h, &rig, 7);
    assert!(ids(&h).iter().any(|i| i == "workspace.chat.toast") && forgotten(&rig).is_empty(), "still within its eight seconds");
    later(&mut h, &rig, 2);
    h.run();
    assert!(!ids(&h).iter().any(|i| i == "workspace.chat.toast"), "closed");
    assert_eq!(forgotten(&rig), [key_of], "its folder goes once the toast closed, and only its");
}

#[test]
fn shift_f10_opens_a_conversations_menu_only_with_shift_alone() {
    use egui::Modifiers as M;
    in_both_appearances(|theme| {
        let (mut h, _rig, chats) = chat_history(theme);
        focus_on(&mut h, "workspace.chat.history.0");
        for more in [M::ALT, M::CTRL, M::MAC_CMD | M::COMMAND, M::CTRL | M::COMMAND] {
            key(&mut h, egui::Key::F10, M::SHIFT | more);
            let row = focused_on(&h, "workspace.chat.history.0");
            assert!(h.state().chat_panel.row_menu.is_none() && row, "{theme:?}: {more:?} more opens nothing");
        }
        key(&mut h, egui::Key::F10, M::SHIFT);
        assert!(h.state().chat_panel.row_menu.as_ref().is_some_and(|r| r.chat == chats[0]), "{theme:?}: ⇧F10 opens the row's menu");
    });
}

#[test]
fn the_open_conversation_stops_first_and_gives_way_to_the_next_one() {
    use crate::chat::ChatEvent;
    let (mut h, rig, chats) = chat_history(ThemeKind::Light);
    let at = rect_of(&h, "workspace.chat.history").center();
    click(&mut h, at);
    ask_in_chat(&mut h, "And the rest?");
    chat_event(&mut h, &rig, ChatEvent::Text { delta: "So far".into() });
    h.state_mut().chat_panel.view = crate::chat_panel::View::History;
    h.run();
    let row = rect_of(&h, "workspace.chat.history.0");
    point_at(&mut h, row.center());
    let bin = rect_of(&h, "workspace.chat.history.0.delete");
    click(&mut h, bin.center());
    assert!(painted_has(&h, "Its reply in progress stops first."), "{:?}", painted(&h));
    let at = rect_of(&h, "workspace.chat.delete.confirm").center();
    click(&mut h, at);
    h.run();
    let log = rig.store.log.lock().unwrap().clone();
    let at = log.iter().position(|k| *k == "delete").unwrap();
    assert_eq!(&log[at - 2..=at], ["reply", "end", "delete"], "stopped and written first: {log:?}");
    let deleted = rig.store.deleted.lock().unwrap().last().unwrap().1.clone();
    assert_eq!(deleted.turns.last().unwrap().outcome, crate::chat_store::Outcome::Stopped);
    assert!(
        deleted.messages.iter().any(|m| matches!(&m.body, crate::chat_store::StoredBody::Reply { text, complete: false, .. } if text == "So far"))
    );
    assert!(rig.agents.running.lock().unwrap().is_empty(), "its program was let go of");
    h.run();
    assert_eq!(h.state().chat_panel.chat.as_ref().map(|c| c.id), Some(chats[1]), "the next one opens");
    assert_eq!(h.state().chat_panel.view, crate::chat_panel::View::History, "the history stays");
    assert_eq!(focused(&h).as_deref(), Some("workspace.chat.history.0"));
    let last = rect_of(&h, "workspace.chat.history.3").center();
    click(&mut h, last);
    let at = rect_of(&h, "workspace.chat.history").center();
    click(&mut h, at);
    focus_on(&mut h, "workspace.chat.history.3");
    key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
    key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    assert_eq!(h.state().chat_panel.chat.as_ref().map(|c| c.id), Some(chats[3]), "the one above opens");
    assert_eq!(focused(&h).as_deref(), Some("workspace.chat.history.2"), "the row above takes the keyboard");
    for _ in 0..3 {
        focus_on(&mut h, "workspace.chat.history.0");
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        h.run();
    }
    assert!(rig.store.chats.lock().unwrap().is_empty());
    let shown = h.state().chat_panel.chat.as_ref().unwrap();
    assert!(shown.turns.is_empty() && shown.origin.is_none(), "a new, empty conversation");
    assert_eq!(focused(&h).as_deref(), Some("workspace.chat.new"));
}

#[test]
fn a_deletion_waits_for_a_question_on_its_way() {
    let (mut h, rig, chats) = chat_history(ThemeKind::Light);
    let at = rect_of(&h, "workspace.chat.history").center();
    click(&mut h, at);
    rig.store.hold.store(true, std::sync::atomic::Ordering::SeqCst);
    ask_in_chat(&mut h, "A question on its way");
    assert!(h.state().chat_panel.chat.as_ref().unwrap().step.busy(), "the question waits for the writer");
    h.state_mut().chat_panel.view = crate::chat_panel::View::History;
    h.run();
    let row = rect_of(&h, "workspace.chat.history.0");
    point_at(&mut h, row.center());
    let bin = rect_of(&h, "workspace.chat.history.0.delete");
    click(&mut h, bin.center());
    let at = rect_of(&h, "workspace.chat.delete.confirm").center();
    click(&mut h, at);
    assert!(!rig.store.log.lock().unwrap().contains(&"delete"), "the deletion waits for the question");
    rig.store.release();
    h.run();
    h.run();
    let log = rig.store.log.lock().unwrap().clone();
    let at = log.iter().position(|k| *k == "delete").expect("deleted once the question landed");
    assert_eq!(&log[at - 2..=at], ["ask", "end", "delete"], "{log:?}");
    let at = rect_of(&h, "workspace.chat.toast.undo").center();
    click(&mut h, at);
    h.run();
    let back = rig.store.kept(chats[0]).unwrap();
    assert!(back.turns.iter().all(|t| t.outcome != crate::chat_store::Outcome::Running), "no turn left running");
}

#[test]
fn undo_before_the_deletion_finished_runs_after_it_and_closing_or_quitting_settles_the_folders() {
    let (mut h, rig, chats) = chat_history(ThemeKind::Light);
    rig.store.hold.store(true, std::sync::atomic::Ordering::SeqCst);
    let row = rect_of(&h, "workspace.chat.history.2");
    point_at(&mut h, row.center());
    let bin = rect_of(&h, "workspace.chat.history.2.delete");
    click(&mut h, bin.center());
    let at = rect_of(&h, "workspace.chat.delete.confirm").center();
    click(&mut h, at);
    assert!(rig.store.kept(chats[2]).is_some(), "the writer has not taken the deletion yet");
    let at = rect_of(&h, "workspace.chat.toast.undo").center();
    click(&mut h, at);
    assert!(rig.store.kept(chats[2]).is_some(), "the writer has taken neither yet");
    rig.store.release();
    h.run();
    h.run();
    let log = rig.store.log.lock().unwrap().clone();
    assert_eq!(log.iter().rev().take(2).rev().copied().collect::<Vec<_>>(), ["delete", "restore"], "{log:?}");
    assert!(rig.store.kept(chats[2]).is_some(), "brought back");
    assert!(forgotten(&rig).is_empty());
    let row = rect_of(&h, "workspace.chat.history.3");
    point_at(&mut h, row.center());
    let bin = rect_of(&h, "workspace.chat.history.3.delete");
    click(&mut h, bin.center());
    let at = rect_of(&h, "workspace.chat.delete.confirm").center();
    click(&mut h, at);
    assert!(forgotten(&rig).is_empty());
    h.state_mut().close_project();
    h.run();
    assert_eq!(forgotten(&rig), [chats[3].to_string()], "closing the project settles it");
    let (mut h, rig, chats) = chat_history(ThemeKind::Light);
    let row = rect_of(&h, "workspace.chat.history.4");
    point_at(&mut h, row.center());
    let bin = rect_of(&h, "workspace.chat.history.4.delete");
    click(&mut h, bin.center());
    let at = rect_of(&h, "workspace.chat.delete.confirm").center();
    click(&mut h, at);
    h.state_mut().before_exit();
    assert_eq!(forgotten(&rig), [chats[4].to_string()], "quitting settles it");
    let (mut h, rig, chats) = chat_history(ThemeKind::Light);
    rig.store.hold.store(true, std::sync::atomic::Ordering::SeqCst);
    for (row, undo) in [(4, false), (3, true)] {
        let r = rect_of(&h, &format!("workspace.chat.history.{row}"));
        point_at(&mut h, r.center());
        let bin = rect_of(&h, &format!("workspace.chat.history.{row}.delete"));
        click(&mut h, bin.center());
        let at = rect_of(&h, "workspace.chat.delete.confirm").center();
        click(&mut h, at);
        if undo {
            let at = rect_of(&h, "workspace.chat.toast.undo").center();
            click(&mut h, at);
        }
    }
    h.state_mut().before_exit();
    assert!(forgotten(&rig).is_empty(), "nothing is removed before the project answers");
    rig.store.release();
    rig.agents.settle_after();
    assert_eq!(forgotten(&rig), [chats[4].to_string()], "the deleted one's folder alone");
    assert!(rig.store.kept(chats[3]).is_some() && rig.store.kept(chats[4]).is_none());
}

#[test]
fn an_undo_before_a_failed_deletion_keeps_the_folder_of_a_conversation_still_listed_at_close() {
    use crate::chat_store::{Answer, Refusal};
    for (deletion, goes) in [(Err(Refusal::Failed("the project is busy".into())), false), (Ok(Answer::Deleted { before: "0".repeat(32) }), true)] {
        let (mut h, rig, chats) = chat_history(ThemeKind::Light);
        rig.store.hold.store(true, std::sync::atomic::Ordering::SeqCst);
        let row = rect_of(&h, "workspace.chat.history.2");
        point_at(&mut h, row.center());
        let bin = rect_of(&h, "workspace.chat.history.2.delete");
        click(&mut h, bin.center());
        let at = rect_of(&h, "workspace.chat.delete.confirm").center();
        click(&mut h, at);
        let at = rect_of(&h, "workspace.chat.toast.undo").center();
        click(&mut h, at);
        h.state_mut().close_project();
        h.run();
        let held: Vec<_> = std::mem::take(&mut *rig.store.held.lock().unwrap());
        let kinds: Vec<&str> = held.iter().map(|(w, _)| w.kind()).collect();
        assert_eq!(kinds, ["delete", "restore"], "both wait for the writer");
        let mut answers = [deletion.clone(), Err(Refusal::Failed("no deletion of it was asked in this project".into()))].into_iter();
        for (_, tx) in held {
            let _ = tx.send(answers.next().unwrap());
        }
        rig.agents.settle_after();
        let key = chats[2].to_string();
        if goes {
            assert_eq!(forgotten(&rig), [key], "deleted and not brought back: its folder goes");
        } else {
            assert!(forgotten(&rig).is_empty(), "not deleted: the folder of a conversation still listed stays");
            assert!(rig.store.kept(chats[2]).is_some(), "still listed");
        }
    }
}

#[test]
fn a_restore_refused_for_a_changed_branch_keeps_the_folder_and_only_that_reason_decides() {
    use crate::chat_store::{Answer, Refusal};
    let cases = [
        (Refusal::BranchChanged, false),
        (Refusal::Listed, false),
        (Refusal::Failed("the project is busy".into()), true),
        (Refusal::HeldKey { provider: None }, true),
    ];
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for (refusal, goes) in cases.clone() {
            let (mut h, rig, chats) = chat_history(theme);
            rig.store.hold.store(true, std::sync::atomic::Ordering::SeqCst);
            let row = rect_of(&h, "workspace.chat.history.2");
            point_at(&mut h, row.center());
            let bin = rect_of(&h, "workspace.chat.history.2.delete");
            click(&mut h, bin.center());
            let at = rect_of(&h, "workspace.chat.delete.confirm").center();
            click(&mut h, at);
            let at = rect_of(&h, "workspace.chat.toast.undo").center();
            click(&mut h, at);
            let held: Vec<_> = std::mem::take(&mut *rig.store.held.lock().unwrap());
            let mut answers = [Ok(Answer::Deleted { before: "0".repeat(32) }), Err(refusal.clone())].into_iter();
            for (_, tx) in held {
                let _ = tx.send(answers.next().unwrap());
            }
            h.run();
            h.run();
            let expected: Vec<String> = if goes { vec![chats[2].to_string()] } else { Vec::new() };
            assert_eq!(forgotten(&rig), expected, "{theme:?}: {refusal:?}");
            assert!(rig.store.kept(chats[2]).is_some(), "still listed");
        }
    }
}

#[test]
fn a_deleted_branchs_conversation_folders_go_only_once_it_is_seen_gone() {
    use crate::BranchNotDeleted::{Failed, InUse, Moved, Unclear};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let path = std::path::PathBuf::from("/tmp/Commerce platform.archforge");
        let ask = |h: &mut Harness<'static, Shell>| {
            crate::chat_delete::delete_branch(h.state_mut(), &path, "topic");
            host.branch_deletes.lock().unwrap().pop().unwrap()
        };
        let id = |n: u8| archforge_mof::Uuid::v7(1_762_400_000_000, [n; 10]);
        for refusal in [Unclear("why".into()), Moved, InUse, Failed("why".into())] {
            let answer = ask(&mut h);
            h.run();
            answer.send(Err(refusal.clone())).unwrap();
            h.run();
            assert!(forgotten(&rig).is_empty(), "{refusal:?}");
            assert!(h.state().chats.branch_deletes.is_empty(), "{refusal:?}: answered");
        }
        drop(ask(&mut h));
        h.run();
        assert!(forgotten(&rig).is_empty() && h.state().chats.branch_deletes.is_empty(), "no answer will come");
        let running = id(1).to_string();
        rig.agents.running.lock().unwrap().push(running.clone());
        let shown = h.state().chat_panel.chat.as_ref().unwrap().id;
        let answer = ask(&mut h);
        assert!(crate::chat_delete::waiting(h.state()), "the window looks again for the answer");
        crate::chat_delete::settle(h.state_mut(), Some(&path));
        h.run();
        assert!(forgotten(&rig).is_empty() && !h.state().chats.branch_deletes.is_empty(), "the closing waits for no answer and drops none");
        answer.send(Ok(vec![id(1), shown])).unwrap();
        h.run();
        assert_eq!(forgotten(&rig), std::slice::from_ref(&running), "{theme:?}: only the one no panel shows");
        assert!(!rig.agents.running.lock().unwrap().contains(&running), "its program ended");
        let answered = ask(&mut h);
        answered.send(Ok(vec![id(2)])).unwrap();
        let _unanswered = ask(&mut h);
        crate::chat_delete::settle(h.state_mut(), None);
        assert_eq!(forgotten(&rig), [running, id(2).to_string()], "quitting takes what has come");
        assert_eq!(h.state().chats.branch_deletes.len(), 1, "and keeps the folders of what has not");
    }
}

#[test]
fn a_conversation_started_while_its_folder_is_being_removed_says_so_and_sends_again_once_done() {
    use crate::ai_agents::FolderGoes;
    use crate::chat_store::Answer;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        ask_in_chat(&mut h, "First question");
        chat_event(&mut h, &rig, crate::chat::ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
        let key = crate::chat_fixture::key(h.state());
        let _ = crate::chat::end(h.state(), &key);
        h.run();
        assert!(rig.agents.running.lock().unwrap().is_empty(), "its program ended");
        let (tx, rx) = std::sync::mpsc::channel();
        let removal = crate::ai_agents::AgentHost::forget_after(&*rig.agents, &key, vec![(rx, FolderGoes::IfDeleted)]);
        let starts = chat_calls(&rig).0;
        ask_in_chat(&mut h, "Second question");
        assert_eq!(chat_calls(&rig).0, starts + 1, "a start was asked");
        assert!(rig.agents.running.lock().unwrap().is_empty(), "and refused");
        assert!(
            painted_has(&h, "Not started yet") && painted_has(&h, "This conversation is being removed. Try again in a moment."),
            "{theme:?}: {:?}",
            painted(&h)
        );
        assert!(!painted_has(&h, "No answer") && !painted_has(&h, "Claude stopped before answering."));
        assert!(ids(&h).iter().any(|i| i == "workspace.chat.turn.2.retry"), "{theme:?}: Send again is offered");
        assert!(ids(&h).iter().any(|i| i == "workspace.chat.send"), "the composer is free: nothing hangs");
        tx.send(Ok(Answer::Deleted { before: "0".repeat(32) })).unwrap();
        rig.agents.settle_after();
        assert_eq!(removal.recv_timeout(std::time::Duration::from_secs(5)).unwrap(), Ok(false));
        let at = rect_of(&h, "workspace.chat.turn.2.retry").center();
        click(&mut h, at);
        assert_eq!(*rig.agents.running.lock().unwrap(), std::slice::from_ref(&key), "it starts now");
        assert!(rig.agents.sent.lock().unwrap().iter().any(|(c, t)| *c == key && t.starts_with("Second question")), "and gets the question");
        assert!(forgotten(&rig).is_empty());
    }
}

#[test]
fn with_chat_writing_off_the_bin_and_the_item_are_disabled_and_say_why() {
    let (mut h, rig, chats) = chat_history(ThemeKind::Dark);
    let at = rect_of(&h, "workspace.chat.history").center();
    click(&mut h, at);
    *rig.store.unreadable.lock().unwrap() = Some("the table chat_turn does not have the shape Archforge writes".into());
    click(&mut h, at);
    h.run();
    assert!(painted_has(&h, "Review the checkout package"), "the rows read before stay");
    let why = "The conversations in this project cannot be changed: the table chat_turn does not have the shape Archforge writes";
    let refused = crate::chat_delete::refusal(&h.state().chat_panel, &Ok(rig.store.kept(chats[2]).unwrap().row));
    assert_eq!(refused.as_deref(), Some(why));
    let row = rect_of(&h, "workspace.chat.history.2");
    point_at(&mut h, row.center());
    let bin = rect_of(&h, "workspace.chat.history.2.delete");
    click(&mut h, bin.center());
    assert!(h.state().chat_panel.ask.is_none(), "the disabled bin asks nothing");
    right_click(&mut h, row.center());
    let item = rect_of(&h, "workspace.chat.history.menu.delete").center();
    click(&mut h, item);
    assert!(h.state().chat_panel.ask.is_none(), "nor the item");
    focus_on(&mut h, "workspace.chat.history.2");
    key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
    assert!(h.state().chat_panel.ask.is_none() && rig.store.kept(chats[2]).is_some(), "nor ⌫");
    let unreadable = crate::chat_store::Listed { id: chats[0], entry: Err("its provider is not one Archforge knows".into()) };
    let panel = crate::chat_panel::Panel::default();
    assert_eq!(crate::chat_delete::refusal(&panel, &unreadable.entry).as_deref(), Some("This conversation cannot be read"));
}

#[test]
fn a_title_holding_placeholders_is_named_as_typed_in_the_confirmation() {
    let (mut h, rig, chats) = chat_history(ThemeKind::Light);
    if let Some(k) = rig.store.chats.lock().unwrap().iter_mut().find(|k| k.row.id == chats[2]) {
        k.row.title = "Why {agent} said {when} and {messages}".into();
    }
    let at = rect_of(&h, "workspace.chat.history").center();
    click(&mut h, at);
    click(&mut h, at);
    crate::chat_delete::ask(h.state_mut(), chats[2], 2);
    let summary = h.state().chat_panel.ask.as_ref().map(|a| a.summary.clone());
    assert_eq!(summary.as_deref(), Some("Why {agent} said {when} and {messages} · 12 messages with Codex, yesterday"));
}

#[test]
fn a_conversations_age_says_today_yesterday_or_its_date() {
    crate::i18n::set_language("en");
    let clock = crate::chat_words::Clock { now: crate::chat_fixture::NOW, offset: Some(3_600) };
    let day = 86_400;
    assert_eq!(crate::chat_delete::age(clock.now - 60, clock), "today");
    assert_eq!(crate::chat_delete::age(clock.now - day, clock), "yesterday");
    assert_eq!(crate::chat_delete::age(clock.now - 4 * day, clock), "3 Nov");
    assert_eq!(crate::chat_delete::age(clock.now - 400 * day, clock), "3 Oct 2025");
}

#[test]
fn a_tool_row_is_worded_from_the_channels_answer_and_only_a_running_turn_of_the_project_shown_may_act() {
    use crate::chat::ChatEvent;
    use crate::chat_fixture as fx;
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    ask_in_chat(&mut h, "What is on the diagram?");
    let diagram = h.state().canvas.active.unwrap();
    fx::call(h.state_mut(), "engine.execute", serde_json::json!({ "command": "diagram.get", "params": { "diagram": diagram.to_string() } })).unwrap();
    h.run();
    assert!(painted_has(&h, "Read diagram Commerce"), "{:?}", painted(&h));
    let kept = kept_chat(&h, &rig);
    let facts = kept.messages.iter().find_map(|m| if let crate::chat_store::StoredBody::Tool(f) = &m.body { Some(f.clone()) } else { None }).unwrap();
    assert_eq!(
        (facts.tool.as_str(), facts.command.as_deref(), facts.status),
        ("engine.execute", Some("diagram.get"), crate::chat_store::ToolStatus::Done)
    );
    assert!(facts.anchors.iter().any(|a| a.role == crate::chat_store::AnchorRole::Read && a.metaclass == "sketch_class"), "{facts:?}");
    fx::call(h.state_mut(), "engine.commands", serde_json::json!({})).unwrap();
    assert_eq!(kept_chat(&h, &rig).messages.len(), kept.messages.len());
    chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
    let refused =
        fx::call(h.state_mut(), "engine.execute", serde_json::json!({ "command": "diagram.get", "params": { "diagram": diagram.to_string() } }));
    assert!(refused.unwrap_err().contains("has no turn running"));
}

fn sent_texts(rig: &crate::chat_fixture::Rig) -> Vec<String> {
    rig.agents.sent.lock().unwrap().iter().map(|(_, t)| t.clone()).collect()
}

#[test]
fn a_stop_the_program_never_answers_ends_the_turn_after_the_grace() {
    use std::sync::atomic::Ordering::Relaxed;
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    ask_in_chat(&mut h, "Long");
    let at = rect_of(&h, "workspace.chat.stop").center();
    click(&mut h, at);
    assert!(h.state().chat_panel.chat.as_ref().unwrap().busy(), "waits for the program");
    rig.now.fetch_add(crate::chat_panel::STOP_GRACE, Relaxed);
    h.run();
    let chat = h.state().chat_panel.chat.as_ref().unwrap();
    assert!(!chat.busy(), "ended here");
    assert_eq!(chat_calls(&rig).3, 1, "its program was ended");
    assert_eq!(kept_chat(&h, &rig).turns[0].outcome, crate::chat_store::Outcome::Stopped);
    assert!(ids(&h).iter().any(|i| i == "workspace.chat.send"));
}

#[test]
fn a_cut_reply_is_kept_shortened_and_a_conversation_reopened_while_ending_waits_for_its_end() {
    use crate::chat::ChatEvent;
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    ask_in_chat(&mut h, "Write a lot");
    chat_event(&mut h, &rig, ChatEvent::Message { text: "x".repeat(crate::chat_panel::REPLY_BYTES + 10) });
    chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
    let kept = kept_chat(&h, &rig);
    assert!(
        matches!(&kept.messages[1].body, crate::chat_store::StoredBody::Reply { text, shortened: true, .. } if text.len() == crate::chat_panel::REPLY_BYTES),
        "kept cut and marked"
    );
    assert!(painted_has(&h, "The reply was shortened to fit."));
    let id = h.state().chat_panel.chat.as_ref().unwrap().id;
    let key = crate::chat_fixture::key(h.state());
    rig.agents.hold_ends.store(true, std::sync::atomic::Ordering::Relaxed);
    let at = rect_of(&h, "workspace.chat.new").center();
    click(&mut h, at);
    assert!(h.state().chats.letting_go.iter().any(|(k, _)| *k == key), "let go of, still ending");
    crate::chat_panel::open(h.state_mut(), id);
    h.run();
    let shown = h.state().chat_panel.chat.as_ref().unwrap();
    assert_eq!((shown.id, shown.session), (id, crate::chat_panel::Session::Ending), "taken back, its program still ending");
    assert!(h.state().chats.letting_go.is_empty());
    let starts = chat_calls(&rig).0;
    ask_in_chat(&mut h, "Go on");
    assert_eq!(chat_calls(&rig).0, starts, "the question waits for the end");
    rig.agents.hold_ends.store(false, std::sync::atomic::Ordering::Relaxed);
    rig.agents.running.lock().unwrap().retain(|k| *k != key);
    chat_event(&mut h, &rig, ChatEvent::Ended { failure: None });
    assert_eq!(chat_calls(&rig).0, starts + 1, "then starts the program again");
    assert!(sent_texts(&rig).last().is_some_and(|t| t.starts_with("Go on")));
}

#[test]
fn a_cards_undo_goes_by_the_history_its_turn_was_made_in() {
    use crate::chat::ChatEvent;
    use crate::chat_fixture as fx;
    use crate::chat_panel::{UndoRefusal, undo_refusal};
    let refusal = |h: &Harness<'static, Shell>| {
        let chat = h.state().chat_panel.chat.as_ref().unwrap();
        undo_refusal(h.state(), chat.origin.as_deref(), chat.turns.last().unwrap())
    };
    let state = |h: &Harness<'static, Shell>| h.state().chat_panel.chat.as_ref().unwrap().turns.last().unwrap().change.clone().unwrap();
    let another = |h: &mut Harness<'static, Shell>| {
        let (tables, junctions) = NOTATIONS.storage();
        let rows = archforge_mof::rows::snapshot(h.state().session.as_ref().unwrap().doc(), &tables, &junctions).unwrap();
        let mut n = 0u64;
        let mint = move || {
            n += 1;
            let mut r = [0u8; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            archforge_mof::Uuid::v7(1_761_670_900_000, r)
        };
        NOTATIONS.session_from_rows_repaired(&rows, Box::new(mint), |_| {}).unwrap()
    };
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, rig) = chat_harness(theme, true);
        let undo = "workspace.chat.turn.1.undo";
        let at = rect_of(&h, "workspace.chat.allow-changes").center();
        click(&mut h, at);
        ask_in_chat(&mut h, "Describe Customer.");
        let id = fx::element(h.state(), archforge_mof::toy::CLASS, "Customer").unwrap();
        let params = serde_json::json!({ "command": "element.describe", "params": { "element": id.to_string(), "text": "A buyer" } });
        fx::call(h.state_mut(), "engine.execute", params).unwrap();
        h.run();
        chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
        assert_eq!(refusal(&h), None, "{theme:?}");
        assert!(ids(&h).iter().any(|i| i == undo));
        let preview = another(&mut h);
        h.state_mut().show_version(preview, "c1".into());
        h.run();
        assert_eq!(refusal(&h), Some(UndoRefusal::Viewing), "{theme:?}");
        assert!(painted_has(&h, &UndoRefusal::Viewing.words()), "{theme:?}: {:?}", painted(&h));
        assert!(!ids(&h).iter().any(|i| i == undo));
        assert!(h.state_mut().back_to_current_work());
        h.run();
        assert_eq!(refusal(&h), None, "{theme:?}: as it was");
        assert!(ids(&h).iter().any(|i| i == undo));
        let restored = another(&mut h);
        h.state_mut().install(restored, false);
        h.run();
        assert_eq!(refusal(&h), Some(UndoRefusal::HistoryGone), "{theme:?}");
        assert!(painted_has(&h, &UndoRefusal::HistoryGone.words()), "{theme:?}: {:?}", painted(&h));
        assert_ne!(UndoRefusal::HistoryGone.words(), UndoRefusal::ChangedAfter.words(), "the card names the real reason");
        assert!(!ids(&h).iter().any(|i| i == undo));
        let span = state(&h).span.unwrap();
        while h.state().session.as_ref().unwrap().revision() < span.before {
            let name = format!("later{}", h.state().session.as_ref().unwrap().revision());
            h.state_mut().session.as_mut().unwrap().execute("sketch.package.add", &serde_json::json!({ "name": name })).unwrap();
        }
        assert_eq!(h.state().session.as_ref().unwrap().revision(), span.before, "the same number, in another history");
        h.run();
        assert_eq!(state(&h).state, crate::chat_store::ChangeState::Applied, "{theme:?}: not read as undone");
        assert_eq!(refusal(&h), Some(UndoRefusal::HistoryGone), "{theme:?}");
    }
}

#[test]
fn the_branch_a_project_was_left_on_is_kept_with_it() {
    let (mut h, host) = saving_harness(None, None);
    let path = std::path::PathBuf::from("/tmp/Commerce platform.archforge");
    let state = &mut h.state_mut().state;
    state.remember("Commerce platform", &path, 1);
    state.keep_branch(&path, Some("elsewhere".into()));
    state.remember("Commerce platform", &path, 2);
    assert_eq!(state.branch_of(&path), Some("elsewhere"), "opened again, it keeps it");
    h.state_mut().open_path(&path);
    assert_eq!(host.opened_on.lock().unwrap().as_slice(), [Some("elsewhere".to_string())]);
    let old: crate::state::RecentProject = serde_json::from_str(r#"{ "name": "Old", "path": "/tmp/Old.archforge", "opened": 1 }"#).unwrap();
    assert_eq!(old.branch, None, "from before branches");
    let mut planted = crate::UiState::default();
    planted.remember("Planted", std::path::Path::new("/tmp/Planted.archforge"), 1);
    planted.keep_branch(std::path::Path::new("/tmp/Planted.archforge"), Some("x".repeat(2048)));
    planted.sanitize();
    assert_eq!(planted.branch_of(std::path::Path::new("/tmp/Planted.archforge")), None);
}

#[test]
fn the_status_bar_says_why_a_project_is_not_on_its_branch() {
    use crate::BranchNotice::{CannotOpen, Gone};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for notice in [Gone { name: "topic".into() }, CannotOpen { name: "topic".into(), why: "it holds triggers".into() }] {
            let (mut h, _host) = saving_harness(Some(commerce()), None);
            h.state_mut().state.theme = theme;
            let path = commerce().path;
            h.state_mut().state.keep_branch(&path, Some("topic".into()));
            h.state_mut().tabs.clear();
            h.state_mut().active = None;
            h.state_mut().open_project(crate::Opened { notice: Some(notice.clone()), ..commerce() });
            h.run_steps(3);
            assert!(painted_has(&h, &notice.words()), "{theme:?}: {:?}", painted(&h));
            assert_eq!(h.state().state.branch_of(&path), None, "{theme:?}: it is on main now");
        }
    }
}

#[test]
fn send_again_starts_the_attempts_state_afresh() {
    use crate::chat::{ChatEvent, FailureKind};
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    ask_in_chat(&mut h, "Write a lot");
    chat_event(&mut h, &rig, ChatEvent::Text { delta: "y".repeat(crate::chat_panel::REPLY_BYTES + 10) });
    chat_event(&mut h, &rig, failed_turn(FailureKind::Other));
    crate::chat_panel::retry(h.state_mut(), None);
    h.run();
    let turn = h.state().chat_panel.chat.as_ref().unwrap().turns.last().unwrap();
    assert!(!turn.cut && !turn.stopping && turn.stopping_since.is_none() && turn.streaming.is_none() && !turn.returned);
    chat_event(&mut h, &rig, ChatEvent::Text { delta: "Short.".into() });
    chat_event(&mut h, &rig, ChatEvent::TurnEnded(crate::chat::TurnEnd::Completed));
    let kept = kept_chat(&h, &rig);
    let replies: Vec<bool> = kept
        .messages
        .iter()
        .filter_map(|m| if let crate::chat_store::StoredBody::Reply { shortened, .. } = &m.body { Some(*shortened) } else { None })
        .collect();
    assert_eq!(replies, [true, false], "the first attempt's reply was cut, the second's not");
}

#[test]
fn closing_a_project_while_a_reply_runs_keeps_the_reply_and_the_stopped_turn() {
    use crate::chat::ChatEvent;
    use crate::chat_store::{Outcome, StoredBody};
    let replies = |k: &crate::chat_store::fake::Kept| -> Vec<(String, bool)> {
        k.messages
            .iter()
            .filter_map(|m| if let StoredBody::Reply { text, complete, .. } = &m.body { Some((text.clone(), *complete)) } else { None })
            .collect()
    };
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    ask_in_chat(&mut h, "Explain Order");
    chat_event(&mut h, &rig, ChatEvent::Text { delta: "Order holds".into() });
    let id = h.state().chat_panel.chat.as_ref().unwrap().id;
    let tab = h.state().active.unwrap();
    h.state_mut().close_tab(tab);
    h.run();
    let kept = rig.store.kept(id).unwrap();
    assert_eq!(kept.turns[0].outcome, Outcome::Stopped);
    assert_eq!(replies(&kept), [("Order holds".to_string(), false)]);
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    ask_in_chat(&mut h, "Explain Payment");
    chat_event(&mut h, &rig, ChatEvent::Text { delta: "Payment is".into() });
    let id = h.state().chat_panel.chat.as_ref().unwrap().id;
    let first = h.state().active.unwrap();
    h.state_mut().open_project(crate::Opened { name: "Second".into(), path: "/tmp/Second.archforge".into(), ..Default::default() });
    h.run();
    assert_eq!(rig.store.kept(id).unwrap().turns[0].outcome, Outcome::Running, "its stop is not answered yet");
    rig.store.projects.lock().unwrap().clear();
    h.state_mut().close_tab(first);
    h.run();
    let kept = rig.store.kept(id).unwrap();
    assert_eq!(kept.turns[0].outcome, Outcome::Stopped);
    assert_eq!(replies(&kept), [("Payment is".to_string(), false)]);
    assert!(rig.store.projects.lock().unwrap().iter().all(|p| p.ends_with("Commerce platform.archforge")), "written to its own project");
}

#[test]
fn leaving_the_projects_tab_stops_its_running_turn_and_closing_it_ends_its_conversation() {
    use crate::chat::ChatEvent;
    let (mut h, rig) = chat_harness(ThemeKind::Light, true);
    ask_in_chat(&mut h, "A long question");
    let key = crate::chat_fixture::key(h.state());
    let first = h.state().active.unwrap();
    h.state_mut().open_project(crate::Opened { name: "Second".into(), path: "/tmp/Second.archforge".into(), ..Default::default() });
    h.run();
    assert_eq!(chat_calls(&rig).2, 1, "leaving the tab stopped the turn");
    assert!(rig.agents.emit(&key, ChatEvent::TurnEnded(crate::chat::TurnEnd::Stopped)));
    h.run();
    let parked = h.state().tabs[first].parked.as_ref().unwrap();
    let id = parked.chat_panel.chat.as_ref().unwrap().id;
    assert_eq!(rig.store.kept(id).unwrap().turns[0].outcome, crate::chat_store::Outcome::Stopped);
    assert!(rig.store.projects.lock().unwrap().iter().all(|p| p.ends_with("Commerce platform.archforge")));
    let (mut h2, rig2) = chat_harness(ThemeKind::Light, true);
    ask_in_chat(&mut h2, "Another long question");
    let first2 = h2.state().active.unwrap();
    h2.state_mut().open_project(crate::Opened { name: "Third".into(), path: "/tmp/Third.archforge".into(), ..Default::default() });
    h2.run();
    rig2.now.fetch_add(crate::chat_panel::STOP_GRACE, std::sync::atomic::Ordering::Relaxed);
    h2.run();
    let parked = h2.state().tabs[first2].parked.as_ref().unwrap();
    let id2 = parked.chat_panel.chat.as_ref().unwrap().id;
    assert_eq!(rig2.store.kept(id2).unwrap().turns[0].outcome, crate::chat_store::Outcome::Stopped);
    assert_eq!(chat_calls(&rig2).3, 1, "its program was ended");
    h.state_mut().close_tab(first);
    h.run();
    assert_eq!(chat_calls(&rig).3, 1, "closing the project ended its conversation");
}

fn generate_with_the_queue(
    theme: ThemeKind,
) -> (Harness<'static, Shell>, std::sync::Arc<crate::ai_agents::fake::Fake>, std::sync::mpsc::Sender<crate::control::ControlRequest>) {
    let (mut h, f) = chat_workspace(theme);
    {
        let s = h.state_mut().session.as_mut().unwrap();
        let schema = s.execute("sketch.package.add", &serde_json::json!({ "name": "Shop" })).unwrap().value["id"].as_str().unwrap().to_string();
        s.execute("view.select", &serde_json::json!({ "ids": [schema] })).unwrap();
    }
    let (queue, requests) = std::sync::mpsc::channel();
    h.state_mut().attach_control(requests, Default::default());
    h.state_mut().open_generate();
    h.run();
    (h, f, queue)
}

#[test]
fn generate_says_agent_access_is_off_with_the_queue_attached_and_no_control_port() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, f, _queue) = generate_with_the_queue(theme);
        assert!(h.state().control.is_some(), "{theme:?}: the queue is attached");
        assert!(painted_has(&h, "Agent access is off: start Archforge with --control <port>"), "{theme:?}: {:?}", painted(&h));
        assert!(!painted_has(&h, "Agent access is on"), "{theme:?}: {:?}", painted(&h));
        assert!(f.access(true), "{theme:?}");
        h.run();
        assert!(h.state().chats.holds_access(), "{theme:?}");
        assert!(painted_has(&h, "Agent access is off: start Archforge with --control <port>"), "{theme:?}: {:?}", painted(&h));
        assert!(!painted_has(&h, "Agent access is on"), "{theme:?}: {:?}", painted(&h));
    }
}

#[test]
fn generate_says_agent_access_is_on_when_the_person_turned_it_on_for_this_start() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, f, _queue) = generate_with_the_queue(theme);
        h.state_mut().notation_uis = SKETCH_UIS;
        h.state_mut().set_own_agent_access(true);
        h.run();
        assert!(painted_has(&h, "Agent access is on: a connected agent reads this context through MCP."), "{theme:?}: {:?}", painted(&h));
        assert!(!painted_has(&h, "Agent access is off"), "{theme:?}: {:?}", painted(&h));
        assert!(f.access(true), "{theme:?}");
        h.run();
        assert!(painted_has(&h, "Agent access is on: a connected agent"), "{theme:?}: {:?}", painted(&h));
        assert!(f.access(false), "{theme:?}");
        h.run();
        assert!(!h.state().chats.holds_access(), "{theme:?}");
        assert!(painted_has(&h, "Agent access is on: a connected agent"), "{theme:?}: {:?}", painted(&h));
        h.state_mut().control = None;
        h.run();
        assert!(painted_has(&h, "Agent access is on: a connected agent"), "{theme:?}: {:?}", painted(&h));
        assert!(!painted_has(&h, "Agent access is off"), "{theme:?}: {:?}", painted(&h));
        only_what_every_notation_is_asked();
    }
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

fn open_sample(cx: &mut crate::cx::Ctx) -> Result<archforge_mof::Uuid, String> {
    let session = cx.session.as_mut().ok_or("the sample needs a session")?;
    let mut run = |cmd: &str, p: serde_json::Value| -> Result<String, String> {
        let out = session.execute(cmd, &p).map_err(|e| format!("{cmd}: {e}"))?;
        Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    };
    let pkg = run("sketch.package.add", serde_json::json!({ "name": "Commerce" }))?;
    let classes: [(&str, &[&str], &[&str], i32, i32); 8] = [
        ("Customer", &["customerId", "email"], &[], 80, 80),
        ("Order", &["orderId", "placedOn"], &["total"], 560, 80),
        ("PricingService", &[], &["priceOf"], 1040, 80),
        ("Product", &["sku", "price"], &[], 80, 400),
        ("OrderLine", &["quantity"], &[], 560, 400),
        ("Payment", &["amount"], &[], 1040, 400),
        ("Catalog", &["title"], &[], 80, 700),
        ("CardPayment", &["cardNumber"], &[], 1040, 700),
    ];
    let mut ids = std::collections::BTreeMap::new();
    for (name, attributes, operations, ..) in &classes {
        let c = run("sketch.class.add", serde_json::json!({ "package": pkg, "name": name }))?;
        for a in *attributes {
            run("sketch.attribute.add", serde_json::json!({ "class": c, "name": a }))?;
        }
        for o in *operations {
            run("sketch.operation.add", serde_json::json!({ "class": c, "name": o }))?;
        }
        ids.insert(*name, c);
    }
    let mut named = Vec::new();
    for (from, to, name) in [
        ("Customer", "Order", "places"),
        ("Order", "OrderLine", "holds"),
        ("OrderLine", "Product", ""),
        ("Catalog", "Product", ""),
        ("Order", "Payment", ""),
    ] {
        let a = run("sketch.association.add", serde_json::json!({ "from": ids[from], "to": ids[to], "name": name }))?;
        if !name.is_empty() {
            named.push(a);
        }
    }
    run("sketch.inherit.add", serde_json::json!({ "specific": ids["CardPayment"], "general": ids["Payment"] }))?;
    let d = run("diagram.add", serde_json::json!({ "kind": SKETCH, "element": pkg, "name": "Commerce" }))?;
    for (name, attributes, operations, x, y) in &classes {
        let height = 72 + 24 * (attributes.len() + operations.len()).max(1);
        run("diagram.place", serde_json::json!({ "diagram": d, "element": ids[name], "x": x, "y": y, "width": 290, "height": height }))?;
    }
    run("diagram.connect-all", serde_json::json!({ "diagram": d }))?;
    let mut edges = Vec::new();
    for line in named {
        let store = session.doc();
        let edge = store
            .by_uuid(archforge_mof::Uuid::parse(&line).ok_or("a line's id")?)
            .and_then(|l| archforge_diagram::views_of(store, l).1.first().copied());
        edges.push(edge.and_then(|e| store.uuid(e).ok()).ok_or("a named line's edge")?);
    }
    let mut run = |cmd: &str, p: serde_json::Value| session.execute(cmd, &p).map(|_| ()).map_err(|e| format!("{cmd}: {e}"));
    for edge in edges {
        run("diagram.label", serde_json::json!({ "edge": edge.to_string(), "kind": "name", "at": "middle" }))?;
    }
    run("view.select", serde_json::json!({ "ids": [] }))?;
    let (tables, junctions) = NOTATIONS.storage();
    let rows = archforge_mof::rows::snapshot(session.doc(), &tables, &junctions).map_err(|e| e.to_string())?;
    let n = std::sync::atomic::AtomicU64::new(1 << 32);
    let ids = Box::new(move || {
        let i = n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&i.to_be_bytes());
        archforge_mof::Uuid::v7(1_761_670_800_000, r)
    });
    *cx.session = Some(NOTATIONS.session_from_rows(&rows, ids)?);
    let d = archforge_mof::Uuid::parse(&d).ok_or("the diagram's id")?;
    cx.requests.push(archforge_shell_api::cx::Request::ExpandRows(archforge_mof::Uuid::parse(&pkg).into_iter().collect()));
    archforge_shell_api::canvas::open_cx(cx, d);
    Ok(d)
}

fn related_sample_in(theme: ThemeKind, size: egui::Vec2) -> (Harness<'static, Shell>, std::collections::BTreeMap<String, String>) {
    let mut h = workspace_harness(theme, size);
    h.state_mut().cx(open_sample).unwrap();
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

fn icon_boxes(h: &Harness<'static, Shell>, color: crate::ux::Colour) -> Vec<egui::Rect> {
    fn walk(s: &egui::Shape, color: crate::ux::Colour, out: &mut Vec<egui::Rect>) {
        match s {
            egui::Shape::Mesh(m) if !m.vertices.is_empty() && m.vertices.iter().all(|v| v.color == egui::Color32::from(color)) => {
                out.push(egui::Rect::from_points(&m.vertices.iter().map(|v| v.pos).collect::<Vec<_>>()));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, color, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, color, &mut out));
    out
}

fn named(h: &Harness<'static, Shell>, class: archforge_mof::ClassId, name: &str) -> archforge_mof::Uuid {
    let st = h.state().session.as_ref().unwrap().doc();
    let o = st.alive().find(|o| st.class_of(*o).ok() == Some(class) && archforge_core::name_of(st, *o) == name).expect(name);
    st.uuid(o).unwrap()
}

fn node_of(h: &Harness<'static, Shell>, element: archforge_mof::Uuid) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    let n = archforge_diagram::views_of(st, st.by_uuid(element).unwrap()).2[0];
    st.uuid(n).unwrap().to_string()
}

fn retype(h: &mut Harness<'static, Shell>, id: &str, text: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.run();
    if text.is_empty() {
        key(h, egui::Key::Backspace, egui::Modifiers::NONE);
    } else {
        h.event(egui::Event::Text(text.into()));
        h.run();
    }
}

#[test]
fn quitting_asks_about_each_unsaved_project_in_turn_and_cancel_stops_it() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    add_schema(&mut h, "shop");
    h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
    h.run_steps(2);
    add_schema(&mut h, "books");
    assert_eq!(h.state().title(), "• Library — Archforge");
    assert!(h.state().tab_unsaved(0) && h.state().tab_unsaved(1));
    assert!(painted(&h).iter().any(|t| t == "• Commerce platform"), "{:?}", painted(&h));
    h.state_mut().request_quit();
    h.run_steps(2);
    assert!(h.state().quitting());
    assert!(matches!(&h.state().ask, Some(crate::close_ask::Ask::Unsaved { path }) if path.ends_with("Commerce platform.archforge")));
    assert!(!h.state().quit_confirmed());
    let at = rect_of(&h, "close-ask.cancel").center();
    click(&mut h, at);
    h.run_steps(2);
    assert!(!h.state().quitting() && h.state().ask.is_none() && h.state().tabs.len() == 2);
    h.state_mut().request_quit();
    h.run_steps(2);
    let at = rect_of(&h, "close-ask.save").center();
    click(&mut h, at);
    h.run_steps(2);
    host.saves.lock().unwrap().pop().expect("Commerce is saved").send(Ok(true)).unwrap();
    h.run_steps(2);
    host.closings.lock().unwrap().pop().expect("then it closes").send(Ok(())).unwrap();
    h.run_steps(3);
    assert!(matches!(&h.state().ask, Some(crate::close_ask::Ask::Unsaved { path }) if path.ends_with("Library.archforge")));
    let at = rect_of(&h, "close-ask.discard").center();
    click(&mut h, at);
    assert_eq!(host.discarded.lock().unwrap().as_slice(), [std::path::PathBuf::from("/tmp/Library.archforge")]);
    host.closings.lock().unwrap().pop().expect("Library closes without writing").send(Ok(())).unwrap();
    h.run_steps(3);
    assert!(h.state().quit_confirmed() && !h.state().quitting(), "the window is asked to close once every project is answered");
}

#[test]
fn a_project_whose_changes_cannot_be_written_closes_only_after_saying_its_changes_are_lost() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    let at = rect_of(&h, "workspace.header.project.0.close").center();
    click(&mut h, at);
    h.run_steps(2);
    host.closings.lock().unwrap().pop().expect("the host is asked").send(Err("the project server stopped".into())).unwrap();
    h.run_steps(2);
    assert_eq!(h.state().close_error(), Some(&crate::CloseError::Said("the project server stopped".into())));
    let at = rect_of(&h, "workspace.header.project.0.close").center();
    click(&mut h, at);
    h.run_steps(2);
    assert!(matches!(h.state().ask, Some(crate::close_ask::Ask::CannotWrite { .. })));
    assert!(painted(&h).iter().any(|t| t == "the project server stopped"));
    let at = rect_of(&h, "close-ask.close-anyway").center();
    click(&mut h, at);
    h.run_steps(2);
    assert!(matches!(h.state().ask, Some(crate::close_ask::Ask::ConfirmLoss { .. })));
    assert!(host.unwritten.lock().unwrap().is_empty(), "nothing is lost before the second answer");
    let at = rect_of(&h, "close-ask.confirm").center();
    click(&mut h, at);
    assert_eq!(host.unwritten.lock().unwrap().len(), 1, "closed without writing, not put back to its last save");
    assert!(host.discarded.lock().unwrap().is_empty());
    host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
    h.run_steps(2);
    assert!(h.state().tabs.is_empty());
}

fn channel_save(h: &mut Harness<'static, Shell>, origin: Option<&str>, params: serde_json::Value) -> Result<serde_json::Value, String> {
    let (reply, _answer) = std::sync::mpsc::channel();
    let request = crate::control::ControlRequest {
        method: "app.save".into(),
        params,
        origin: origin.map(str::to_string),
        conversation: None,
        reply,
        state: Default::default(),
        read_only: false,
        live: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
        generation: h.state().session_generation(),
    };
    crate::control::answer_request(h.state_mut(), &request)
}

#[test]
fn an_agents_save_carries_its_description_and_never_loses_it() {
    use crate::SavedBy::Agent;
    use serde_json::json;
    let agent = || Agent(Some("Chat 3".to_string()));
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        add_schema(&mut h, "shop");

        let refused = channel_save(&mut h, Some("Chat 3"), json!({ "description": 3 })).unwrap_err();
        assert_eq!(refused, "A description has to be text, so nothing was saved.");
        assert!(host.saves.lock().unwrap().is_empty(), "the host is not asked");

        let begun = channel_save(&mut h, Some("Chat 3"), json!({ "description": "Added the shop" })).unwrap();
        assert_eq!(*host.descriptions.lock().unwrap(), [Some("Added the shop".to_string())]);
        assert_eq!(*host.saved_by.lock().unwrap(), [agent()]);

        let busy = channel_save(&mut h, Some("Chat 3"), json!({ "description": "A second one" })).unwrap_err();
        assert_eq!(busy, "A save is under way, so this description was not used. Try again when it has finished.");
        assert_eq!(channel_save(&mut h, Some("Chat 3"), json!({})).unwrap()["ticket"], begun["ticket"], "without text it follows the save");
        assert_eq!(host.descriptions.lock().unwrap().len(), 1, "the host was asked once");
    }
}

#[test]
fn the_close_questions_save_is_the_persons_save() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        h.state_mut().state.user_name = "Ada".into();
        add_schema(&mut h, "shop");
        h.state_mut().close_tab(0);
        h.run_steps(2);
        let at = rect_of(&h, "close-ask.save").center();
        click(&mut h, at);
        h.run_steps(2);
        assert_eq!(*host.descriptions.lock().unwrap(), [None]);
        assert_eq!(*host.saved_by.lock().unwrap(), [crate::SavedBy::Person("Ada".into())]);
    }
}

#[test]
fn a_save_records_whether_the_person_or_an_agent_asked() {
    use crate::SavedBy::{Agent, Person};
    use serde_json::json;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        h.state_mut().state.user_name = "Agent".into();
        add_schema(&mut h, "shop");
        let saved = |h: &mut Harness<'static, Shell>, host: &SavingHost| {
            host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
            h.run_steps(2);
            host.saved_by.lock().unwrap().pop().unwrap()
        };
        h.state_mut().save();
        assert_eq!(saved(&mut h, &host), Person("Agent".into()));

        add_schema(&mut h, "own");
        crate::control::answer(h.state_mut(), "app.save", &json!({})).unwrap();
        assert_eq!(saved(&mut h, &host), Person("Agent".into()), "the window's own side is the person");

        for (at, origin) in [("crm", Some("Chat 3")), ("erp", None)] {
            add_schema(&mut h, at);
            channel_save(&mut h, origin, json!({})).unwrap();
            assert_eq!(saved(&mut h, &host), Agent(origin.map(str::to_string)));
        }
    }
}

#[test]
fn a_chat_write_refused_for_a_changed_branch_says_so() {
    crate::i18n::set_language("en");
    let words = crate::chat_panel::refusal_text(&crate::chat_store::Refusal::BranchChanged);
    assert_eq!(words, "This conversation could not be saved: the branch changed while it was on its way");
}

#[test]
fn a_failed_save_says_whether_a_version_exists() {
    use crate::VersionAfter::{Made, None as NoVersion, Unknown};
    let commit = |version| Some(crate::SaveError::Commit { why: "the disk went away".into(), version });
    let told = [
        (Some(crate::SaveError::BranchChanged), "The branch changed before this save could run, so nothing was saved."),
        (commit(NoVersion), "No version was made: the disk went away"),
        (commit(Made("abc".into())), "A version was made, even though saving reported an error: the disk went away"),
        (commit(Unknown), "Archforge can't tell whether a version was made: the disk went away. It is safe to save again."),
        (None, "The save stopped without an answer, so Archforge can't tell whether a version was made. It is safe to save again."),
    ];
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for (error, words) in told.clone() {
            let (mut h, host) = saving_harness(Some(commerce()), None);
            h.state_mut().state.theme = theme;
            add_schema(&mut h, "shop");
            h.state_mut().save();
            let answer = host.saves.lock().unwrap().pop().unwrap();
            if let Some(e) = error {
                answer.send(Err(e)).unwrap();
            } else {
                drop(answer);
            }
            h.run_steps(2);
            assert_eq!(h.state().save_error.as_deref(), Some(words));
            assert!(h.state().session.as_ref().unwrap().is_dirty(), "the shell marks nothing saved");
        }
    }
}

#[test]
fn a_reviewed_save_reaches_the_host_only_while_the_model_stands_where_it_was_reviewed() {
    let changed = "The project changed after you reviewed it, so nothing was saved. Review the changes and save again.";
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        add_schema(&mut h, "shop");
        let reviewed = h.state().session.as_ref().unwrap().revision();
        h.state_mut().save_reviewed("Added the shop".into(), reviewed);
        assert_eq!(*host.descriptions.lock().unwrap(), [Some("Added the shop".to_string())]);
        host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
        h.run_steps(2);

        add_schema(&mut h, "crm");
        h.state_mut().save_reviewed("Reviewed before crm".into(), reviewed);
        h.run_steps(2);
        assert_eq!(host.descriptions.lock().unwrap().len(), 1, "the host is not asked");
        assert_eq!(h.state().save_error.as_deref(), Some(changed));

        let moved_on = h.state().session.as_ref().unwrap().revision();
        h.state_mut().save_reviewed("Host saw more".into(), moved_on);
        host.saves.lock().unwrap().pop().unwrap().send(Err(crate::SaveError::Changed)).unwrap();
        h.run_steps(2);
        assert_eq!(h.state().save_error.as_deref(), Some(changed));
        assert!(h.state().session.as_ref().unwrap().is_dirty(), "a save answered changed marks nothing saved");

        h.state_mut().save();
        assert_eq!(host.descriptions.lock().unwrap().last(), Some(&None), "Save stays one key, described by its time");
    }
}

#[test]
fn save_on_close_waits_for_a_running_save_and_asks_again_when_edits_came_in_meanwhile() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    add_schema(&mut h, "shop");
    h.state_mut().save();
    h.state_mut().close_tab(0);
    h.run_steps(2);
    let at = rect_of(&h, "close-ask.save").center();
    click(&mut h, at);
    h.run_steps(2);
    assert_eq!(host.saves.lock().unwrap().len(), 1, "the running save is waited for, not a second one");
    assert!(host.closed.lock().unwrap().is_empty(), "nothing closes before the save answers");
    add_schema(&mut h, "crm");
    host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
    h.run_steps(2);
    assert!(matches!(h.state().ask, Some(crate::close_ask::Ask::Unsaved { .. })), "{:?}", h.state().ask);
    assert!(host.closed.lock().unwrap().is_empty());
}

#[test]
fn a_picker_that_cannot_appear_is_said_on_home_and_a_cancel_says_nothing() {
    crate::i18n::set_language("en");
    let host = std::sync::Arc::new(SavingHost::default());
    let unavailable = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let probe = unavailable.clone();
    let titles = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let asked = titles.clone();
    let services = Services {
        projects: Some(host),
        ids: Some(test_ids()),
        pick_project: Some(std::sync::Arc::new(|_| Picked::at_once(None))),
        pick_folder: Some(std::sync::Arc::new(move |title: &str| {
            asked.lock().unwrap().push(title.to_string());
            Picked::at_once(None)
        })),
        picker_unavailable: Some(std::sync::Arc::new(move || {
            probe.load(std::sync::atomic::Ordering::SeqCst).then(|| "this system has no desktop portal".to_string())
        })),
        ..Services::default()
    };
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1120.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        Shell::new(services, NOTATIONS, &SCREENS),
    );
    h.run();
    h.state_mut().open_from_picker();
    h.run();
    assert_eq!(h.state().picker_error, None);
    unavailable.store(true, std::sync::atomic::Ordering::SeqCst);
    h.state_mut().open_from_picker();
    h.run();
    assert_eq!(h.state().picker_error.as_deref(), Some("this system has no desktop portal"));
    assert!(painted(&h).iter().any(|t| t == "this system has no desktop portal"), "{:?}", painted(&h));
    assert_eq!(h.state().open_error, None, "not said as a failed opening");
    unavailable.store(false, std::sync::atomic::Ordering::SeqCst);
    h.state_mut().pin_from_picker();
    h.run();
    assert_eq!(h.state().picker_error, None, "a cancel with a picker there clears it");
    unavailable.store(true, std::sync::atomic::Ordering::SeqCst);
    h.state_mut().pin_from_picker();
    h.run();
    assert_eq!(h.state().picker_error.as_deref(), Some("this system has no desktop portal"));
    assert!(titles.lock().unwrap().iter().all(|t| t == "Pin a folder") && !titles.lock().unwrap().is_empty(), "{:?}", titles.lock().unwrap());
}

const HOME_OPENINGS: [&str; 4] = ["home.recent.0", "home.start.open-project", "strip.open-project", "home.pin-folder"];

fn points(h: &mut Harness<'static, Shell>, id: &str) -> bool {
    h.event(egui::Event::PointerMoved(rect_of(h, id).center()));
    h.run();
    h.output().platform_output.cursor_icon == egui::CursorIcon::PointingHand
}

fn painted_over(h: &Harness<'static, Shell>, id: &str) -> Vec<(egui::Color32, egui::Color32)> {
    fn walk(s: &egui::Shape, r: egui::Rect, out: &mut Vec<(egui::Color32, egui::Color32)>) {
        match s {
            egui::Shape::Rect(x) if x.rect == r => out.push((x.fill, x.stroke.color)),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, r, out)),
            _ => {}
        }
    }
    let (r, mut out) = (rect_of(h, id), Vec::new());
    h.output().shapes.iter().for_each(|c| walk(&c.shape, r, &mut out));
    out
}

#[test]
fn a_folder_pick_is_answered_on_a_later_frame_and_one_at_a_time() {
    type Waiting = std::sync::Arc<std::sync::Mutex<Vec<std::sync::mpsc::Sender<Picked>>>>;
    let pinned = || vec![std::path::PathBuf::from("/Users/robin/Work/Models")];
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        crate::i18n::set_language("en");
        let waiting = Waiting::default();
        let asked = waiting.clone();
        let mut shell = Shell::new(
            Services {
                projects: Some(std::sync::Arc::new(SavingHost::default())),
                pick_project: Some(std::sync::Arc::new(|_| Picked::at_once(Some("/tmp/Shop.archforge".into())))),
                pick_folder: Some(std::sync::Arc::new(move |_: &str| {
                    let (tx, rx) = std::sync::mpsc::channel();
                    asked.lock().unwrap().push(tx);
                    rx
                })),
                picker_unavailable: Some(std::sync::Arc::new(|| Some("this system has no desktop portal".into()))),
                ..Services::default()
            },
            NOTATIONS,
            &SCREENS,
        );
        shell.state.theme = theme;
        shell.state.remember("Library", std::path::Path::new("/tmp/Library.archforge"), 0);
        let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1120.0)).build_ui_state(
            |ui, shell: &mut Shell| {
                shell.logic(ui.ctx());
                shell.ui(ui);
            },
            shell,
        );
        h.run();
        let answer = |h: &mut Harness<'static, Shell>, picked: Option<Picked>| {
            let tx = waiting.lock().unwrap().pop().expect("a pick was asked for");
            if let Some(picked) = picked {
                tx.send(picked).unwrap();
            }
            drop(tx);
            h.run();
        };
        let at = rect_of(&h, "home.pin-folder").center();
        click(&mut h, at);
        assert!(crate::actions::available(h.state(), "home.pin-folder") && h.state().can_open_project(), "{theme:?}: both pickers stay on");
        crate::new_project::open(h.state_mut());
        assert!(h.state().new_project.is_none(), "{theme:?}: no dialog over the pick");
        let new = rect_of(&h, "home.start.new-project").center();
        click(&mut h, new);
        assert!(!crate::actions::available(h.state(), "file.new") && h.state().new_project.is_none(), "{theme:?}: New project off");
        let row = rect_of(&h, "home.recent.0").center();
        click(&mut h, row);
        assert!(!h.state().is_opening(), "{theme:?}: a recent project opens nothing while the pick waits");
        assert!(HOME_OPENINGS[1..].iter().all(|id| points(&mut h, id)), "{theme:?}: Open and Pin stay on while the pick waits");
        let p = crate::ux::palette(theme.is_dark());
        assert!(
            !points(&mut h, "home.recent.0") && !painted_over(&h, "home.recent.0").iter().any(|(fill, _)| *fill == egui::Color32::from(p.surface)),
            "{theme:?}: no hover look"
        );
        h.state_mut().state.recent_view = crate::state::RecentView::Gallery;
        h.run();
        assert!(!points(&mut h, "home.recent.0"), "{theme:?}: and a recent card");
        assert!(
            !painted_over(&h, "home.recent.0").iter().any(|(_, stroke)| *stroke == egui::Color32::from(p.border_hover)),
            "{theme:?}: no hover border"
        );
        h.state_mut().state.recent_view = crate::state::RecentView::List;
        h.run();
        h.state_mut().pin_from_picker();
        h.run();
        let first = waiting.lock().unwrap().remove(0);
        assert!(first.send(Picked::Folder("/Users/robin/Elsewhere".into())).is_err(), "{theme:?}: a second pick lets the first go");
        assert_eq!(waiting.lock().unwrap().len(), 1, "{theme:?}: and asks the host anew");
        h.step();
        assert!(h.ctx.has_requested_repaint(), "{theme:?}: the window looks again for the answer");
        answer(&mut h, Some(Picked::Unavailable("no folder picker here".into())));
        assert_eq!(h.state().picker_error.as_deref(), Some("no folder picker here"));
        assert!(painted(&h).iter().any(|t| t == "no folder picker here"), "{theme:?}: {:?}", painted(&h));
        assert!(crate::actions::available(h.state(), "home.pin-folder") && h.state().can_open_project(), "{theme:?}: both pickers back");
        assert!(HOME_OPENINGS.iter().all(|id| points(&mut h, id)), "{theme:?}: and Home's openings");
        assert!(
            points(&mut h, "home.recent.0") && painted_over(&h, "home.recent.0").iter().any(|(fill, _)| *fill == egui::Color32::from(p.surface)),
            "{theme:?}: hover look back"
        );
        h.state_mut().pin_from_picker();
        answer(&mut h, Some(Picked::Folder(pinned()[0].clone())));
        assert_eq!((h.state().state.pinned.clone(), h.state().picker_error.clone()), (pinned(), None), "{theme:?}: the folder chosen is pinned");
        h.state_mut().pin_from_picker();
        answer(&mut h, Some(Picked::Nothing));
        let why = Some("this system has no desktop portal".to_string());
        assert_eq!((h.state().state.pinned.clone(), h.state().picker_error.clone()), (pinned(), why), "{theme:?}: nothing chosen asks why");
        h.state_mut().pin_from_picker();
        answer(&mut h, None);
        assert_eq!((h.state().state.pinned.clone(), h.state().picker_error.clone()), (pinned(), None), "{theme:?}: a host gone is a cancel");
        assert!(crate::actions::available(h.state(), "home.pin-folder"), "{theme:?}: and Pin a folder is back");
        assert!(crate::actions::available(h.state(), "file.new"), "{theme:?}: and New project");
    }
}

type PickWaits = std::sync::Arc<std::sync::Mutex<Vec<std::sync::mpsc::Sender<Picked>>>>;

fn pick_waits_harness(
    theme: ThemeKind,
) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>, PickWaits, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    crate::i18n::set_language("en");
    let host = std::sync::Arc::new(SavingHost::default());
    let asked = PickWaits::default();
    let asked_for = asked.clone();
    let opens = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = opens.clone();
    let mut shell = Shell::new(
        Services {
            projects: Some(host.clone()),
            pick_project: Some(std::sync::Arc::new(move |_| {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Picked::at_once(None)
            })),
            pick_folder: Some(std::sync::Arc::new(move |_: &str| {
                let (tx, rx) = std::sync::mpsc::channel();
                asked_for.lock().unwrap().push(tx);
                rx
            })),
            ..Services::default()
        },
        NOTATIONS,
        &SCREENS,
    );
    shell.state.theme = theme;
    shell.state.remember("Library", std::path::Path::new("/tmp/Library.archforge"), 0);
    shell.state.pin(std::path::Path::new("/Users/robin/Work/Models"));
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1120.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        shell,
    );
    h.run();
    (h, host, asked, opens)
}

#[test]
fn a_more_menus_reached_row_stays_when_a_pick_ending_brings_its_opening_back() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (menu, id) = (crate::home::RECENT.at(0), "home.recent.0.menu");
        let (mut h, host, waits, opens) = pick_waits_harness(theme);
        h.state_mut().pin_from_picker();
        h.run();
        h.state_mut().panels.menu = Some(menu);
        h.run();
        let rows = |h: &Harness<'static, Shell>| ids(h).into_iter().filter(|i| i.starts_with(&format!("{id}."))).count();
        assert_eq!(rows(&h), 1, "{theme:?}: {id} offers no opening while the pick waits");
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        drop(waits.lock().unwrap().pop().expect("a pick was asked for"));
        press_now(&mut h, egui::Key::Enter);
        let s = h.state();
        let opened = (s.is_opening(), host.opens.lock().unwrap().len(), opens.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(opened, (false, 0, 0), "{theme:?}: {id}: Enter opened nothing");
        let left = (s.state.recent.len(), s.state.pinned.len());
        assert_eq!(left, (0, 1), "{theme:?}: {id}: the row reached ran");
        let (mut h, host, waits, opens) = pick_waits_harness(theme);
        h.state_mut().pin_from_picker();
        h.run();
        h.state_mut().panels.menu = Some(menu);
        h.run();
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        drop(waits.lock().unwrap().pop().expect("a pick was asked for"));
        let press = |key, pressed| egui::Event::Key { key, pressed, repeat: false, modifiers: egui::Modifiers::NONE, physical_key: None };
        h.input_mut().events.extend([press(egui::Key::ArrowUp, true), press(egui::Key::ArrowUp, false), press(egui::Key::Enter, true)]);
        h.step();
        h.run();
        let s = h.state();
        let opened = (s.is_opening(), host.opens.lock().unwrap().len(), opens.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!((opened, s.state.recent.len(), s.state.pinned.len()), ((false, 0, 0), 1, 1), "{theme:?}: {id}: Enter ran no row unseen");
        assert_eq!(rows(&h), 2, "{theme:?}: {id}: the menu stays, its opening drawn");
        let (mut h, host, waits, opens) = pick_waits_harness(theme);
        h.state_mut().pin_from_picker();
        h.run();
        h.state_mut().panels.menu = Some(menu);
        h.run();
        drop(waits.lock().unwrap().pop().expect("a pick was asked for"));
        h.input_mut().events.extend([press(egui::Key::ArrowDown, true), press(egui::Key::ArrowDown, false), press(egui::Key::Enter, true)]);
        h.step();
        h.run();
        let s = h.state();
        let opened = (s.is_opening(), host.opens.lock().unwrap().len(), opens.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(
            (opened, s.state.recent.len(), s.state.pinned.len()),
            ((false, 0, 0), 1, 1),
            "{theme:?}: {id}: Enter with nothing reached ran nothing"
        );
        let (mut h, host, _waits, opens) = pick_waits_harness(theme);
        h.state_mut().panels.menu = Some(menu);
        h.run();
        assert_eq!(rows(&h), 2, "{theme:?}: {id} offers its opening");
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        h.state_mut().pin_from_picker();
        press_now(&mut h, egui::Key::Enter);
        let s = h.state();
        let opened = (s.is_opening(), host.opens.lock().unwrap().len(), opens.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!((opened, s.state.recent.len(), s.state.pinned.len()), ((false, 0, 0), 1, 1), "{theme:?}: {id}: nothing ran");
        for same_frame in [false, true] {
            let (mut h, host, waits, opens) = pick_waits_harness(theme);
            h.state_mut().pin_from_picker();
            h.run();
            h.state_mut().panels.menu = Some(menu);
            h.run();
            let at = rect_of(&h, &format!("{id}.0")).center();
            h.event(egui::Event::PointerMoved(at));
            h.run();
            let button =
                |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            if same_frame {
                drop(waits.lock().unwrap().pop().expect("a pick was asked for"));
            }
            h.input_mut().events.push(button(true));
            h.step();
            if !same_frame {
                drop(waits.lock().unwrap().pop().expect("a pick was asked for"));
            }
            h.input_mut().events.push(button(false));
            h.step();
            h.run();
            let s = h.state();
            let opened = (s.is_opening(), host.opens.lock().unwrap().len(), opens.load(std::sync::atomic::Ordering::SeqCst));
            assert_eq!(opened, (false, 0, 0), "{theme:?}: {id}, same frame {same_frame}: the release opened nothing");
            let left = (s.state.recent.len(), s.state.pinned.len());
            assert_eq!(left, (0, 1), "{theme:?}: {id}, same frame {same_frame}: the row pressed ran");
        }
        let (mut h, ..) = pick_waits_harness(theme);
        h.state_mut().panels.menu = Some(menu);
        h.run();
        let (opening, other) = ("Open", "Remove from recent projects");
        reader_click(&mut h, archforge_shell_api::panels::menu_row_id(id, (other, ""), 0));
        let left = (h.state().state.recent.len(), h.state().state.pinned.len());
        assert_eq!(left, (0, 1), "{theme:?}: {id}: a screen reader's click ran its row");
        let (mut h, host, _waits, opens) = pick_waits_harness(theme);
        h.state_mut().panels.menu = Some(menu);
        h.run();
        h.state_mut().pin_from_picker();
        reader_click(&mut h, archforge_shell_api::panels::menu_row_id(id, (opening, ""), 0));
        let s = h.state();
        let opened = (s.is_opening(), host.opens.lock().unwrap().len(), opens.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(
            (opened, s.state.recent.len(), s.state.pinned.len()),
            ((false, 0, 0), 1, 1),
            "{theme:?}: {id}: the click on a row gone ran nothing"
        );
    }
}

#[test]
fn a_menus_rows_of_one_text_are_told_apart() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        crate::i18n::set_language("en");
        let picks = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let swapped = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (picked, swap) = (picks.clone(), swapped.clone());
        let mut shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
        shell.state.theme = theme;
        let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1000.0)).build_ui_state(
            move |ui, shell: &mut Shell| {
                shell.logic(ui.ctx());
                shell.ui(ui);
                let p = crate::ux::palette(shell.state.theme.is_dark());
                let items = ["Order", "Order", "Order"].map(String::from);
                let mut notes = ["Sales", "Billing", "Sales"].map(String::from);
                if swap.load(std::sync::atomic::Ordering::SeqCst) {
                    notes.swap(0, 1);
                }
                let anchor = egui::Rect::from_min_size(egui::pos2(700.0, 600.0), egui::vec2(220.0, 28.0));
                let k = shell.cx(|cx| archforge_shell_api::panels::menu_noted_cx(cx, ui, p, anchor, "test.menu", &items, &notes, &[]));
                picked.lock().unwrap().extend(k.map(|k| (k, notes[k].clone())));
            },
            shell,
        );
        h.run();
        let at = rect_of(&h, "test.menu.0").center();
        click(&mut h, at);
        assert_eq!(picks.lock().unwrap().as_slice(), [(0, "Sales".to_string())], "{theme:?}: the first row, alone, not its twin");
        h.state_mut().panels.menu = Some(crate::panels::MenuId::shell("rows"));
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        swapped.store(true, std::sync::atomic::Ordering::SeqCst);
        press_now(&mut h, egui::Key::Enter);
        assert_eq!(picks.lock().unwrap().last(), Some(&(0, "Billing".to_string())), "{theme:?}: the row of its note");
    }
}

#[test]
fn a_menus_twin_rows_keep_their_ids_when_it_scrolls() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        crate::i18n::set_language("en");
        let picks = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        const TWINS: [&[usize]; 5] = [&[0, 3], &[0, 1, 4], &[2], &[0, 1], &[0]];
        let mode = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (picked, now) = (picks.clone(), mode.clone());
        let mut shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
        shell.state.theme = theme;
        let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1000.0)).with_step_dt(0.1).build_ui_state(
            move |ui, shell: &mut Shell| {
                shell.logic(ui.ctx());
                shell.ui(ui);
                let p = crate::ux::palette(shell.state.theme.is_dark());
                let mut items: Vec<String> = (0..44).map(|n| format!("Row {n}")).collect();
                let mut notes = vec![String::new(); 44];
                for &twin in TWINS[now.load(std::sync::atomic::Ordering::SeqCst)] {
                    (items[twin], notes[twin]) = ("T".to_string(), "template parameter".to_string());
                }
                let anchor = egui::Rect::from_min_size(egui::pos2(700.0, 600.0), egui::vec2(220.0, 28.0));
                picked
                    .lock()
                    .unwrap()
                    .extend(shell.cx(|cx| archforge_shell_api::panels::menu_noted_cx(cx, ui, p, anchor, "test.long", &items, &notes, &[])));
            },
            shell,
        );
        h.run();
        h.state_mut().panels.menu_scroll = Some(("test.long".to_string(), 70.0));
        h.run();
        let ids = ids(&h);
        assert!(!ids.iter().any(|i| i == "test.long.0") && ids.iter().any(|i| i == "test.long.3"), "{theme:?}: the first twin out of sight: {ids:?}");
        let twin = |nth| archforge_shell_api::panels::menu_row_id("test.long", ("T", "template parameter"), nth);
        reader_click(&mut h, twin(0));
        assert!(picks.lock().unwrap().is_empty(), "{theme:?}: the click meant for the first twin ran nothing");
        reader_click(&mut h, twin(1));
        assert_eq!(picks.lock().unwrap().as_slice(), [3], "{theme:?}: the second twin answers to its own");
        mode.store(1, std::sync::atomic::Ordering::SeqCst);
        h.state_mut().panels.menu_scroll = Some(("test.long".to_string(), 70.0));
        h.run_steps(8);
        reader_click(&mut h, twin(2));
        assert_eq!(picks.lock().unwrap().as_slice(), [3, 4], "{theme:?}: the third twin answers to its own");
        mode.store(0, std::sync::atomic::Ordering::SeqCst);
        h.state_mut().panels.menu_scroll = Some(("test.long".to_string(), 0.0));
        h.run();
        mode.store(2, std::sync::atomic::Ordering::SeqCst);
        reader_click(&mut h, twin(0));
        assert_eq!(picks.lock().unwrap().as_slice(), [3, 4], "{theme:?}: the click meant for the twin gone ran nothing");
        mode.store(0, std::sync::atomic::Ordering::SeqCst);
        h.run_steps(8);
        mode.store(2, std::sync::atomic::Ordering::SeqCst);
        h.step();
        reader_click(&mut h, twin(0));
        assert_eq!(picks.lock().unwrap().as_slice(), [3, 4], "{theme:?}: nor a moment later");
        h.run_steps(8);
        reader_click(&mut h, twin(0));
        assert_eq!(picks.lock().unwrap().as_slice(), [3, 4, 2], "{theme:?}: the survivor, on rows unchanged");
        mode.store(3, std::sync::atomic::Ordering::SeqCst);
        h.run();
        let at = rect_of(&h, "test.long.0").center();
        let button =
            |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        h.event(egui::Event::PointerMoved(at));
        h.run();
        h.input_mut().events.push(button(true));
        h.step();
        mode.store(4, std::sync::atomic::Ordering::SeqCst);
        h.run_steps(6);
        h.input_mut().events.push(button(false));
        h.step();
        h.run();
        assert_eq!(picks.lock().unwrap().as_slice(), [3, 4, 2], "{theme:?}: the release on the twin that moved in ran nothing");
        h.run_steps(8);
        click(&mut h, at);
        assert_eq!(picks.lock().unwrap().as_slice(), [3, 4, 2, 0], "{theme:?}: a click on what now shows runs it");
    }
}

type MenuRowsSet = std::sync::Arc<std::sync::Mutex<(Vec<String>, Vec<String>)>>;

fn rows_menu(theme: ThemeKind, rows: &MenuRowsSet, picks: &std::sync::Arc<std::sync::Mutex<Vec<usize>>>) -> Harness<'static, Shell> {
    crate::i18n::set_language("en");
    let (shown, picked) = (rows.clone(), picks.clone());
    let mut shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
    shell.state.theme = theme;
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1000.0)).with_step_dt(0.1).build_ui_state(
        move |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
            let p = crate::ux::palette(shell.state.theme.is_dark());
            let (items, notes) = shown.lock().unwrap().clone();
            let anchor = egui::Rect::from_min_size(egui::pos2(700.0, 600.0), egui::vec2(220.0, 28.0));
            picked
                .lock()
                .unwrap()
                .extend(shell.cx(|cx| archforge_shell_api::panels::menu_noted_cx(cx, ui, p, anchor, "test.rows", &items, &notes, &[])));
        },
        shell,
    );
    h.state_mut().panels.menu = Some(crate::panels::MenuId::shell("rows"));
    h.run();
    h
}

fn menu_rows(rows: &[(&str, &str)]) -> (Vec<String>, Vec<String>) {
    rows.iter().map(|(text, note)| (text.to_string(), note.to_string())).unzip()
}

#[test]
fn a_menus_reach_on_a_twin_is_dropped_when_the_rows_change() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let t = ("T", "template parameter");
        let rows: MenuRowsSet = std::sync::Arc::new(std::sync::Mutex::new(menu_rows(&[("A", ""), t, ("B", "")])));
        let picks = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut h = rows_menu(theme, &rows, &picks);
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        *rows.lock().unwrap() = menu_rows(&[("A", ""), t, t, ("B", "")]);
        h.run_steps(8);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(picks.lock().unwrap().is_empty(), "{theme:?}: Enter ran neither twin");
        for _ in 0..3 {
            key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        }
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(picks.lock().unwrap().as_slice(), [2], "{theme:?}: the twin reached ran");
        let mut h = rows_menu(theme, &rows, &picks);
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        *rows.lock().unwrap() = menu_rows(&[("A", ""), t, ("B", "")]);
        h.run_steps(8);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(picks.lock().unwrap().as_slice(), [2], "{theme:?}: Enter ran not the twin left");
        let mut h = rows_menu(theme, &rows, &picks);
        *rows.lock().unwrap() = menu_rows(&[t, t, ("B", "")]);
        for pressed in [egui::Key::ArrowDown, egui::Key::Enter] {
            let modifiers = egui::Modifiers::NONE;
            h.input_mut().events.push(egui::Event::Key { key: pressed, pressed: true, modifiers, repeat: false, physical_key: None });
            h.step();
        }
        assert_eq!((picks.lock().unwrap().as_slice(), h.state().panels.menu.is_some()), (&[2][..], true), "{theme:?}: not a moment later");
        h.run_steps(8);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(picks.lock().unwrap().as_slice(), [2, 0], "{theme:?}: once it has passed");
    }
}

#[test]
fn a_menus_reach_moved_by_new_rows_is_kept_in_sight() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let numbered = |from: usize, to: usize| (from..to).map(|n| format!("Row {n}")).collect::<Vec<_>>();
        let set = |texts: Vec<String>| (texts.clone(), vec![String::new(); texts.len()]);
        let rows: MenuRowsSet = std::sync::Arc::new(std::sync::Mutex::new(set(numbered(0, 44))));
        let picks = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut h = rows_menu(theme, &rows, &picks);
        for _ in 0..3 {
            key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        }
        let scroll = |h: &Harness<'static, Shell>| h.state().panels.menu_scroll.as_ref().map(|(_, offset)| *offset);
        let before = scroll(&h);
        *rows.lock().unwrap() = set([vec!["New 0".to_string()], numbered(0, 44)].concat());
        h.run();
        assert_eq!(scroll(&h), before, "{theme:?}: no scroll for a row still in sight");
        *rows.lock().unwrap() = set([numbered(100, 140), vec!["New 0".to_string()], numbered(0, 44)].concat());
        h.run();
        assert!(ids(&h).iter().any(|i| i == "test.rows.43"), "{theme:?}: Row 2, now the 44th, in sight: {:?}", ids(&h));
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(picks.lock().unwrap().as_slice(), [43], "{theme:?}: the row reached ran");
    }
}

#[test]
fn a_menus_row_only_touching_its_edge_is_not_drawn() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let set = |texts: Vec<String>| (texts.clone(), vec![String::new(); texts.len()]);
        let rows: MenuRowsSet = std::sync::Arc::new(std::sync::Mutex::new(set((0..44).map(|n| format!("Row {n}")).collect())));
        let picks = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut h = rows_menu(theme, &rows, &picks);
        let scroll = |h: &Harness<'static, Shell>| h.state().panels.menu_scroll.as_ref().map_or(0.0, |(_, offset)| *offset);
        let reached = |h: &Harness<'static, Shell>| h.state().panels.menu_reached.as_ref().map(|(_, i)| *i).expect("a row reached");
        let mut edges = [0, 0];
        for (way, down) in [true, false].into_iter().enumerate() {
            for _ in 0..30 {
                let before = scroll(&h);
                key(&mut h, if down { egui::Key::ArrowDown } else { egui::Key::ArrowUp }, egui::Modifiers::NONE);
                let i = reached(&h);
                let next = if down { i + 1 } else { i.wrapping_sub(1) };
                if scroll(&h) != before && next < 44 {
                    edges[way] += 1;
                    assert!(!ids(&h).contains(&format!("test.rows.{next}")), "{theme:?}: row {next} beside {i} at the edge: {:?}", ids(&h));
                }
            }
        }
        assert!(edges.iter().all(|n| *n > 0), "{theme:?}: rows were brought to the foot and the top: {edges:?}");
    }
}

#[test]
fn a_menus_row_says_the_whole_of_its_text() {
    use egui_kittest::kittest::Queryable as _;
    let rows: MenuRowsSet = std::sync::Arc::new(std::sync::Mutex::new((vec!["Order".into(), "Line".into()], vec![String::new(), "Sales".into()])));
    let h = rows_menu(ThemeKind::Light, &rows, &std::sync::Arc::default());
    for said in ["Order", "Line · Sales"] {
        assert!(h.query_by_label(said).is_some(), "{said}: {:?}", painted(&h));
    }
}

fn reader_click(h: &mut Harness<'static, Shell>, id: egui::Id) {
    let (action, target_tree) = (egui::accesskit::Action::Click, egui::accesskit::TreeId::ROOT);
    let target_node = id.accesskit_id();
    h.input_mut().events.push(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest { action, target_tree, target_node, data: None }));
    h.step();
    h.run();
}

fn press_now(h: &mut Harness<'static, Shell>, key: egui::Key) {
    let modifiers = egui::Modifiers::NONE;
    h.input_mut().events.push(egui::Event::Key { key, pressed: true, modifiers, repeat: false, physical_key: None });
    h.step();
    h.run();
}

#[test]
fn enter_in_homes_search_runs_the_row_last_shown_while_it_is_still_listed() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host, waits, opens) = pick_waits_harness(theme);
        let first = |h: &Harness<'static, Shell>| {
            let texts = painted(h);
            let at = texts.iter().position(|t| ["PROJECTS", "PINNED FOLDERS", "ACTIONS"].contains(&t.as_str()))?;
            texts.get(at..at + 2).map(<[String]>::to_vec)
        };
        h.state_mut().pin_from_picker();
        h.run();
        crate::home_search::open_with(h.state_mut(), "");
        h.run();
        assert_eq!(first(&h), Some(vec!["PINNED FOLDERS".to_string(), "Models".to_string()]), "{theme:?}");
        drop(waits.lock().unwrap().pop().expect("a pick was asked for"));
        press_now(&mut h, egui::Key::Enter);
        assert_eq!(opens.load(std::sync::atomic::Ordering::SeqCst), 1, "{theme:?}: the pinned folder shown ran");
        assert!(!h.state().is_opening() && host.opens.lock().unwrap().is_empty(), "{theme:?}: Library did not open");
        crate::home_search::open_with(h.state_mut(), "");
        h.run();
        assert_eq!(first(&h), Some(vec!["PROJECTS".to_string(), "Library".to_string()]), "{theme:?}");
        let shown = h.state().state.theme;
        h.state_mut().pin_from_picker();
        press_now(&mut h, egui::Key::Enter);
        assert_eq!(opens.load(std::sync::atomic::Ordering::SeqCst), 1, "{theme:?}: the row now first did not run");
        assert!(!h.state().is_opening() && h.state().home_search.open, "{theme:?}: nothing opened, and the list stays");
        assert_eq!(waits.lock().unwrap().len(), 1, "{theme:?}: the pick still waits");
        drop(waits.lock().unwrap().pop());
        crate::home_search::close(h.state_mut());
        h.run();
        let at = rect_of(&h, "home.header.search").center();
        click(&mut h, at);
        h.event(egui::Event::Text("appearance".into()));
        h.step();
        press_now(&mut h, egui::Key::Enter);
        assert_ne!(h.state().state.theme, shown, "{theme:?}: the appearance switch typed for ran");
        let (mut h, host, waits, opens) = pick_waits_harness(theme);
        h.state_mut().pin_from_picker();
        h.run();
        crate::home_search::open_with(h.state_mut(), "");
        h.run();
        drop(waits.lock().unwrap().pop().expect("a pick was asked for"));
        press_now(&mut h, egui::Key::ArrowDown);
        press_now(&mut h, egui::Key::Enter);
        assert!(h.state().new_project.is_some(), "{theme:?}: New project, after the pinned folder, ran");
        let opened = (h.state().is_opening(), host.opens.lock().unwrap().len(), opens.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(opened, (false, 0, 0), "{theme:?}: no project or pinned folder ran");
        let (mut h, host, _waits, opens) = pick_waits_harness(theme);
        crate::home_search::open_with(h.state_mut(), "");
        h.run();
        let key = |key, pressed| egui::Event::Key { key, pressed, repeat: false, modifiers: egui::Modifiers::NONE, physical_key: None };
        h.input_mut().events.extend([key(egui::Key::ArrowDown, true), key(egui::Key::ArrowDown, false), key(egui::Key::Enter, true)]);
        h.step();
        h.run();
        let opened = (host.opens.lock().unwrap().len(), opens.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(opened, (0, 1), "{theme:?}: the pinned folder after Library ran, not Library");
        let (mut h, host, waits, opens) = pick_waits_harness(theme);
        h.state_mut().pin_from_picker();
        h.run();
        crate::home_search::open_with(h.state_mut(), "");
        h.run();
        press_now(&mut h, egui::Key::ArrowUp);
        drop(waits.lock().unwrap().pop().expect("a pick was asked for"));
        let before = (h.state().state.theme, h.state().state.recent_view, h.state().state.recent_sort);
        h.input_mut().events.extend([key(egui::Key::ArrowDown, true), key(egui::Key::ArrowDown, false), key(egui::Key::Enter, true)]);
        h.step();
        h.run();
        let opened = (h.state().is_opening(), host.opens.lock().unwrap().len(), opens.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(opened, (false, 0, 0), "{theme:?}: Library, not yet seen, did not open");
        let after = (h.state().state.theme, h.state().state.recent_view, h.state().state.recent_sort);
        assert!(after == before && h.state().home_search.open, "{theme:?}: nothing ran, and the list stays");
        let (mut h, host, waits, opens) = pick_waits_harness(theme);
        h.state_mut().pin_from_picker();
        h.run();
        crate::home_search::open_with(h.state_mut(), "");
        h.run();
        let at = rect_of(&h, "home.header.search.result.0").center();
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.run();
        drop(waits.lock().unwrap().pop().expect("a pick was asked for"));
        let release = egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE };
        h.input_mut().events.push(release);
        h.step();
        h.run();
        assert!(!h.state().is_opening() && host.opens.lock().unwrap().is_empty(), "{theme:?}: Library did not open");
        assert_eq!(opens.load(std::sync::atomic::Ordering::SeqCst), 1, "{theme:?}: the pinned folder pressed ran");
        crate::home_search::open_with(h.state_mut(), "");
        h.run();
        reader_click(&mut h, crate::home_search::project_row_id("home.header.search", std::path::Path::new("/tmp/Library.archforge")));
        assert_eq!(host.opens.lock().unwrap().len(), 1, "{theme:?}: a screen reader's click opened Library");
    }
}

fn text_colour(h: &Harness<'static, Shell>, text: &str) -> Option<egui::Color32> {
    fn walk(s: &egui::Shape, text: &str) -> Option<egui::Color32> {
        match s {
            egui::Shape::Text(t) if t.galley.job.text == text => {
                let colour = t.galley.job.sections.first().map_or(t.fallback_color, |s| s.format.color);
                let laid_out = if colour == egui::Color32::from(crate::ux::PLACEHOLDER_INK) { t.fallback_color } else { colour };
                Some(t.override_text_color.unwrap_or(laid_out))
            }
            egui::Shape::Vec(v) => v.iter().find_map(|s| walk(s, text)),
            _ => None,
        }
    }
    h.output().shapes.iter().find_map(|c| walk(&c.shape, text))
}

fn icons_in(h: &Harness<'static, Shell>, id: &str) -> Vec<egui::Color32> {
    fn walk(s: &egui::Shape, r: egui::Rect, out: &mut Vec<egui::Color32>) {
        match s {
            egui::Shape::Mesh(m) if !m.vertices.is_empty() && m.vertices.iter().all(|v| r.contains(v.pos)) => {
                out.extend(m.vertices.first().map(|v| v.color))
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, r, out)),
            _ => {}
        }
    }
    let (r, mut out) = (rect_of(h, id), Vec::new());
    h.output().shapes.iter().for_each(|c| walk(&c.shape, r, &mut out));
    out
}

#[test]
fn an_opening_waiting_for_the_hold_turns_the_strips_open_project_off() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        h.run();
        let p = crate::ux::palette(theme.is_dark());
        assert!(points(&mut h, "strip.open-project"), "{theme:?}: Open project live in the project");
        assert_eq!(text_colour(&h, "Open project…"), Some(egui::Color32::from(p.text)), "{theme:?}");
        assert_eq!(icons_in(&h, "strip.open-project"), [egui::Color32::from(p.text_secondary)], "{theme:?}: its plus");
        h.state_mut().begin_hold().unwrap();
        h.state_mut().open_path(std::path::Path::new("/tmp/Later.archforge"));
        assert!(!points(&mut h, "strip.open-project"), "{theme:?}: off while the opening waits for the hold");
        assert_eq!(text_colour(&h, "Open project…"), Some(egui::Color32::from(p.text_muted)), "{theme:?}: and drawn muted");
        assert_eq!(icons_in(&h, "strip.open-project"), [egui::Color32::from(p.text_muted)], "{theme:?}: its plus too");
        end_hold(&mut h, Shell::end_hold);
        let (path, answer) = host.opens.lock().unwrap().pop().expect("the opening runs after the hold");
        answer.send(Ok(crate::Opened { name: "Later".into(), path, ..Default::default() })).unwrap();
        h.run();
        assert!(points(&mut h, "strip.open-project"), "{theme:?}: and back once it has opened");
        assert_eq!(text_colour(&h, "Open project…"), Some(egui::Color32::from(p.text)), "{theme:?}: drawn as live");
    }
}

#[test]
fn a_diagram_takes_a_skill_from_the_skills_panel_and_shows_its_schemas_as_inherited() {
    let (mut h, _, diagram) = diagram_harness();
    let schema_skill = {
        let s = h.state_mut().session.as_mut().unwrap();
        let st = s.doc();
        let schema = st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::PACKAGE)).unwrap()).unwrap().to_string();
        let out = s.execute("skill.add", &serde_json::json!({ "subject": schema, "name": "Layout" })).unwrap();
        s.execute("view.select", &serde_json::json!({ "ids": [diagram] })).unwrap();
        out.value["id"].as_str().unwrap().to_string()
    };
    h.state_mut().state.show_panel(crate::state::Panel::Skills);
    h.run();
    assert!(ids(&h).contains(&format!("workspace.skills.row.{schema_skill}")), "the schema's skill shows as inherited");
    let at = rect_of(&h, "workspace.skills.add").center();
    click(&mut h, at);
    h.run();
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.by_uuid(archforge_mof::Uuid::parse(&diagram).unwrap()).unwrap();
    let own: Vec<_> = archforge_core::skills::skills(st).into_iter().filter(|s| archforge_core::skills::subject_of(st, *s) == Some(d)).collect();
    assert_eq!(own.len(), 1, "the diagram carries the new skill");
    assert_eq!(h.state().canvas.active, Some(st.uuid(own[0]).unwrap()), "it opens in its tab");
}

fn opened_links(h: &Harness<'static, Shell>) -> Vec<String> {
    h.output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| match c {
            egui::OutputCommand::OpenUrl(u) => Some(u.url.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn help_opens_about_archforge_whose_support_destinations_say_they_are_not_set_up_yet() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = harness(theme);
        h.run();
        let at = rect_of(&h, "home.header.help").center();
        click(&mut h, at);
        assert!(h.state().about.is_some(), "{theme:?}");
        let texts = painted(&h);
        assert!(texts.iter().any(|t| t == "About Archforge") && texts.iter().any(|t| t == "Support Archforge"), "{theme:?}: {texts:?}");
        assert!(texts.iter().any(|t| t == "GitHub Sponsors") && texts.iter().any(|t| t == "Ko-fi"), "{texts:?}");
        assert_eq!(texts.iter().filter(|t| *t == "Not set up yet").count(), 2, "{texts:?}");
        let row = rect_of(&h, "about.support.ko-fi").center();
        h.event(egui::Event::PointerMoved(row));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: row, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.step();
        assert!(opened_links(&h).is_empty(), "{:?}", opened_links(&h));
        h.run();
        assert!(h.state().about.is_some());
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(h.state().about.is_none(), "Escape closes it");
    }
}

#[test]
fn about_scrolls_its_body_in_a_short_window_and_keeps_done_clear() {
    let mut h = harness(ThemeKind::Light);
    h.state_mut().services.support = crate::support::Destinations { github_sponsors: None, ko_fi: Some("https://ko-fi.com/archforge".into()) };
    h.set_size(egui::vec2(800.0, 400.0));
    h.state_mut().open_about();
    h.run();
    let foot = rect_of(&h, "about.done").top() - 22.0;
    let ko_fi = |h: &Harness<'static, Shell>| ids(h).iter().any(|i| i == "about.support.ko-fi").then(|| rect_of(h, "about.support.ko-fi"));
    assert!(ko_fi(&h).is_none_or(|r| r.bottom() > foot), "Ko-fi does not fit above the footer before scrolling");
    let over = rect_of(&h, "about.support.github-sponsors").center();
    h.event(egui::Event::PointerMoved(over));
    for _ in 0..6 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -1200.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run_steps(30);
    }
    let r = ko_fi(&h).expect("Ko-fi in view");
    assert!(r.bottom() <= foot, "{r:?} ends above the footer at {foot}");
    let at = rect_of(&h, "about.done").center();
    click(&mut h, at);
    assert!(h.state().about.is_none());
}

#[test]
fn new_project_over_the_workspace_keeps_the_keys_from_it() {
    in_both_appearances(|theme| {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
        crate::explorer::add(h.state_mut(), "package");
        h.run();
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        let rows = crate::explorer::rows(h.state().notation_uis, h.state().session.as_ref().unwrap().doc(), &h.state().explorer);
        let at = rect_of(&h, &format!("workspace.explorer.row.{}", rows[0].id)).center();
        click(&mut h, at);
        h.state_mut().explorer.focused = true;
        let revision = h.state().session.as_ref().unwrap().revision();
        crate::actions::run(h.state_mut(), crate::actions::NEW);
        h.run();
        assert!(has_id(&h, "new-project.name"), "{theme:?}: the dialog shows");
        h.ctx.memory_mut(|m| m.focused().into_iter().for_each(|id| m.surrender_focus(id)));
        for (k, m) in
            [(egui::Key::Delete, egui::Modifiers::NONE), (egui::Key::Backspace, egui::Modifiers::NONE), (egui::Key::Z, egui::Modifiers::COMMAND)]
        {
            key(&mut h, k, m);
            assert!(h.state().new_project.is_some() && h.state().explorer.delete.is_none(), "{theme:?}: {k:?} goes nowhere");
            assert_eq!(h.state().session.as_ref().unwrap().revision(), revision, "{theme:?}: {k:?} did nothing");
        }
    });
}

#[test]
fn while_about_is_open_no_key_reaches_the_models_explorer_or_the_workspace_behind_it() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1120.0));
    crate::explorer::add(h.state_mut(), "package");
    h.run();
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    crate::explorer::add(h.state_mut(), "class");
    h.run();
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    let rows = crate::explorer::rows(h.state().notation_uis, h.state().session.as_ref().unwrap().doc(), &h.state().explorer);
    let at = rect_of(&h, &format!("workspace.explorer.row.{}", rows[1].id)).center();
    click(&mut h, at);
    h.state_mut().explorer.focused = true;
    let selection = h.state().session.as_ref().unwrap().view().selection.clone();
    let revision = h.state().session.as_ref().unwrap().revision();
    let tables = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::CLASS)).count()
    };
    assert_eq!(tables(&h), 1);
    h.state_mut().open_about();
    h.run();
    for (k, m) in [
        (egui::Key::ArrowUp, egui::Modifiers::NONE),
        (egui::Key::ArrowDown, egui::Modifiers::NONE),
        (egui::Key::Delete, egui::Modifiers::NONE),
        (egui::Key::Backspace, egui::Modifiers::NONE),
        (egui::Key::Enter, egui::Modifiers::NONE),
        (egui::Key::F2, egui::Modifiers::NONE),
        (egui::Key::Z, egui::Modifiers::COMMAND),
        (egui::Key::G, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT),
    ] {
        h.event(egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: m });
        h.step();
        h.event(egui::Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers: m });
        h.run();
        assert!(h.state().about.is_some(), "{k:?}: About is still open");
    }
    assert_eq!(h.state().session.as_ref().unwrap().view().selection, selection, "the selection is as it was");
    assert_eq!(tables(&h), 1, "the table is still there");
    assert_eq!(h.state().session.as_ref().unwrap().revision(), revision, "nothing was done or undone");
    assert!(h.state().explorer.delete.is_none() && h.state().explorer.rename.is_none());
    assert!(h.state().generate.is_none(), "Generate does not open over About");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(h.state().about.is_none());
    assert_eq!(h.state().session.as_ref().unwrap().view().selection, selection);
    h.state_mut().explorer.focused = true;
    key(&mut h, egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_ne!(h.state().session.as_ref().unwrap().view().selection, selection, "the arrows walk the tree again");
}

#[test]
fn shift_f10_opens_the_models_row_menu_only_with_shift_alone() {
    use egui::Modifiers as M;
    in_both_appearances(|theme| {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
        h.state_mut().notation_uis = SKETCH_UIS;
        crate::explorer::add(h.state_mut(), "package");
        h.run();
        key(&mut h, egui::Key::Escape, M::NONE);
        let rows = crate::explorer::rows(h.state().notation_uis, h.state().session.as_ref().unwrap().doc(), &h.state().explorer);
        h.state_mut().explorer.focused = true;
        h.run();
        assert!(h.ctx.memory(|m| m.focused().is_none()), "{theme:?}: no widget has the keys, so the tree has them");
        for more in [M::ALT, M::CTRL, M::MAC_CMD | M::COMMAND, M::CTRL | M::COMMAND] {
            key(&mut h, egui::Key::F10, M::SHIFT | more);
            assert_eq!(h.state().explorer.menu, None, "{theme:?}: {more:?} more opens nothing");
        }
        key(&mut h, egui::Key::F10, M::SHIFT);
        assert_eq!(h.state().explorer.row_menu(), Some(rows[0].id), "{theme:?}: ⇧F10 opens the row's menu");
    });
}

#[test]
fn a_created_project_opens_its_model_without_waiting_for_the_pointer() {
    let (mut h, host) = creating_harness();
    let at = centre_of(&h, "new-project.create");
    press(&mut h, at);
    let tx = host.pending.lock().unwrap().pop().expect("a creation was asked for");
    tx.send(Ok(crate::Opened {
        name: "Commerce platform".into(),
        path: "/Users/robin/Documents/Archforge/Commerce platform.archforge".into(),
        ..Default::default()
    }))
    .unwrap();
    h.step();
    assert!(h.state().project.is_some(), "the tab is open");
    assert!(h.ctx.has_requested_repaint(), "the window asks for the frame that opens the model");
    h.step();
    assert_eq!(h.state().adopted.as_deref(), Some(std::path::Path::new("/Users/robin/Documents/Archforge/Commerce platform.archforge")));
}

#[test]
fn the_new_project_dialog_calls_a_project_the_folder_it_is_kept_in() {
    let (h, _host) = creating_harness();
    let texts = painted(&h);
    assert!(texts.iter().any(|t| t == "Creates the folder Commerce platform.archforge here: the project and every version of it."), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains("versioned file") || t.contains("project file")), "a project is a folder, never a file: {texts:?}");
}

#[derive(Default)]
struct DoltHost {
    installed: std::sync::atomic::AtomicBool,
    looks: std::sync::atomic::AtomicUsize,
}

impl crate::ProjectHost for DoltHost {
    fn create(&self, _folder: &std::path::Path, _name: &str) -> std::sync::mpsc::Receiver<Result<crate::Opened, crate::CreateError>> {
        std::sync::mpsc::channel().1
    }

    fn find_dolt(&self) -> std::sync::mpsc::Receiver<Result<(), String>> {
        self.looks.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (tx, rx) = std::sync::mpsc::channel();
        let installed = self.installed.load(std::sync::atomic::Ordering::SeqCst);
        tx.send(if installed { Ok(()) } else { Err("no dolt on the PATH".into()) }).unwrap();
        rx
    }
}

fn dolt_harness(theme: ThemeKind, installed: bool) -> (Harness<'static, Shell>, std::sync::Arc<DoltHost>) {
    crate::i18n::set_language("en");
    let host = std::sync::Arc::new(DoltHost::default());
    host.installed.store(installed, std::sync::atomic::Ordering::SeqCst);
    let mut shell = Shell::new(Services { projects: Some(host.clone()), ..Services::default() }, NOTATIONS, &SCREENS);
    shell.state.theme = theme;
    let mut h = harness_over(shell);
    h.run_steps(4);
    (h, host)
}

fn click_in_one_frame(h: &mut Harness<'static, Shell>, id: &str) {
    let at = centre_of(h, id);
    h.event(egui::Event::PointerMoved(at));
    h.run();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.step();
}

#[test]
fn home_says_when_dolt_is_missing_with_its_install_page_and_looks_again() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host) = dolt_harness(theme, false);
        assert_eq!(h.state().dolt_missing.as_deref(), Some("no dolt on the PATH"), "{theme:?}: looked for at the start");
        let ids = ids(&h);
        for id in ["home.dolt.install", "home.dolt.look-again"] {
            assert!(ids.iter().any(|i| i == id), "{theme:?}: {id} in {ids:?}");
        }
        assert!(!ids.iter().any(|i| i == "home.banner.close"), "{theme:?}: the notice stands in the banner's place");
        let texts = painted(&h);
        assert!(texts.iter().any(|t| t == "Install Dolt to keep your projects"), "{theme:?}: {texts:?}");
        click_in_one_frame(&mut h, "home.dolt.install");
        assert_eq!(opened_links(&h), [crate::home::DOLT_INSTALL], "{theme:?}: Dolt's installation page, in the browser");
        host.installed.store(true, std::sync::atomic::Ordering::SeqCst);
        let at = centre_of(&h, "home.dolt.look-again");
        click(&mut h, at);
        h.run_steps(4);
        assert!(h.state().dolt_missing.is_none(), "{theme:?}");
        assert_eq!(host.looks.load(std::sync::atomic::Ordering::SeqCst), 2, "{theme:?}: once at the start, once for Look again");
        let ids = self::ids(&h);
        assert!(!ids.iter().any(|i| i.starts_with("home.dolt.")), "{theme:?}: {ids:?}");
        assert!(ids.iter().any(|i| i == "home.banner.close"), "{theme:?}: the banner is back");
    }
}

#[test]
fn a_project_made_or_opened_ends_the_notice_without_looking_again() {
    let (mut h, host) = dolt_harness(ThemeKind::Light, false);
    assert!(h.state().dolt_missing.is_some());
    h.state_mut().open_project(crate::Opened { name: "Commerce".into(), path: "/Users/robin/Commerce.archforge".into(), ..Default::default() });
    assert!(h.state().dolt_missing.is_none());
    assert_eq!(host.looks.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[test]
fn with_dolt_there_home_shows_no_notice_and_looks_once() {
    let (mut h, host) = dolt_harness(ThemeKind::Light, true);
    h.run_steps(8);
    assert!(h.state().dolt_missing.is_none());
    assert!(!ids(&h).iter().any(|i| i.starts_with("home.dolt.")));
    assert_eq!(host.looks.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[test]
fn the_new_project_dialog_links_to_dolts_install_page_when_dolt_is_missing() {
    let (mut h, host) = creating_harness();
    assert!(!ids(&h).iter().any(|i| i == "new-project.install-dolt"), "no link before a failure");
    let at = centre_of(&h, "new-project.create");
    press(&mut h, at);
    answer(&mut h, &host, Err(crate::CreateError::DoltMissing { detail: "no dolt on the PATH".into() }));
    click_in_one_frame(&mut h, "new-project.install-dolt");
    assert_eq!(opened_links(&h), [crate::home::DOLT_INSTALL]);
    let at = centre_of(&h, "new-project.create");
    press(&mut h, at);
    answer(&mut h, &host, Err(crate::CreateError::Failed { detail: "the server did not start".into() }));
    assert!(!ids(&h).iter().any(|i| i == "new-project.install-dolt"));
}

#[test]
fn the_activity_rail_puts_diagrams_above_models_in_its_look_and_its_keyboard_order() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
        let (diagrams, models, source) = (
            rect_of(&h, "workspace.explorers.diagrams"),
            rect_of(&h, "workspace.explorers.models"),
            rect_of(&h, "workspace.explorers.source-control"),
        );
        assert!(diagrams.bottom() <= models.top() && models.bottom() <= source.top(), "{theme:?}: Diagrams, then Models, then Source Control");
        let ids = ids(&h);
        let at = |id: &str| ids.iter().position(|i| i == id).unwrap();
        assert!(at("workspace.explorers.diagrams") < at("workspace.explorers.models"), "{theme:?}: {ids:?}");
    }
}

fn agents_harness(
    theme: ThemeKind,
    setup: impl FnOnce(&mut crate::ai_agents::fake::Fake),
) -> (Harness<'static, Shell>, std::sync::Arc<crate::ai_agents::fake::Fake>) {
    use crate::ai_agents::{Look, Provider, Store, fake};
    crate::i18n::set_language("en");
    let mut f = fake::Fake::default();
    *f.look.lock().unwrap() = Look {
        store: Store::MacKeychain,
        claude: fake::found(Provider::Claude),
        codex: fake::found(Provider::Codex),
        claude_key: crate::ai_agents::Key::Absent,
        codex_key: crate::ai_agents::Key::Absent,
    };
    setup(&mut f);
    let f = std::sync::Arc::new(f);
    let mut shell = Shell::new(Services { agents: Some(f.clone()), ..Services::default() }, NOTATIONS, &SCREENS);
    shell.state.theme = theme;
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1400.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        shell,
    );
    h.run();
    (h, f)
}

fn open_agents(h: &mut Harness<'static, Shell>) {
    let at = rect_of(h, "home.header.account").center();
    click(h, at);
    let at = rect_of(h, "settings.nav.agents").center();
    click(h, at);
    h.run();
}

fn calls(f: &crate::ai_agents::fake::Fake) -> [usize; 9] {
    use std::sync::atomic::Ordering::Relaxed;
    let c = &f.calls;
    [
        c.look.load(Relaxed),
        c.keys.load(Relaxed),
        c.save.load(Relaxed),
        c.remove.load(Relaxed),
        c.test.load(Relaxed),
        c.account.load(Relaxed),
        c.login.load(Relaxed),
        c.cancel.load(Relaxed),
        c.logout.load(Relaxed),
    ]
}

fn painted_has(h: &Harness<'static, Shell>, text: &str) -> bool {
    painted(h).iter().any(|t| t.contains(text))
}

#[test]
fn settings_has_a_profile_and_an_ai_agents_section_with_done_in_the_footer() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = agents_harness(theme, |_| {});
        let at = rect_of(&h, "home.header.account").center();
        click(&mut h, at);
        let found = ids(&h);
        for id in ["settings.nav.profile", "settings.nav.agents", "settings.name", "settings.close", "settings.done"] {
            assert!(found.iter().any(|i| i == id), "{theme:?}: {id} in {found:?}");
        }
        let dialog = rect_of(&h, "settings.close");
        let done = rect_of(&h, "settings.done");
        assert!(done.top() > rect_of(&h, "settings.name").bottom(), "Done sits in the footer");
        assert!(dialog.right() - rect_of(&h, "settings.nav.profile").left() > 800.0, "the dialog is 880 wide");
        let at = rect_of(&h, "settings.nav.agents").center();
        click(&mut h, at);
        let found = ids(&h);
        for id in [
            "settings.agents.default",
            "settings.agents.claude.key",
            "settings.agents.claude.save",
            "settings.agents.claude.model",
            "settings.agents.claude.status",
            "settings.agents.codex.way.chatgpt",
            "settings.agents.codex.way.api-key",
            "settings.agents.codex.sign-in",
            "settings.agents.codex.device-code",
            "settings.agents.codex.model",
            "settings.agents.check",
            "settings.agents.test",
        ] {
            assert!(found.iter().any(|i| i == id), "{theme:?}: {id} in {found:?}");
        }
        assert!(!found.iter().any(|i| i == "settings.name"), "Profile's field is not on AI Agents");
        h.event(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
        h.run();
        assert!(h.state().settings.is_none());
    }
}

#[test]
fn opening_ai_agents_reads_the_keys_once_and_sends_nothing() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, f) = agents_harness(theme, |_| {});
        for _ in 0..5 {
            h.run();
        }
        let at_start = calls(&f);
        assert_eq!(at_start, [1, 0, 0, 0, 0, 0, 0, 0, 0], "the programs' look at start, and nothing else");
        open_agents(&mut h);
        for _ in 0..5 {
            h.run();
        }
        let mut keys_read = at_start;
        keys_read[1] = 1;
        keys_read[5] = 1;
        assert_eq!(calls(&f), keys_read, "opening the page read the keys and Codex's account once, and asked for nothing else");
        assert!(painted_has(&h, "Saved in the macOS Keychain"), "the store the read found");
        let at = rect_of(&h, "settings.done").center();
        click(&mut h, at);
        open_agents(&mut h);
        keys_read[5] = 2;
        assert_eq!(calls(&f), keys_read, "the keys are kept until Look again, a save or a removal; Codex's account is read again (AR-222)");
        assert_eq!(f.calls.outward(), 0, "no test message and no sign-in");
        crate::i18n::set_language("en");
        let mut bare = harness(ThemeKind::Dark);
        let at = rect_of(&bare, "home.header.account").center();
        click(&mut bare, at);
        let at = rect_of(&bare, "settings.nav.agents").center();
        click(&mut bare, at);
        assert!(painted_has(&bare, "This build of Archforge has no agent programs to talk to."));
    }
}

#[test]
fn every_designed_state_of_ai_agents_draws_from_the_fake_in_both_appearances() {
    use crate::ai_agents::{AccountError, CodexAccount, Key, LoginEvent, Program, Store, System};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = agents_harness(theme, |_| {});
        open_agents(&mut h);
        assert!(painted_has(&h, "Found · claude 2.1.317") && painted_has(&h, "Found · codex 0.166.0"));
        assert!(painted_has(&h, "Not signed in"));
        let at = rect_of(&h, "settings.agents.claude.model").center();
        click(&mut h, at);
        assert!(h.state().settings.as_ref().unwrap().agents.menu.is_none(), "{theme:?}: the model waits for a key");
        let (mut h, _) = agents_harness(theme, |f| {
            let mut look = f.look.lock().unwrap();
            look.claude = Program::Missing;
            look.codex_key = Key::Saved { last4: "9c1E".into() };
        });
        h.state_mut().state.agents.codex_sign_in = crate::ai_agents::CodexSignIn::ApiKey;
        open_agents(&mut h);
        assert!(painted_has(&h, "Not found") && painted_has(&h, "npm install -g @anthropic-ai/claude-code"));
        assert!(painted_has(&h, "API key saved · ends in 9c1E"));
        for id in [
            "settings.agents.claude.look-again",
            "settings.agents.claude.guide",
            "settings.agents.claude.copy-install",
            "settings.agents.codex.replace",
        ] {
            assert!(ids(&h).iter().any(|i| i == id), "{theme:?}: {id}");
        }
        let at = rect_of(&h, "settings.agents.check").center();
        click(&mut h, at);
        h.run();
        assert!(painted_has(&h, "Claude not found · Codex ready"), "{theme:?}: the badge sums it up");
        let (mut h, _) = agents_harness(theme, |f| f.look.lock().unwrap().claude = Program::Found { version: "2.9.0".into(), tested: false });
        open_agents(&mut h);
        assert!(painted_has(&h, "Not yet tested with this version · claude 2.9.0"));
        let (mut h, _) = agents_harness(theme, |f| {
            f.look.lock().unwrap().claude_key = Key::Saved { last4: "4F2a".into() };
            *f.account.lock().unwrap() = Ok(CodexAccount::SignedIn { email: "you@example.com".into(), plan: Some("ChatGPT Plus".into()) });
        });
        open_agents(&mut h);
        assert!(painted_has(&h, "•••••••••••••••••••• 4F2a"));
        assert!(painted_has(&h, "Signed in as you@example.com · ChatGPT Plus"));
        let at = rect_of(&h, "settings.agents.check").center();
        click(&mut h, at);
        h.run();
        assert!(painted_has(&h, "Checked just now · Claude ready · Codex ready"));
        let (mut h, f) = agents_harness(theme, |f| {
            f.look.lock().unwrap().claude_key = Key::Saved { last4: "4F2a".into() };
            *f.account.lock().unwrap() = Ok(CodexAccount::Expired { email: "you@example.com".into() });
            *f.test.lock().unwrap() = Err(AccountError::KeyRefused { detail: "401, invalid key".into() });
        });
        open_agents(&mut h);
        let at = rect_of(&h, "settings.agents.test").center();
        click(&mut h, at);
        h.run();
        assert_eq!(f.calls.test.load(std::sync::atomic::Ordering::Relaxed), 1, "Send test message goes to the default agent");
        assert!(painted_has(&h, "The provider refused this key when the test message was sent (401, invalid key)."));
        assert!(painted_has(&h, "Sign-in expired") && painted_has(&h, "has expired."));
        let at = rect_of(&h, "settings.agents.check").center();
        click(&mut h, at);
        h.run();
        assert!(painted_has(&h, "Claude key refused · Codex sign-in expired"));
        let (mut h, f) = agents_harness(theme, |f| {
            *f.login.lock().unwrap() =
                vec![LoginEvent::DeviceCode { code: "WXYZ-4821".into(), url: "https://auth.openai.com/codex/device".into(), minutes: 15 }];
        });
        open_agents(&mut h);
        let at = rect_of(&h, "settings.agents.codex.device-code").center();
        click(&mut h, at);
        h.run();
        assert!(painted_has(&h, "WXYZ-4821"));
        for id in ["settings.agents.codex.copy-code", "settings.agents.codex.open-page", "settings.agents.codex.cancel"] {
            assert!(ids(&h).iter().any(|i| i == id), "{theme:?}: {id}");
        }
        let at = rect_of(&h, "settings.agents.codex.cancel").center();
        click(&mut h, at);
        assert_eq!(f.calls.cancel.load(std::sync::atomic::Ordering::Relaxed), 1);
        assert!(h.state().agents.login.is_none());
        let (mut h, _) = agents_harness(theme, |f| {
            *f.login.lock().unwrap() = vec![LoginEvent::Done(CodexAccount::SignedIn { email: "you@example.com".into(), plan: None })];
        });
        open_agents(&mut h);
        let at = rect_of(&h, "settings.agents.codex.sign-in").center();
        click(&mut h, at);
        h.run();
        assert!(painted_has(&h, "Signed in as you@example.com"));
        let (mut h, _) = agents_harness(theme, |f| *f.account.lock().unwrap() = Err(AccountError::NotAvailableYet));
        open_agents(&mut h);
        assert!(painted_has(&h, "Signing in with ChatGPT is not available in this version yet."));
        let (mut h, f) = agents_harness(theme, |f| f.system = System::NotYet);
        open_agents(&mut h);
        assert!(painted_has(&h, "Not available on this system yet"));
        assert_eq!(calls(&f), [0; 9], "nothing is looked for on such a system");
        let _ = Store::NotLooked;
    }
}

#[test]
fn a_key_is_saved_shown_masked_replaced_and_removed() {
    let (mut h, f) = agents_harness(ThemeKind::Light, |_| {});
    open_agents(&mut h);
    let before = calls(&f);
    let at = rect_of(&h, "settings.agents.claude.save").center();
    click(&mut h, at);
    assert_eq!(calls(&f), before, "nothing to save");
    let at = rect_of(&h, "settings.agents.claude.key").center();
    click(&mut h, at);
    h.event(egui::Event::Text("  sk-ant-api03-canary-0000-4F2a\n".into()));
    h.run();
    assert!(!painted_has(&h, "sk-ant-api03"), "the field hides what is typed");
    let at = rect_of(&h, "settings.agents.claude.save").center();
    click(&mut h, at);
    h.run();
    assert_eq!(f.saved.lock().unwrap().as_slice(), &[(crate::ai_agents::Provider::Claude, "4F2a".to_string())]);
    assert!(painted_has(&h, "•••••••••••••••••••• 4F2a"));
    assert!(!painted_has(&h, "canary"), "the key is never shown again");
    assert!(ids(&h).iter().any(|i| i == "settings.agents.claude.key.masked"));
    let at = rect_of(&h, "settings.agents.claude.model").center();
    click(&mut h, at);
    let at = rect_of(&h, "settings.agents.claude.model.2").center();
    click(&mut h, at);
    assert_eq!(h.state().state.agents.claude_model, "opus");
    let at = rect_of(&h, "settings.agents.claude.replace").center();
    click(&mut h, at);
    h.event(egui::Event::Text("sk-ant-api03-second-key-9z9Z".into()));
    h.run();
    let at = rect_of(&h, "settings.agents.claude.save").center();
    click(&mut h, at);
    h.run();
    assert!(painted_has(&h, "•••••••••••••••••••• 9z9Z"), "the new key replaced the old one");
    let at = rect_of(&h, "settings.agents.claude.replace").center();
    click(&mut h, at);
    h.event(egui::Event::Text("not a key".into()));
    h.run();
    let at = rect_of(&h, "settings.agents.claude.save").center();
    click(&mut h, at);
    h.run();
    assert!(painted_has(&h, "A key is one word, without spaces."));
    let at = rect_of(&h, "settings.agents.claude.cancel").center();
    click(&mut h, at);
    let at = rect_of(&h, "settings.agents.claude.remove").center();
    click(&mut h, at);
    h.run();
    assert_eq!(h.state().agents.look.claude_key, crate::ai_agents::Key::Absent);
    assert!(ids(&h).iter().any(|i| i == "settings.agents.claude.key"), "the field is back");
}

#[test]
fn without_a_secure_store_keys_cannot_be_saved_but_chatgpt_sign_in_works() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, f) = agents_harness(theme, |f| {
            f.look.lock().unwrap().store = crate::ai_agents::Store::Missing { why: "no Secret Service".into() };
        });
        open_agents(&mut h);
        assert!(painted_has(&h, "No secure store on this system"));
        assert!(painted_has(&h, "Can't be saved: there is no secure store to keep it in."));
        let at = rect_of(&h, "settings.agents.claude.key").center();
        click(&mut h, at);
        h.event(egui::Event::Text("sk-ant-api03-canary-0000-4F2a".into()));
        h.run();
        let at = rect_of(&h, "settings.agents.claude.save").center();
        click(&mut h, at);
        h.run();
        assert_eq!(f.calls.save.load(std::sync::atomic::Ordering::Relaxed), 0, "{theme:?}: no key reaches the host");
        let at = rect_of(&h, "settings.agents.codex.way.api-key").center();
        click(&mut h, at);
        assert_eq!(h.state().state.agents.codex_sign_in, crate::ai_agents::CodexSignIn::ChatGpt);
        let at = rect_of(&h, "settings.agents.codex.sign-in").center();
        click(&mut h, at);
        assert_eq!(f.calls.login.load(std::sync::atomic::Ordering::Relaxed), 1, "{theme:?}: ChatGPT sign-in still starts");
        assert!(painted_has(&h, "no Secret Service"));
        assert!(painted_has(&h, "Start one and restart Archforge to save keys"));
        assert!(!ids(&h).iter().any(|i| i == "settings.agents.store.look-again"), "looking again cannot find a store started later");
    }
}

#[test]
fn the_own_files_note_shows_where_no_secure_store_opened() {
    use crate::ai_agents::{CodexAccount, Store};
    let note = "keeps its ChatGPT sign-in in its own files";
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for (store, shown) in [
            (Store::Missing { why: "no Secret Service".into() }, true),
            (Store::MacKeychain, false),
            (Store::SecretService, false),
            (Store::NotLooked, false),
            (Store::Other, false),
        ] {
            let (mut h, _) = agents_harness(theme, |f| {
                f.look.lock().unwrap().store = store.clone();
                *f.account.lock().unwrap() = Ok(CodexAccount::SignedIn { email: "you@example.com".into(), plan: None });
            });
            open_agents(&mut h);
            h.run();
            assert_eq!(painted_has(&h, note), shown, "{theme:?}: {store:?}");
            assert!(painted_has(&h, "you@example.com"), "{theme:?}: {store:?}: the account was read");
        }
    }
}

#[test]
fn ai_agents_has_no_chat_switch_and_keeps_the_default_agent() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = agents_harness(theme, |_| {});
        open_agents(&mut h);
        assert!(!ids(&h).iter().any(|i| i == "settings.agents.chat-uses-model"), "{theme:?}");
        assert!(!painted_has(&h, "Let Chat use the model"), "{theme:?}");
        let at = rect_of(&h, "settings.agents.default").center();
        click(&mut h, at);
        let at = rect_of(&h, "settings.agents.default.1").center();
        click(&mut h, at);
        assert_eq!(h.state().state.agents.default_agent, crate::ai_agents::Provider::Codex, "{theme:?}");
        let text = serde_json::to_string(&h.state().state).unwrap();
        assert!(!text.contains("chat_uses_model"), "{theme:?}: {text}");
        let mut back: UiState = serde_json::from_str(&text).unwrap();
        back.sanitize();
        assert_eq!(back.agents.default_agent, crate::ai_agents::Provider::Codex, "{theme:?}");
    }
    assert_eq!(earlier_agent_choices(true), earlier_agent_choices(false));
    assert_eq!(earlier_agent_choices(true).claude_model, "sonnet");
}

#[test]
fn a_key_typed_and_not_saved_is_dropped_with_the_fields_memory_of_it() {
    let (mut h, f) = agents_harness(ThemeKind::Light, |_| {});
    open_agents(&mut h);
    let field = egui::Id::unique(("automation", "settings.agents.claude.key"));
    for leave in ["escape", "profile", "done"] {
        if leave != "escape" || h.state().settings.is_none() {
            open_agents(&mut h);
        }
        let at = rect_of(&h, "settings.agents.claude.key").center();
        click(&mut h, at);
        for part in ["sk-ant-", "api03-", "canary-0000-4F2a"] {
            h.event(egui::Event::Text(part.into()));
            h.run();
        }
        assert!(crate::settings_agents::drafted(&h.state().settings.as_ref().unwrap().agents), "{leave}: typed");
        let undo = egui::text_edit::TextEditState::load(&h.ctx, field).map(|s| s.undoer().has_undo(&Default::default()));
        assert_ne!(undo, Some(true), "{leave}: the hidden field keeps no undo history of the key");
        match leave {
            "escape" => {
                h.event(egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
                h.run();
                assert!(h.state().settings.is_none());
            }
            "profile" => {
                let at = rect_of(&h, "settings.nav.profile").center();
                click(&mut h, at);
                assert!(!crate::settings_agents::drafted(&h.state().settings.as_ref().unwrap().agents), "another section drops the draft");
                let at = rect_of(&h, "settings.done").center();
                click(&mut h, at);
            }
            _ => {
                let at = rect_of(&h, "settings.done").center();
                click(&mut h, at);
            }
        }
        let state = egui::text_edit::TextEditState::load(&h.ctx, field);
        assert!(state.is_none_or(|s| !s.undoer().has_undo(&Default::default())), "{leave}: the field's memory is cleared");
    }
    assert_eq!(f.calls.save.load(std::sync::atomic::Ordering::Relaxed), 0, "nothing was saved");
}

#[test]
fn a_codex_sign_in_that_expires_mid_run_shows_as_expired_after_check_connection_and_reopening() {
    use crate::ai_agents::CodexAccount;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        const EXPIRED: &str = "The ChatGPT sign-in for you@example.com has expired.";
        for trigger in ["check connection", "reopening Settings", "another section and back"] {
            let (mut h, f) = agents_harness(theme, |f| {
                *f.account.lock().unwrap() = Ok(CodexAccount::SignedIn { email: "you@example.com".into(), plan: None });
            });
            open_agents(&mut h);
            assert!(painted_has(&h, "Signed in as you@example.com"), "{trigger}");
            *f.account.lock().unwrap() = Ok(CodexAccount::Expired { email: String::new() });
            if trigger == "check connection" {
                let at = rect_of(&h, "settings.agents.check").center();
                click(&mut h, at);
            } else if trigger == "reopening Settings" {
                let at = rect_of(&h, "settings.done").center();
                click(&mut h, at);
                open_agents(&mut h);
            } else {
                let at = rect_of(&h, "settings.nav.profile").center();
                click(&mut h, at);
                let at = rect_of(&h, "settings.nav.agents").center();
                click(&mut h, at);
            }
            h.run();
            assert_eq!(f.calls.account.load(std::sync::atomic::Ordering::Relaxed), 2, "{theme:?} {trigger}: read again");
            assert!(painted_has(&h, EXPIRED), "{theme:?} {trigger}: {:?}", painted(&h));
            assert!(!painted_has(&h, "Signed in as"), "{trigger}");
        }
    }
}

#[test]
fn an_expiry_found_before_the_email_was_known_stays_once_a_read_brings_it() {
    use crate::ai_agents::{AccountError, CodexAccount};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, f) = agents_harness(theme, |f| *f.account.lock().unwrap() = Err(AccountError::Failed { detail: "no answer".into() }));
        open_agents(&mut h);
        assert!(painted_has(&h, "The sign-in could not be read: no answer"), "{theme:?}");
        *f.account.lock().unwrap() = Ok(CodexAccount::SignedIn { email: "you@example.com".into(), plan: None });
        crate::ai_agents::sign_in_expired(h.state_mut());
        h.run();
        assert_eq!(h.state().agents.codex, Some(Ok(CodexAccount::Expired { email: "you@example.com".into() })), "{theme:?}");
        assert!(painted_has(&h, "The ChatGPT sign-in for you@example.com has expired."), "{theme:?}: {:?}", painted(&h));
    }
}

#[test]
fn an_account_read_older_than_a_sign_out_does_not_undo_it() {
    use crate::ai_agents::CodexAccount;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, f) = agents_harness(theme, |f| {
            *f.account.lock().unwrap() = Ok(CodexAccount::SignedIn { email: "you@example.com".into(), plan: None });
        });
        open_agents(&mut h);
        assert!(painted_has(&h, "Signed in as you@example.com"), "{theme:?}");
        f.hold_account.store(true, std::sync::atomic::Ordering::Relaxed);
        crate::ai_agents::reread_account(h.state_mut());
        h.run();
        assert_eq!(f.held_account.lock().unwrap().len(), 1, "{theme:?}: the read waits");
        let at = rect_of(&h, "settings.agents.codex.sign-in").center();
        click(&mut h, at);
        h.run();
        assert!(painted_has(&h, "Not signed in"), "{theme:?}");
        f.release_account();
        h.run();
        assert_eq!(h.state().agents.codex, Some(Ok(CodexAccount::NotSignedIn)), "{theme:?}");
        assert!(painted_has(&h, "Not signed in") && !painted_has(&h, "Signed in as"), "{theme:?}");
    }
}

#[test]
fn an_account_read_older_than_a_sign_in_does_not_undo_it_nor_hold_check_connection() {
    use crate::ai_agents::{CodexAccount, LoginEvent};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, f) = agents_harness(theme, |f| {
            *f.login.lock().unwrap() = vec![LoginEvent::Done(CodexAccount::SignedIn { email: "you@example.com".into(), plan: None })];
        });
        open_agents(&mut h);
        assert!(painted_has(&h, "Not signed in"), "{theme:?}");
        f.hold_account.store(true, std::sync::atomic::Ordering::Relaxed);
        let at = rect_of(&h, "settings.agents.check").center();
        click(&mut h, at);
        assert_eq!(f.held_account.lock().unwrap().len(), 1, "{theme:?}: the read waits");
        assert!(h.state().agents.checking(), "{theme:?}: the check waits for it");
        let at = rect_of(&h, "settings.agents.codex.sign-in").center();
        h.event(egui::Event::PointerMoved(at));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.step();
        h.step();
        assert_eq!(h.state().agents.codex, Some(Ok(CodexAccount::SignedIn { email: "you@example.com".into(), plan: None })), "{theme:?}");
        assert!(!h.state().agents.checking(), "{theme:?}: the check ended with the sign-in");
        h.run();
        assert!(painted_has(&h, "Signed in as you@example.com"), "{theme:?}");
        assert!(painted_has(&h, "Codex ready"), "{theme:?}: {:?}", painted(&h));
        f.release_account();
        h.run();
        assert!(painted_has(&h, "Signed in as you@example.com") && !painted_has(&h, "Not signed in"), "{theme:?}");
    }
}

#[test]
fn another_account_read_after_an_expiry_is_not_taken_as_expired() {
    use crate::ai_agents::CodexAccount;
    let signed_in = |email: &str| Ok(CodexAccount::SignedIn { email: email.into(), plan: None });
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, f) = agents_harness(theme, |f| *f.account.lock().unwrap() = signed_in("a@example.com"));
        open_agents(&mut h);
        crate::ai_agents::sign_in_expired(h.state_mut());
        h.run();
        assert_eq!(h.state().agents.codex, Some(Ok(CodexAccount::Expired { email: "a@example.com".into() })), "{theme:?}");
        *f.account.lock().unwrap() = signed_in("b@example.com");
        for read in ["first", "second"] {
            crate::ai_agents::reread_account(h.state_mut());
            h.run();
            assert_eq!(h.state().agents.codex, Some(signed_in("b@example.com")), "{theme:?}: {read} read");
        }
        assert!(painted_has(&h, "Signed in as b@example.com"), "{theme:?}: {:?}", painted(&h));
    }
}

#[test]
fn a_sign_in_that_times_out_or_is_cancelled_by_codex_says_so() {
    use crate::ai_agents::{AccountError, LoginEvent};
    for (error, said) in [
        (AccountError::SignInTimedOut, "The sign-in was not finished in time. Sign in again."),
        (AccountError::SignInCancelled, "The codex program cancelled the sign-in. Sign in again."),
    ] {
        let (mut h, f) = agents_harness(ThemeKind::Light, |f| {
            *f.login.lock().unwrap() = vec![
                LoginEvent::DeviceCode { code: "WXYZ-4821".into(), url: "https://auth.openai.com/codex/device".into(), minutes: 15 },
                LoginEvent::Failed(error.clone()),
            ];
        });
        open_agents(&mut h);
        let at = rect_of(&h, "settings.agents.codex.device-code").center();
        click(&mut h, at);
        h.run();
        assert!(h.state().agents.login.is_none(), "{error:?}: the sign-in is over");
        assert!(painted_has(&h, said), "{error:?}");
        let at = rect_of(&h, "settings.agents.codex.sign-in").center();
        click(&mut h, at);
        assert_eq!(f.calls.login.load(std::sync::atomic::Ordering::Relaxed), 2, "{error:?}: it can start again");
    }
}

#[test]
fn the_device_code_card_shows_the_sign_in_address_to_select_and_copy() {
    use crate::ai_agents::LoginEvent;
    let url = "https://auth.openai.com/codex/device";
    let (mut h, _) = agents_harness(ThemeKind::Light, |f| {
        *f.login.lock().unwrap() = vec![LoginEvent::DeviceCode { code: "WXYZ-4821".into(), url: url.into(), minutes: 15 }];
    });
    open_agents(&mut h);
    let at = rect_of(&h, "settings.agents.codex.device-code").center();
    click(&mut h, at);
    h.run();
    assert!(painted_has(&h, "WXYZ-4821"));
    assert!(painted_has(&h, url), "the card shows the address");
    for id in ["settings.agents.codex.address", "settings.agents.codex.copy-address", "settings.agents.codex.open-page"] {
        assert!(ids(&h).iter().any(|i| i == id), "{id}");
    }
    assert!(rect_of(&h, "settings.agents.codex.address").top() > rect_of(&h, "settings.agents.codex.code").bottom(), "under the code");
    let at = rect_of(&h, "settings.agents.codex.address").center();
    click(&mut h, at);
    let field = crate::widgets::egui_id("settings.agents.codex.address");
    assert!(egui::text_edit::TextEditState::load(&h.ctx, field).and_then(|s| s.cursor.char_range()).is_some(), "the address is selectable");
    assert!(painted_has(&h, url), "selecting it changes nothing");
    let at = rect_of(&h, "settings.agents.codex.copy-address").center();
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.step();
    let copied: Vec<String> = h
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(copied, vec![url.to_string()]);
    let (mut h, _) = agents_harness(ThemeKind::Light, |f| {
        *f.login.lock().unwrap() =
            vec![LoginEvent::DeviceCode { code: "WXYZ-4821".into(), url: "https://example.com/codex/device".into(), minutes: 15 }];
    });
    open_agents(&mut h);
    let at = rect_of(&h, "settings.agents.codex.device-code").center();
    click(&mut h, at);
    h.run();
    assert!(painted_has(&h, "WXYZ-4821"));
    assert!(!painted_has(&h, "example.com"));
    assert!(painted_has(&h, "Not an address Archforge opens"));
    assert!(!ids(&h).iter().any(|i| i == "settings.agents.codex.copy-address"));
}

#[test]
fn a_device_code_that_is_not_letters_digits_and_hyphens_is_not_shown() {
    use crate::ai_agents::LoginEvent;
    let (mut h, _) = agents_harness(ThemeKind::Light, |f| {
        *f.login.lock().unwrap() =
            vec![LoginEvent::DeviceCode { code: "WXYZ\u{202E}4821".into(), url: "https://auth.openai.com/codex/device".into(), minutes: 15 }];
    });
    open_agents(&mut h);
    let at = rect_of(&h, "settings.agents.codex.device-code").center();
    click(&mut h, at);
    h.run();
    assert!(h.state().agents.login.is_none());
    assert!(painted_has(&h, "The sign-in gave a code that is not letters, digits and hyphens."));
    assert!(!painted_has(&h, "4821"));
}

#[test]
fn ai_agents_choices_a_later_version_wrote_fall_back_to_the_defaults_alone() {
    let mut state: UiState = serde_json::from_str(r#"{"user_name":"Ada","agents":{"default_agent":"Gemini","chat_uses_model":true}}"#).unwrap();
    state.sanitize();
    assert_eq!(state.user_name, "Ada", "the rest of the file is read");
    assert_eq!(state.agents, crate::ai_agents::AgentPrefs::default());
}

#[test]
fn starting_and_opening_other_pages_reads_no_key() {
    let (mut h, f) = agents_harness(ThemeKind::Light, |_| {});
    let keys = |f: &crate::ai_agents::fake::Fake| f.calls.keys.load(std::sync::atomic::Ordering::Relaxed);
    for _ in 0..5 {
        h.run();
    }
    assert_eq!(keys(&f), 0, "launching never touches the secure store");
    let at = rect_of(&h, "home.header.account").center();
    click(&mut h, at);
    assert!(ids(&h).iter().any(|i| i == "settings.name"));
    let at = rect_of(&h, "settings.done").center();
    click(&mut h, at);
    h.state_mut().open_about();
    h.run();
    h.event(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run();
    let at = rect_of(&h, "home.header.search").center();
    click(&mut h, at);
    assert_eq!(keys(&f), 0, "no page but AI Agents reads a key");
    h.event(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run();
    open_agents(&mut h);
    assert_eq!(keys(&f), 1);
    crate::ai_agents::look(h.state_mut());
    h.run();
    assert_eq!(keys(&f), 2, "Look again reads the keys again");
}

#[test]
fn a_key_saved_while_the_keys_are_being_read_stays_when_the_read_answers() {
    let (mut h, f) = agents_harness(ThemeKind::Light, |f| {
        f.hold_keys = true;
        f.look.lock().unwrap().codex_key = crate::ai_agents::Key::Saved { last4: "9c1E".into() };
    });
    open_agents(&mut h);
    assert!(!h.state().agents.keys_known(), "the read is still running");
    let at = rect_of(&h, "settings.agents.claude.key").center();
    click(&mut h, at);
    h.event(egui::Event::Text("sk-ant-api03-saved-meanwhile-4F2a".into()));
    h.run();
    let at = rect_of(&h, "settings.agents.claude.save").center();
    click(&mut h, at);
    h.run();
    let saved = crate::ai_agents::Key::Saved { last4: "4F2a".into() };
    assert_eq!(h.state().agents.look.claude_key, saved);
    f.release_keys();
    h.run();
    assert!(h.state().agents.keys_known());
    assert_eq!(h.state().agents.look.claude_key, saved, "the older read does not undo the save");
    assert_eq!(h.state().agents.look.codex_key, crate::ai_agents::Key::Saved { last4: "9c1E".into() });
    crate::ai_agents::look(h.state_mut());
    h.run();
    f.release_keys();
    h.run();
    assert_eq!(h.state().agents.look.claude_key, saved, "the store holds it now");
}

fn chat_workspace(theme: ThemeKind) -> (Harness<'static, Shell>, std::sync::Arc<crate::ai_agents::fake::Fake>) {
    use crate::ai_agents::{Look, Provider, fake};
    crate::i18n::set_language("en");
    let f = fake::Fake::default();
    *f.look.lock().unwrap() = Look { claude: fake::found(Provider::Claude), codex: fake::found(Provider::Codex), ..Look::default() };
    let f = std::sync::Arc::new(f);
    let mut shell = Shell::new(Services { ids: Some(test_ids()), agents: Some(f.clone()), ..Services::default() }, NOTATIONS, &SCREENS);
    shell.state.theme = theme;
    shell.open_project(crate::Opened { name: "Commerce platform".into(), path: "/tmp/Commerce platform.archforge".into(), ..Default::default() });
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1000.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        shell,
    );
    h.run();
    (h, f)
}

fn painted_dots(h: &Harness<'static, Shell>) -> Vec<egui::Color32> {
    fn walk(s: &egui::Shape, out: &mut Vec<egui::Color32>) {
        match s {
            egui::Shape::Circle(c) => out.push(c.fill),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

fn chat_id(n: u64) -> String {
    format!("00000000-0000-4000-8000-{n:012x}")
}

fn chat_start(n: u64, provider: crate::ai_agents::Provider) -> crate::chat::ChatStart {
    crate::chat::ChatStart {
        chat: chat_id(n),
        provider,
        model: "default".into(),
        origin: format!("Chat {n}"),
        allow_changes: false,
        resume: false,
        codex_sign_in: crate::ai_agents::CodexSignIn::ChatGpt,
    }
}

#[test]
fn the_status_bar_says_whether_chat_holds_agent_access_and_opens_ai_agents() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, f) = chat_workspace(theme);
        let p = crate::ux::palette(theme.is_dark());
        assert!(painted_has(&h, "Agent access off") && !painted_has(&h, "Chat is using the model"), "{theme:?}");
        assert!(painted_dots(&h).contains(&egui::Color32::from(p.purple)), "{theme:?}: the purple dot");
        assert!(ids(&h).iter().any(|i| i == "workspace.status.agent"));
        assert!(f.access(true));
        h.run();
        assert!(h.state().chats.holds_access());
        assert!(painted_has(&h, "Chat is using the model") && !painted_has(&h, "Agent access off"), "{theme:?}");
        assert!(
            painted_dots(&h).contains(&egui::Color32::from(p.accent)) && !painted_dots(&h).contains(&egui::Color32::from(p.purple)),
            "{theme:?}: the accent dot alone"
        );
        let at = rect_of(&h, "workspace.status.agent").center();
        h.event(egui::Event::PointerMoved(at));
        for _ in 0..90 {
            h.step();
        }
        assert_eq!(h.output().platform_output.cursor_icon, egui::CursorIcon::PointingHand, "{theme:?}");
        assert!(painted_has(&h, "AI Agents"), "{theme:?}: its tooltip");
        click(&mut h, at);
        assert_eq!(h.state().settings.as_ref().map(|d| d.section), Some(crate::settings::Section::Agents), "{theme:?}");
        h.state_mut().settings = None;
        h.run();
        assert!(f.access(false));
        h.run();
        assert!(painted_has(&h, "Agent access off") && !painted_has(&h, "Chat is using the model"), "{theme:?}");
        let target = crate::widgets::egui_id("workspace.status.agent");
        let mut reached = false;
        for _ in 0..400 {
            key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
            if h.ctx.memory(|m| m.focused()) == Some(target) {
                reached = true;
                break;
            }
        }
        assert!(reached, "{theme:?}: Tab reaches the item");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(h.state().settings.as_ref().map(|d| d.section), Some(crate::settings::Section::Agents), "{theme:?}: Enter opens it");
    }
}

#[test]
fn a_conversation_is_checked_before_the_host_is_asked_and_its_events_are_kept_in_order() {
    use crate::ai_agents::Provider;
    use crate::chat::{ChatEvent, ChatRefusal, MAX_SESSIONS, MAX_WAITING};
    use std::sync::atomic::Ordering::Relaxed;
    let (mut h, f) = agents_harness(ThemeKind::Light, |_| {});
    assert_eq!(f.calls.connect.load(Relaxed), 1, "the window connected its events once");
    for bad in ["", "Chat 1", "00000000-0000-4000-8000-00000000000G", "00000000-0000-4000-8000-0000000000001", "../../etc/passwd"] {
        let mut start = chat_start(1, Provider::Claude);
        start.chat = bad.into();
        assert_eq!(crate::chat::start(h.state_mut(), start), Err(ChatRefusal::BadId { bytes: bad.len() }), "{bad:?}");
        assert!(crate::chat::send(h.state(), bad, "hi".into()).is_err());
    }
    assert_eq!(f.calls.start.load(Relaxed), 0);
    crate::chat::start(h.state_mut(), chat_start(1, Provider::Claude)).unwrap();
    assert_eq!(f.calls.start.load(Relaxed), 1, "the host is asked");
    crate::chat::send(h.state(), &chat_id(1), "hi".into()).unwrap();
    assert_eq!(f.calls.send.load(Relaxed), 1, "and sent the message");
    assert_eq!(crate::chat::start(h.state_mut(), chat_start(1, Provider::Claude)), Err(ChatRefusal::AlreadyRunning));
    h.run();
    assert_eq!(f.calls.account.load(Relaxed), 0, "a Claude conversation does not read Codex's account");
    crate::chat::start(h.state_mut(), chat_start(2, Provider::Codex)).unwrap();
    h.run();
    assert_eq!(f.calls.account.load(Relaxed), 1, "a Codex conversation reads Codex's account");
    let one = chat_id(1);
    assert!(f.emit(&one, ChatEvent::Started { model: "sonnet".into(), access: false }));
    for n in 0..MAX_WAITING + 9 {
        f.emit(&one, ChatEvent::Text { delta: n.to_string() });
    }
    crate::chat::end(h.state(), &one).unwrap();
    h.run();
    assert!(!h.state().chats.running(&one));
    assert_eq!(h.state().chats.dropped(&one), 11, "ten past the cap, and one to make room for the end");
    let events = crate::chat::take_events(h.state_mut(), &one);
    assert_eq!(events.len(), MAX_WAITING);
    assert_eq!(events.first(), Some(&ChatEvent::Text { delta: "0".into() }));
    assert_eq!(events.get(MAX_WAITING - 2), Some(&ChatEvent::Text { delta: (MAX_WAITING - 2).to_string() }));
    assert_eq!(events.last(), Some(&ChatEvent::Ended { failure: None }), "the end is never dropped");
    assert!(crate::chat::take_events(h.state_mut(), &one).is_empty(), "an ended conversation, its events taken, is forgotten");
    crate::chat::end(h.state(), &chat_id(2)).unwrap();
    h.run();
    for n in 3..=(MAX_SESSIONS as u64 + 1) {
        crate::chat::start(h.state_mut(), chat_start(n, Provider::Claude)).unwrap();
        crate::chat::end(h.state(), &chat_id(n)).unwrap();
        h.run();
    }
    assert_eq!(h.state().chats.kept(), MAX_SESSIONS);
    let refused = crate::chat::start(h.state_mut(), chat_start(100, Provider::Claude));
    assert_eq!(refused, Err(ChatRefusal::TooMany { most: MAX_SESSIONS }));
    crate::chat::take_events(h.state_mut(), &chat_id(3));
    assert!(crate::chat::start(h.state_mut(), chat_start(100, Provider::Claude)).is_ok());
}

#[test]
fn a_conversations_waiting_events_are_capped_by_their_bytes_too() {
    use crate::ai_agents::Provider;
    use crate::chat::{ChatEvent, MAX_WAITING_BYTES};
    let (mut h, f) = agents_harness(ThemeKind::Light, |_| {});
    crate::chat::start(h.state_mut(), chat_start(1, Provider::Claude)).unwrap();
    let one = chat_id(1);
    let big = || ChatEvent::Message { text: "x".repeat(MAX_WAITING_BYTES / 3 + 1) };
    for _ in 0..3 {
        f.emit(&one, big());
    }
    h.run();
    assert_eq!(h.state().chats.dropped(&one), 1, "the third would pass the bytes' cap");
    let failure = crate::chat::ChatFailure { kind: crate::chat::FailureKind::Other, detail: "y".repeat(MAX_WAITING_BYTES / 3), reset: None };
    let end = ChatEvent::Ended { failure: Some(failure) };
    f.emit(&one, end.clone());
    h.run();
    assert_eq!(h.state().chats.dropped(&one), 2, "the oldest message gave its place to the end");
    let events = crate::chat::take_events(h.state_mut(), &one);
    assert_eq!(events.len(), 2, "one message and the end");
    assert_eq!(events.last(), Some(&end));
    let waiting = std::sync::Arc::new(crate::chat::Waiting::default());
    let first = crate::chat::Ticket::take(&waiting, MAX_WAITING_BYTES / 2 + 1).unwrap();
    assert!(crate::chat::Ticket::take(&waiting, MAX_WAITING_BYTES / 2).is_none(), "past the bytes' cap");
    drop(first);
    assert!(crate::chat::Ticket::take(&waiting, MAX_WAITING_BYTES / 2).is_some(), "given back");
}

fn selection(h: &Harness<'static, Shell>) -> Vec<archforge_mof::Obj> {
    h.state().session.as_ref().unwrap().view().selection.clone()
}

#[test]
fn the_kinds_asked_are_the_shells_and_the_kind_shown_is_the_active_tabs() {
    let (mut h, d, ..) = sketch_harness();
    let shell = h.state_mut();
    let id = archforge_mof::Uuid::parse(&d).unwrap();
    let store = shell.session.as_ref().unwrap().doc();
    let diagram = store.by_uuid(id).unwrap();
    assert_eq!(crate::kinds::kind_of(shell, store, diagram).map(|k| k.kind()), Some(SKETCH));
    let others: &[&'static dyn crate::kinds::DiagramKind] = &[&SECOND_SKETCH_KINDS[0], &SECOND_SKETCH_KINDS[1]];
    assert!(archforge_shell_api::kinds::kind_of(others, store, diagram).is_none(), "kinds without the sketch's know no sketch");
    assert_eq!(crate::kinds::active_kind(shell).map(|k| k.kind()), Some(SKETCH));
    assert!(archforge_shell_api::kinds::active_kind(others, &shell.canvas, shell.session.as_ref()).is_none());
    for (popover, kind) in [(SKETCH_POPOVER, "the sketch"), (OTHER_POPOVER, "the other kind")] {
        shell.canvas.popover = Some(popover);
        assert!(crate::kinds::popover_takes_keys(shell), "{kind}'s popover takes the keys");
    }
    assert_eq!(
        crate::kinds::diagram_icon(shell.kinds, store, diagram),
        &crate::ux::icons::TABLE,
        "the sketch's icon, neither the other kind's nor the shell's for a kind it does not know"
    );
    shell.canvas.popover = Some(SECOND_KINDS);
    assert!(!crate::kinds::popover_takes_keys(shell), "the second sketch is not the shell's");
    assert!(archforge_shell_api::kinds::popover_takes_keys(others, &shell.canvas), "the second sketch's kind walks them");
    shell.canvas.popover = None;
    assert_eq!(shell.canvas.tabs, vec![id]);
    shell.canvas.active = None;
    assert!(crate::kinds::active_kind(shell).is_none(), "the diagram is open in a tab, but no tab is active");
    shell.canvas.active = Some(id);
    shell.session = None;
    assert!(crate::kinds::active_kind(shell).is_none(), "no project open");
}

#[test]
fn a_zoom_made_is_the_kinds_to_follow_once() {
    let mut state = crate::canvas::State::default();
    crate::canvas::zoom_by(&mut state, 1.25, egui::Vec2::ZERO);
    crate::canvas::zoom_by(&mut state, 1.25, egui::Vec2::ZERO);
    assert!((state.zoom_intent - 1.5625).abs() < 1e-6, "two zooms in one frame: {}", state.zoom_intent);
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ..) = sketch_harness();
        h.state_mut().state.theme = theme;
        h.run();
        let before = h.state().canvas.zoom;
        h.event(egui::Event::PointerMoved(rect_of(&h, "workspace.canvas").center()));
        h.event(egui::Event::Zoom(1.25));
        h.step();
        assert!(h.state().canvas.zoom > before, "{theme:?}: the canvas zoomed");
        assert_eq!(h.state().canvas.zoom_intent, 0.0, "{theme:?}: nothing left over for the next frame");
    }
}

struct PackageClicks;

impl archforge_diagram::Notation for PackageClicks {
    fn name(&self) -> &'static str {
        "Sketch"
    }
    fn metamodel(&self) -> u16 {
        archforge_mof::toy::INDEX
    }
    fn kinds(&self) -> &'static [&'static str] {
        archforge_notations::fake::Sketch.kinds()
    }
    fn needs_element(&self, kind: &str) -> bool {
        archforge_notations::fake::Sketch.needs_element(kind)
    }
    fn is_of(&self, kind: &str, class: archforge_mof::ClassId) -> bool {
        archforge_notations::fake::Sketch.is_of(kind, class)
    }
    fn shows(&self, kind: &str, class: archforge_mof::ClassId) -> bool {
        archforge_notations::fake::Sketch.shows(kind, class) || (kind == SKETCH && class == archforge_mof::toy::PACKAGE)
    }
    fn may_show(&self, store: &archforge_mof::Store, diagram: archforge_mof::Obj, element: archforge_mof::Obj) -> bool {
        archforge_notations::fake::Sketch.may_show(store, diagram, element)
    }
    fn connects(&self, kind: &str, class: archforge_mof::ClassId) -> bool {
        archforge_notations::fake::Sketch.connects(kind, class)
    }
    fn ends(&self, store: &archforge_mof::Store, element: archforge_mof::Obj) -> Option<(archforge_mof::Obj, archforge_mof::Obj)> {
        archforge_notations::fake::Sketch.ends(store, element)
    }
    fn card(
        &self,
        store: &archforge_mof::Store,
        element: archforge_mof::Obj,
        diagram: archforge_mof::Obj,
    ) -> Option<archforge_diagram::figure::Card> {
        archforge_notations::fake::Sketch.card(store, element, diagram)
    }
    fn line(&self, store: &archforge_mof::Store, element: archforge_mof::Obj) -> Option<archforge_diagram::figure::Line> {
        archforge_notations::fake::Sketch.line(store, element)
    }
    fn selects_as(&self, store: &archforge_mof::Store, element: archforge_mof::Obj) -> archforge_mof::Obj {
        if store.class_of(element).ok() == Some(archforge_mof::toy::CLASS) && archforge_core::name_of(store, element) == "Order" {
            store.container(element).ok().flatten().map_or(element, |(package, _)| package)
        } else {
            element
        }
    }
}

static PACKAGE_CLICKS: &[&dyn archforge_diagram::Notation] = &[&PackageClicks];

fn package_clicks_sample(theme: ThemeKind) -> (Harness<'static, Shell>, String, archforge_mof::Obj, archforge_mof::Obj, archforge_mof::Obj) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let d = h.state_mut().cx(open_sample).unwrap();
    let (tables, junctions) = NOTATIONS.storage();
    let rows = archforge_mof::rows::snapshot(h.state().session.as_ref().unwrap().doc(), &tables, &junctions).unwrap();
    let next = std::sync::atomic::AtomicU64::new(1 << 40);
    let ids = Box::new(move || {
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&next.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_be_bytes());
        archforge_mof::Uuid::v7(1_761_670_800_000, r)
    });
    let mut st = NOTATIONS.store(ids).unwrap();
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    let view = archforge_diagram::ProjectView::new(PACKAGE_CLICKS);
    let session = archforge_engine::Session::with_view(NOTATIONS.registry().unwrap(), st, 1, archforge_engine::Options::default(), view);
    h.state_mut().session = Some(session);
    crate::canvas::open(h.state_mut(), d);
    h.run();
    let st = h.state().session.as_ref().unwrap().doc();
    let class =
        |name: &str| st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::CLASS) && archforge_core::name_of(st, *o) == name).unwrap();
    let (order, customer) = (class("Order"), class("Customer"));
    let node = st.uuid(archforge_diagram::views_of(st, order).2[0]).unwrap().to_string();
    let package = st.container(order).unwrap().unwrap().0;
    let customer_node = archforge_diagram::views_of(st, customer).2[0];
    (h, node, package, customer, customer_node)
}

fn card(h: &Harness<'static, Shell>, node: &str) -> egui::Pos2 {
    rect_of(h, &format!("workspace.canvas.node.{node}")).center()
}

fn card_ringed(h: &Harness<'static, Shell>, theme: ThemeKind, card: egui::Rect) -> bool {
    let accent = crate::ux::palette(theme == ThemeKind::Dark).accent;
    rect_shapes(h).iter().any(|(r, _, stroke)| *stroke == egui::Color32::from(accent) && r.contains(card.center()) && r.width() >= card.width() - 4.0)
}

#[test]
fn every_way_of_selecting_a_node_asks_its_notation_what_it_selects() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, node, package, customer, customer_node) = package_clicks_sample(theme);
        (h.state_mut().kinds, h.state_mut().notation_uis) = (SKETCH_KINDS, SKETCH_UIS);
        let clear = |h: &mut Harness<'static, Shell>| {
            h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
            h.state_mut().canvas.tool = crate::canvas::Tool::Select;
            h.run();
        };
        let at = card(&h, &node);
        assert!(!card_ringed(&h, theme, rect_of(&h, &format!("workspace.canvas.node.{node}"))), "{theme:?}: nothing selected yet");
        click(&mut h, at);
        assert_eq!(selection(&h), vec![package], "{theme:?}: a click with Select");
        h.run();
        assert!(card_ringed(&h, theme, rect_of(&h, &format!("workspace.canvas.node.{node}"))), "{theme:?}: the card draws selected with its package");
        let order_node = h.state().session.as_ref().unwrap().doc().by_uuid(archforge_mof::Uuid::parse(&node).unwrap()).unwrap();
        let bounds =
            |h: &Harness<'static, Shell>, n: archforge_mof::Obj| archforge_diagram::grid::bounds_of(h.state().session.as_ref().unwrap().doc(), n);
        let before = bounds(&h, order_node);
        let corner = rect_of(&h, &format!("workspace.canvas.node.{node}")).expand(4.0).right_bottom();
        drag(&mut h, corner, corner + egui::vec2(40.0, 30.0));
        assert!(bounds(&h, order_node).width > before.width, "{theme:?}: resized by its handle");
        let customer_id = h.state().session.as_ref().unwrap().doc().uuid(customer).unwrap().to_string();
        let package_id = h.state().session.as_ref().unwrap().doc().uuid(package).unwrap().to_string();
        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [package_id, customer_id] })).unwrap();
        h.run();
        let was = bounds(&h, order_node);
        let customer_card = h.state().session.as_ref().unwrap().doc().uuid(customer_node).unwrap().to_string();
        let at = card(&h, &customer_card);
        drag(&mut h, at, at + egui::vec2(30.0, 20.0));
        assert!(bounds(&h, order_node).x > was.x, "{theme:?}: Order moves with Customer");
        assert_eq!(selection(&h), vec![package, customer], "{theme:?}: the selection kept");
        clear(&mut h);
        let at = card(&h, &node);
        drag(&mut h, at, at + egui::vec2(20.0, 10.0));
        assert_eq!(selection(&h), vec![package], "{theme:?}: a drag that moves the card");
        clear(&mut h);
        let d = h.state().session.as_ref().unwrap().doc().by_uuid(h.state().canvas.active.unwrap()).unwrap();
        crate::editing::select_all(h.state_mut(), d);
        let order = h.state().session.as_ref().unwrap().doc().get(order_node, archforge_diagram::node::ELEMENT).unwrap().as_ref().unwrap();
        assert!(selection(&h).contains(&package), "{theme:?}: Select all takes the package");
        assert!(!selection(&h).contains(&order), "{theme:?}: and not Order");
        clear(&mut h);
        let r = rect_of(&h, &format!("workspace.canvas.node.{node}"));
        drag(&mut h, r.left_top() - egui::vec2(20.0, 20.0), r.center());
        assert_eq!(selection(&h), vec![package], "{theme:?}: a marquee over the card");
        for tool in
            [crate::canvas::Tool::Note, crate::canvas::Tool::Link, crate::canvas::Tool::Place("class"), crate::canvas::Tool::Connect("inherit")]
        {
            clear(&mut h);
            h.state_mut().canvas.tool = tool;
            let at = card(&h, &node);
            click(&mut h, at);
            assert_eq!(selection(&h), vec![package], "{theme:?}: a click with {tool:?}");
        }
        clear(&mut h);
        let (d_id, package_id) = {
            let st = h.state().session.as_ref().unwrap().doc();
            (h.state().canvas.active.unwrap().to_string(), st.uuid(package).unwrap().to_string())
        };
        let placed = h
            .state_mut()
            .session
            .as_mut()
            .unwrap()
            .execute("diagram.place", &serde_json::json!({ "diagram": d_id, "element": package_id, "x": 1400, "y": 700 }))
            .unwrap();
        let package_node =
            h.state().session.as_ref().unwrap().doc().by_uuid(archforge_mof::Uuid::parse(placed.value["id"].as_str().unwrap()).unwrap()).unwrap();
        h.run();
        let (order_was, package_was) = (bounds(&h, order_node), bounds(&h, package_node));
        let at = card(&h, &node);
        drag(&mut h, at, at + egui::vec2(30.0, 20.0));
        assert_eq!(selection(&h), vec![package], "{theme:?}: the drag selects the package");
        assert!(bounds(&h, order_node).x > order_was.x, "{theme:?}: Order moves");
        assert!(bounds(&h, package_node).x > package_was.x, "{theme:?}: and the package's card with it, on the first drag");
        clear(&mut h);
        let (order_was, package_was) = (bounds(&h, order_node), bounds(&h, package_node));
        let package_card = h.state().session.as_ref().unwrap().doc().uuid(package_node).unwrap().to_string();
        let canvas = rect_of(&h, "workspace.canvas");
        let (zoom, pan) = (h.state().canvas.zoom, h.state().canvas.pan);
        let centre = egui::pos2((package_was.x + package_was.width / 2.0) as f32, (package_was.y + package_was.height / 2.0) as f32);
        h.state_mut().canvas.pan = canvas.center() - canvas.min - centre.to_vec2() * zoom;
        h.run();
        let at = card(&h, &package_card);
        drag(&mut h, at, at + egui::vec2(30.0, 20.0));
        assert_eq!(selection(&h), vec![package], "{theme:?}: the drag on the package's card selects it");
        assert!(bounds(&h, package_node).x > package_was.x, "{theme:?}: the package's card moves");
        assert!(bounds(&h, order_node).x > order_was.x, "{theme:?}: and Order's with it, on the first drag");
        h.state_mut().canvas.pan = pan;
        clear(&mut h);
        let package_was = bounds(&h, package_node);
        let customer_card = h.state().session.as_ref().unwrap().doc().uuid(customer_node).unwrap().to_string();
        let at = card(&h, &customer_card);
        drag(&mut h, at, at + egui::vec2(30.0, 20.0));
        assert_eq!(bounds(&h, package_node).x, package_was.x, "{theme:?}: Customer's drag leaves the package's card");
    }
}

#[test]
fn what_lies_on_top_at_a_point_is_what_was_drawn_last_there() {
    use crate::canvas::{CardLabel, CardPart, OnTop, on_top};
    use archforge_diagram::grid::Shape;
    let id = |n: u8| archforge_mof::Uuid::parse(&format!("019a2bc3-2280-7000-8000-0000000000{n:02x}")).unwrap();
    let (a, b) = (id(1), id(2));
    let r = |x: f32, y: f32, w: f32, h: f32| egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
    let cards = [(a, Some(r(0.0, 0.0, 200.0, 100.0))), (b, Some(r(100.0, 0.0, 200.0, 100.0)))];
    let parts = [CardPart { rect: r(10.0, 10.0, 180.0, 20.0), shape: Shape::Box, node: a, hover: Some("part".into()) }];
    let label =
        |rect: egui::Rect, words: &str| CardLabel { rect, node: a, id: format!("a.{words}"), shown: words.into(), whole: words.into(), hovers: true };
    let labels = [label(r(10.0, 20.0, 180.0, 60.0), "label"), label(r(60.0, 60.0, 30.0, 15.0), "later")];
    let top = |x: f32, y: f32| on_top(egui::pos2(x, y), &cards, &parts, &labels);
    assert_eq!(top(5.0, 5.0), Some(OnTop::Card), "a alone");
    assert_eq!(top(50.0, 15.0), Some(OnTop::Part(&parts[0])), "a's part over a");
    assert_eq!(top(50.0, 25.0), Some(OnTop::Label(&labels[0])), "a's label over a's part");
    assert_eq!(top(50.0, 70.0), Some(OnTop::Label(&labels[0])), "a's label over a");
    assert_eq!(top(70.0, 70.0), Some(OnTop::Label(&labels[1])), "of a's two labels, the one drawn later");
    assert_eq!(top(150.0, 15.0), Some(OnTop::Card), "b over a's part");
    assert_eq!(top(150.0, 50.0), Some(OnTop::Card), "b over a's label");
    assert_eq!(top(350.0, 50.0), None, "nothing");
    let figure = CardPart { rect: r(150.0, 10.0, 60.0, 20.0), shape: Shape::Box, node: b, hover: None };
    let (cards, parts) = ([cards[0], (b, None)], [parts[0].clone(), figure]);
    let labels = [CardLabel { node: b, ..label(r(100.0, 0.0, 200.0, 100.0), "around") }];
    let top = |x: f32, y: f32| on_top(egui::pos2(x, y), &cards, &parts, &labels);
    assert_eq!(top(120.0, 15.0), Some(OnTop::Part(&parts[0])), "a's part through b's empty room");
    assert_eq!(top(160.0, 15.0), Some(OnTop::Part(&parts[1])), "b's own part");
    assert_eq!(top(150.0, 50.0), Some(OnTop::Card), "a through b's empty room");
    assert_eq!(top(250.0, 50.0), None, "b's empty room");
    let oval = [CardPart { rect: r(100.0, 0.0, 200.0, 100.0), shape: Shape::Ellipse, node: b, hover: None }];
    let top = |x: f32, y: f32| on_top(egui::pos2(x, y), &cards, &oval, &[]);
    assert_eq!(top(105.0, 50.0), Some(OnTop::Part(&oval[0])), "b's curve over a");
    assert_eq!(top(105.0, 5.0), Some(OnTop::Card), "a beside b's curve");
    assert_eq!(top(295.0, 95.0), None, "nothing beside b's curve");
}
