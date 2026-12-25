//! Archforge: the desktop application over the shell, as a library its binary (`main.rs`) starts
//! with [`start`] and the screenshot tool (`offscreen`, the `snapshot` example) builds its screens
//! with.
//!
//! Start-up order: arguments (an unknown option exits 2 before any I/O), `--version` (prints
//! without logging), the logger, the panic hook, the settings directory, preferences, then the
//! window, retried with the fallback graphics choice when the first one cannot start.

#[cfg(test)]
mod acceptance;
mod agents;
mod app_dirs;
mod app_icon;
mod build_info;
#[cfg(test)]
mod catalogues;
mod chats;
mod fonts;
mod graphics;
mod logging;
#[cfg(target_os = "macos")]
mod macos_menu;
#[cfg(target_os = "macos")]
mod macos_window;
#[cfg(any(test, feature = "snapshot"))]
pub mod offscreen;
mod prefs;
mod projects;
mod services;
#[cfg(test)]
mod test_host;
#[cfg(test)]
mod winres;

pub use projects::same_model;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use archforge_er_ui::ER;
use archforge_shell_api::screens::ScreensRegistry;
use archforge_ui_egui::Shell;
use archforge_uml_ui::UML;

/// The notations' screens parts the app registers at start-up (ADR 0003, "Two registries"), in
/// the order the shell lists them: ER's, then UML's. Every shell the app makes is given them. A
/// test holds them in step with the model registry (`archforge_notations::NOTATIONS`): one part
/// for each notation there, of its metamodel and with its diagram kinds.
static SCREENS: ScreensRegistry = ScreensRegistry::new(&[ER, UML]);

const USAGE: &str = "usage: archforge [--version | --help | --control <port>]
  --control <port>  turn agent access on for this start: archforge-cli mcp --bridge <port> drives this window";

#[derive(Debug, Default)]
struct Args {
    version: bool,
    help: bool,
    /// The loopback port of the control channel, when agent access is on for this start.
    control: Option<u16>,
}

/// Reads the arguments after the program's name: `--version` (`-V`), `--help` (`-h`) and
/// `--control <port>`; anything else, or a port outside 1 to 65535, is refused in words that name it.
fn parse_args(mut it: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut a = Args::default();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--version" | "-V" => a.version = true,
            "--help" | "-h" => a.help = true,
            "--control" => {
                let port = it.next().ok_or("--control needs a port")?;
                a.control = Some(port.parse::<u16>().ok().filter(|p| *p > 0).ok_or_else(|| format!("{port:?} is not a port (1 to 65535)"))?);
            }
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    Ok(a)
}

/// The frame host: forwards per-frame logic, drawing and exit to the shell.
struct DesktopApp {
    shell: Shell,
    marker: PathBuf,
    settings: PathBuf,
    /// The projects the shell creates: their servers stop on exit.
    projects: std::sync::Arc<projects::Projects>,
    /// AI Agents and Chat: its conversations, programs and agent access end on exit.
    agents: std::sync::Arc<agents::Agents>,
    /// The control channel while agent access is on; dropping it removes its token file.
    _control: Option<archforge_control::Server>,
    /// The preferences as last saved, and when the next save may run, so a change is saved a
    /// moment after it is made (Home's recent list survives a crash), not on every frame of a drag.
    saved: prefs::Prefs,
    next_save: std::time::Instant,
    #[cfg(target_os = "macos")]
    menu: Option<macos_menu::NativeMenu>,
    /// The folder pickers the shell asks for: shown at the end of a frame, answered on a later one.
    pickers: services::Pickers,
}

/// The least time between two saves of changed preferences, and after a save that failed.
const PREFS_SETTLE: std::time::Duration = std::time::Duration::from_secs(1);
const PREFS_RETRY: std::time::Duration = std::time::Duration::from_secs(30);

impl eframe::App for DesktopApp {
    /// Once a frame: the folder pickers' answers, the native menu's chosen items, the shell's logic,
    /// the folder pickers asked for while the window is hidden, the housekeeping of the running
    /// app, then a quit the shell confirmed, through the platform.
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Before the shell's logic, which takes a pick's answer in this frame.
        self.pickers.answer();
        #[cfg(target_os = "macos")]
        if let Some(menu) = &mut self.menu {
            menu.frame(&mut self.shell);
        }
        self.shell.logic(ctx);
        // A hidden window runs this and no drawing: a pick asked from the menu bar shows here.
        self.pickers.show_if_hidden(ctx, Some(frame));
        if self.shell.frames == graphics::HEALTHY_AFTER_FRAMES {
            graphics::healthy(&self.marker);
        }
        // Changed preferences are saved once the change settles and no pointer is held (a drag
        // saves when it ends); the state is compared in place, copied only to save.
        if self.shell.state != self.saved.ui {
            let held = ctx.input(|i| i.pointer.any_down());
            let wait = self.next_save.saturating_duration_since(std::time::Instant::now());
            if held || !wait.is_zero() {
                ctx.request_repaint_after(wait.max(PREFS_SETTLE));
            } else {
                let now = prefs::capture(&self.shell);
                match prefs::save(&self.settings, &now) {
                    Ok(()) => {
                        self.saved = now;
                        self.next_save = std::time::Instant::now() + PREFS_SETTLE;
                    }
                    Err(e) => {
                        log::error!("the preferences could not be saved: {e}; trying again in {} seconds", PREFS_RETRY.as_secs());
                        self.next_save = std::time::Instant::now() + PREFS_RETRY;
                    }
                }
            }
        }
        quit_through_the_platform(ctx, self.shell.quit_confirmed(), craft_quit::quit);
    }

    /// Draws the shell, then shows the folder pickers it asked for, with the window as their parent:
    /// last in the frame, never inside its handling.
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.shell.ui(ui);
        self.pickers.show(Some(frame));
    }

    /// Before the window closes, or on macOS as the app terminates: the shell's own last steps, the
    /// preferences saved, Chat's programs and the projects' servers shut down, and the person's
    /// agent access closed.
    fn on_exit(&mut self) {
        self.shell.before_exit();
        if let Err(e) = prefs::save(&self.settings, &prefs::capture(&self.shell)) {
            log::error!("the preferences could not be saved: {e}");
        }
        // Chat's programs and agent access first, then the projects' servers.
        self.agents.shutdown();
        self.projects.shutdown();
        // The person's own access closes with the window: its token is revoked and its file removed.
        self._control = None;
    }
}

/// Ends a quit the shell confirmed through the platform, on the close request its `Close` brings:
/// on macOS closing the window crashes a Touch Bar Mac, so `quit` (`craft_quit::quit`) asks AppKit
/// to terminate and the window holds the close until the process ends; eframe runs `on_exit` as
/// AppKit terminates. Elsewhere `quit` returns `false` and the window closes. Last in the frame,
/// after everything that can confirm the quit in it.
fn quit_through_the_platform(ctx: &egui::Context, confirmed: bool, quit: impl FnOnce() -> bool) {
    if confirmed && ctx.input(|i| i.viewport().close_requested()) && quit() {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
    }
}

/// Installs the process-wide panic hook: message and location go to the logger, and nothing on
/// this path can panic or abort, even with a closed standard-error stream.
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let location = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_else(|| "unknown location".to_string());
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "a panic without a message".to_string());
        log::error!("panic at {location}: {message}");
    }));
}

/// Seeds the engine's undo-history numbers once, before any project opens, from the standard
/// library's per-process random keys over the clock and the process id, so a revision read from an
/// earlier run never matches a session of this one (AR-574).
fn seed_histories() {
    use std::hash::{BuildHasher, RandomState};
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
    archforge_engine::seed_histories(RandomState::new().hash_one((nanos, std::process::id())));
}

/// Starts the application: the undo-history numbering is seeded first, then the window runs, and
/// gives its exit code, which the binary ends the process with.
pub fn start() -> i32 {
    seed_histories();
    run()
}

/// Runs the application from its arguments to the window's end, in the start-up order the module
/// gives, and gives the exit code: 0, 2 for a usage error, 1 when no graphics choice opens the window.
fn run() -> i32 {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            let _ = writeln_stderr(&format!("archforge: {e}\n{USAGE}"));
            return 2;
        }
    };
    if args.version {
        println!("{}", build_info::version_line());
        return 0;
    }
    if args.help {
        println!("{USAGE}");
        return 0;
    }
    logging::init();
    install_panic_hook();
    let dirs = app_dirs::AppDirs::discover();
    logging::set_dir(&dirs.logs());
    log::info!("{}", build_info::version_line());

    // One queue of control requests for the window, from the person's own access and Chat's.
    let (window, requests) = agents::Window::new();
    // The person's agent access: the port is opened before the window, so a port in use exits 3 at
    // once.
    let server = match args.control.map(|port| agents::start_control(port, &dirs.settings, &window)) {
        None => None,
        Some(Ok(started)) => Some(started),
        Some(Err(e)) => {
            log::error!("agent access could not be turned on: {e}");
            let _ = writeln_stderr(&format!("archforge: agent access could not be turned on: {e}"));
            return 3;
        }
    };
    let server = Rc::new(RefCell::new(server));
    let requests = Rc::new(RefCell::new(Some(requests)));
    let (stored, warning) = prefs::load(&dirs.settings);
    if let Some(w) = warning {
        log::warn!("{w}");
    }
    let start = Rc::new(RefCell::new(Some(stored)));
    let marker = dirs.gpu_marker();
    let mut last_error = String::new();
    for choice in graphics::plan(&marker) {
        graphics::begin(&marker, choice);
        let mut options = native_options();
        graphics::configure(&mut options, choice);
        let (cell, marker, settings) = (start.clone(), marker.clone(), dirs.settings.clone());
        let (server, requests, window) = (server.clone(), requests.clone(), window.clone());
        let result = eframe::run_native(
            "Archforge",
            options,
            Box::new(move |cc| {
                let stored = cell.borrow_mut().take().ok_or("the application was already started")?;
                let projects = std::sync::Arc::new(projects::Projects::new(&settings, build_info::version_line()));
                // What a crashed or killed Archforge left running stops, on a thread of its own.
                let _ = projects.stop_orphans();
                let agents = std::sync::Arc::new(agents::Agents::new(&settings, window.clone()));
                let ctx = cc.egui_ctx.clone();
                let pickers = services::Pickers::new(craft_dialogs::Wake::new(move || ctx.request_repaint()));
                let mut shell =
                    Shell::new(services::native(projects.clone(), agents.clone(), pickers.asks()), &archforge_notations::NOTATIONS, &SCREENS);
                prefs::apply(&stored, &mut shell);
                if let Some(rx) = requests.borrow_mut().take() {
                    shell.attach_control(rx, window.generation());
                }
                shell.set_own_agent_access(server.borrow().is_some());
                window.attach(cc.egui_ctx.clone());
                choose_menu_bar(&mut shell);
                #[cfg(target_os = "macos")]
                let menu = native_menu(&mut shell, &cc.egui_ctx);
                let saved = prefs::capture(&shell);
                Ok(Box::new(DesktopApp {
                    shell,
                    marker,
                    settings,
                    projects,
                    agents,
                    _control: server.borrow_mut().take(),
                    saved,
                    next_save: std::time::Instant::now() + PREFS_SETTLE,
                    #[cfg(target_os = "macos")]
                    menu,
                    pickers,
                }))
            }),
        );
        match result {
            Ok(()) => return 0,
            Err(e) => {
                last_error = e.to_string();
                log::error!("the window could not be opened with the {choice:?} graphics choice: {e}");
                if start.borrow().is_none() {
                    // The application had started; this is not a start-up failure to retry.
                    break;
                }
            }
        }
    }
    log::error!("no graphics choice could open the window: {last_error}");
    1
}

/// The window's options: its title, app id, sizes and icon, the platform's style, and the
/// installed fonts the app reads itself, never eframe's system-font scanner.
fn native_options() -> eframe::NativeOptions {
    let viewport = egui::ViewportBuilder::default()
        .with_title("Archforge")
        .with_app_id("archforge")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([640.0, 400.0])
        .with_icon(app_icon::icon());
    #[cfg(target_os = "macos")]
    let viewport = macos_window::style(viewport);
    // The installed fonts come from fonts.rs, read and checked by the app, never mapped; eframe's
    // own system-font scanner stays off whatever its features.
    eframe::NativeOptions { viewport, system_font_fallback: false, ..Default::default() }
}

/// Tells the shell to draw its own menu bar everywhere but macOS, whose menu is the system's.
fn choose_menu_bar(shell: &mut Shell) {
    shell.in_window_menu = !cfg!(target_os = "macos");
}

/// Reserves the title strip and builds the macOS menu bar, whose items wake the window through
/// `ctx`; `None`, with a warning in the log, when it cannot be built.
#[cfg(target_os = "macos")]
fn native_menu(shell: &mut Shell, ctx: &egui::Context) -> Option<macos_menu::NativeMenu> {
    shell.top_inset = macos_window::TITLE_BAR_INSET;
    match macos_menu::build(shell, ctx.clone()) {
        Ok(menu) => Some(menu),
        Err(e) => {
            log::warn!("the native menu bar could not be built: {e}");
            None
        }
    }
}

/// Writes `text` and a line end to standard error, giving the error rather than panicking when it
/// is closed.
fn writeln_stderr(text: &str) -> std::io::Result<()> {
    use std::io::Write;
    writeln!(std::io::stderr(), "{text}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use archforge_diagram::Notation;
    use archforge_shell_api::screens::ScreensPart;

    /// The arguments `list`, as the app reads them.
    fn args(list: &[&str]) -> Result<Args, String> {
        parse_args(list.iter().map(|s| s.to_string()))
    }

    /// The app registers ER's screens part, then UML's: the shell lists ER's notation and kind
    /// first, then UML's, the structure diagram before the use case diagram.
    #[test]
    fn the_app_registers_ers_screens_part_then_umls() {
        let metamodels: Vec<u16> = SCREENS.notation_uis().iter().map(|ui| ui.metamodel()).collect();
        assert_eq!(metamodels, [archforge_er::INDEX, archforge_uml::INDEX]);
        let kinds: Vec<&str> = SCREENS.kinds().iter().map(|kind| kind.kind()).collect();
        assert_eq!(kinds, [archforge_er::DIAGRAM_KIND, archforge_uml::STRUCTURE_DIAGRAM, archforge_uml::USE_CASE_DIAGRAM]);
    }

    /// Where the model registry's `notations` and the screens registry's `parts` disagree (ADR
    /// 0003, "Two registries"; ADR 0004, rule 4), in English, one line each; none when they hold
    /// the same notations. Each notation needs exactly one part of its metamodel, whose kinds are
    /// the notation's diagram kinds, each once; each part needs exactly one notation of its
    /// metamodel. Both sides are told apart by what they answer (`metamodel`, `kinds`, `kind`),
    /// never by address: the notations' types hold no data, so two of them may share one.
    fn registry_differences(notations: &[&dyn Notation], parts: &[&ScreensPart]) -> Vec<String> {
        let mut differences = Vec::new();
        for notation in notations {
            let (name, metamodel) = (notation.name(), notation.metamodel());
            let theirs: Vec<&&ScreensPart> = parts.iter().filter(|part| part.ui.metamodel() == metamodel).collect();
            let [part] = theirs.as_slice() else {
                differences.push(format!("{name} (metamodel {metamodel}) has {} screens parts, not one", theirs.len()));
                continue;
            };
            let mut model = notation.kinds().to_vec();
            model.sort_unstable();
            let mut screens: Vec<&str> = part.kinds.iter().map(|kind| kind.kind()).collect();
            screens.sort_unstable();
            if model != screens {
                differences.push(format!("{name}'s diagram kinds are {model:?}, its screens part's {screens:?}"));
            }
        }
        for part in parts {
            let metamodel = part.ui.metamodel();
            let count = notations.iter().filter(|notation| notation.metamodel() == metamodel).count();
            if count != 1 {
                differences.push(format!("the screens part of metamodel {metamodel} has {count} notations, not one"));
            }
        }
        differences
    }

    /// The app's screens registry holds the model registry's notations, no more and no fewer: one
    /// screens part for each notation of `archforge_notations::NOTATIONS`, of its metamodel and
    /// with its diagram kinds (ADR 0003, ADR 0004 rule 4).
    #[test]
    fn the_model_and_screens_registries_hold_the_same_notations() {
        let parts: Vec<&ScreensPart> = SCREENS.parts().iter().collect();
        assert!(!archforge_notations::NOTATIONS.notations().is_empty(), "the model registry lists no notation");
        assert_eq!(registry_differences(archforge_notations::NOTATIONS.notations(), &parts), Vec::<String>::new());
    }

    /// A notation in one registry and not the other, twice in one, or with a diagram kind its
    /// screens part lacks is a difference: each copy of the two registries below differs from the
    /// app's by one such change, and the comparison names it.
    #[test]
    fn a_notation_or_kind_in_one_registry_and_not_the_other_is_a_difference() {
        let notations = archforge_notations::NOTATIONS.notations();
        let parts: Vec<&ScreensPart> = SCREENS.parts().iter().collect();
        let last = notations[notations.len() - 1];
        let (name, metamodel) = (last.name(), last.metamodel());
        let lacking = |count: usize| format!("{name} (metamodel {metamodel}) has {count} screens parts, not one");

        let own = parts.iter().copied().find(|p| p.ui.metamodel() == metamodel).expect("the last notation's part");
        let others: Vec<&ScreensPart> = parts.iter().copied().filter(|p| p.ui.metamodel() != metamodel).collect();

        assert_eq!(registry_differences(notations, &others), [lacking(0)]);

        let doubled: Vec<&ScreensPart> = parts.iter().copied().chain([own]).collect();
        assert_eq!(registry_differences(notations, &doubled), [lacking(2)]);

        assert_eq!(
            registry_differences(&notations[..notations.len() - 1], &parts),
            [format!("the screens part of metamodel {metamodel} has 0 notations, not one")]
        );

        let doubled_notation = [notations, &[last]].concat();
        assert_eq!(registry_differences(&doubled_notation, &parts), [format!("the screens part of metamodel {metamodel} has 2 notations, not one")]);

        let mut kinds = last.kinds().to_vec();
        kinds.sort_unstable();
        assert!(!kinds.is_empty(), "{name} declares no diagram kind");
        let without_kinds = ScreensPart { ui: own.ui, kinds: &[] };
        let fewer_kinds: Vec<&ScreensPart> = others.iter().copied().chain([&without_kinds]).collect();
        assert_eq!(registry_differences(notations, &fewer_kinds), [format!("{name}'s diagram kinds are {kinds:?}, its screens part's []")]);
    }

    /// The window draws its own menu bar only where the system has none.
    #[test]
    fn the_in_window_menu_bar_is_drawn_only_without_a_native_one() {
        let mut shell = Shell::new(archforge_ui_egui::Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
        choose_menu_bar(&mut shell);
        assert_eq!(shell.in_window_menu, !cfg!(target_os = "macos"));
    }

    /// The window's options leave eframe's system-font scanner off.
    #[test]
    fn the_window_never_installs_the_system_font_scanner() {
        assert!(!native_options().system_font_fallback, "installed fonts come from fonts.rs, never mapped");
    }

    /// The window hands the folder pickers' answers to the shell before its logic, which takes
    /// them, and shows the picks the shell asked for after it has drawn, at the frame's end, or
    /// after its logic while the window is hidden and nothing is drawn. The other way round, a pick
    /// asked or answered waits for a frame nothing asks for.
    #[test]
    fn the_window_answers_picks_before_the_shells_logic_and_shows_them_after_its_drawing() {
        let source = include_str!("lib.rs");
        let window = source.split("impl eframe::App for DesktopApp").nth(1).and_then(|s| s.split("fn on_exit").next()).unwrap_or_default();
        let at = |line: &str| window.find(line).unwrap_or_else(|| panic!("`{line}` is not in the window's frame"));
        assert!(at("self.pickers.answer();") < at("self.shell.logic(ctx);"), "answers after the shell's logic");
        assert!(
            at("self.shell.logic(ctx);") < at("self.pickers.show_if_hidden(ctx, Some(frame));"),
            "a hidden window's picks shown before the shell asks"
        );
        assert!(at("self.shell.ui(ui);") < at("self.pickers.show(Some(frame));"), "picks shown before the shell has drawn");
    }

    /// A quit the shell confirmed goes through the platform as the window's last step in a frame,
    /// after everything that can confirm it in that frame; and the shell never reaches the
    /// platform's quit: craft-quit is not among its dependencies, so it can only ask for a close.
    #[test]
    fn the_window_quits_through_the_platform_last_in_its_frame_and_the_shell_never_does() {
        let source = include_str!("lib.rs");
        let logic = source
            .split("impl eframe::App for DesktopApp")
            .nth(1)
            .and_then(|s| s.split("fn logic(").nth(1))
            .and_then(|s| s.split("\n    }\n").next())
            .unwrap_or_default();
        let last = logic.lines().map(str::trim).rfind(|l| !l.is_empty() && !l.starts_with("//"));
        assert_eq!(last, Some("quit_through_the_platform(ctx, self.shell.quit_confirmed(), craft_quit::quit);"));
        let shell = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/ui-egui/Cargo.toml")).unwrap();
        assert!(!shell.contains("craft-quit"), "only the window quits through the platform");
    }

    /// Quit with nothing unsaved: the shell confirms it and asks the window to close, and on the
    /// next frame, with the close request that brings, the quit goes to the platform once. Where the
    /// platform takes it (macOS), the window holds the close and stays open until the process ends;
    /// where it does not, nothing holds the close and the window closes. A close request with no
    /// quit confirmed never reaches the platform.
    #[test]
    fn a_confirmed_quit_closes_the_window_through_the_platform_on_the_next_frame() {
        // A frame's input after the window was asked to close, as eframe gives it after a `Close`.
        let closing = || {
            let mut input = egui::RawInput::default();
            input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
            input
        };
        for takes_it in [true, false] {
            let mut shell = Shell::new(archforge_ui_egui::Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
            let ctx = egui::Context::default();
            let asked = std::cell::Cell::new(0);
            // One frame of the window's logic, the shell's then the platform's quit: the root's commands.
            let frame = |shell: &mut Shell, input: egui::RawInput| {
                let mut output = ctx.run_ui(input, |ui| {
                    shell.logic(ui.ctx());
                    quit_through_the_platform(ui.ctx(), shell.quit_confirmed(), || {
                        asked.set(asked.get() + 1);
                        takes_it
                    });
                });
                output.textures_delta.clear();
                output.viewport_output.remove(&egui::ViewportId::ROOT).map(|v| v.commands).unwrap_or_default()
            };
            shell.request_quit();
            let first = frame(&mut shell, egui::RawInput::default());
            assert!(first.contains(&egui::ViewportCommand::Close) && asked.get() == 0, "{first:?}");
            let next = frame(&mut shell, closing());
            assert_eq!((next.contains(&egui::ViewportCommand::CancelClose), asked.get()), (takes_it, 1), "{next:?}");
        }
        let mut output = egui::Context::default()
            .run_ui(closing(), |ui| quit_through_the_platform(ui.ctx(), false, || panic!("a quit not confirmed reached the platform")));
        output.textures_delta.clear();
    }

    /// The agent's way into a shell with an open project: each tool call answered at once by the
    /// shell's control methods, as the running window answers them.
    struct Direct(std::cell::RefCell<Shell>);

    impl archforge_mcp::Backend for Direct {
        /// Answers `method` with `params` at once through the shell's control methods.
        fn call(&self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, archforge_control::CallError> {
            archforge_ui_egui::control::answer(&mut self.0.borrow_mut(), method, &params).map_err(archforge_control::CallError::Refused)
        }
    }

    /// An agent builds a small ER diagram through the MCP tools, and undo takes it apart again.
    #[test]
    fn an_agent_builds_a_small_er_diagram_through_the_tools_and_undo_takes_it_apart() {
        use serde_json::{Value, json};
        let mut n: u128 = 0;
        let ids = Box::new(move || {
            n += 1;
            archforge_mof::Uuid(n.to_le_bytes())
        });
        let session = archforge_notations::NOTATIONS.new_project_session("Shop", ids).unwrap();
        let infos: Vec<Value> = session.registry().infos(&session.facts()).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect();
        let catalog = archforge_mcp::Catalog::new(&infos, false);
        let mut shell = Shell::new(archforge_ui_egui::Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
        shell.session = Some(session);
        let agent = Direct(std::cell::RefCell::new(shell));
        let revision = || agent.0.borrow().session.as_ref().unwrap().revision();
        // One tool call; gives the command's result, or the refusal as an error.
        let tool = |name: &str, args: Value| -> Result<Value, String> {
            let reply = archforge_mcp::handle(
                json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string().as_bytes(),
                &agent,
                &catalog,
            )
            .unwrap();
            let text = reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string();
            if reply["result"]["isError"] == true { Err(text) } else { Ok(serde_json::from_str::<Value>(&text).unwrap()["result"].clone()) }
        };
        let id = |v: Result<Value, String>| v.unwrap()["id"].as_str().unwrap().to_string();
        let schema = id(tool("er_schema_add", json!({ "name": "shop" })));
        let customer = id(tool("er_entity_add", json!({ "schema": schema, "name": "Customer" })));
        tool("er_attribute_add", json!({ "entity": customer, "name": "customer_id", "type": "BIGINT", "primary_key": true })).unwrap();
        let order = id(tool("er_entity_add", json!({ "schema": schema, "name": "Order" })));
        tool("er_attribute_add", json!({ "entity": order, "name": "order_id", "type": "BIGINT", "primary_key": true })).unwrap();
        let places = id(tool("er_relationship_add", json!({ "from": customer, "to": order, "name": "places", "create_foreign_key": true })));
        let diagram = id(tool("diagram_add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "Shop" })));
        let c = id(tool("diagram_place", json!({ "diagram": diagram, "element": customer, "x": 100, "y": 100, "width": 240, "height": 166 })));
        let o = id(tool("diagram_place", json!({ "diagram": diagram, "element": order, "x": 500, "y": 100, "width": 240, "height": 166 })));
        tool("diagram_connect", json!({ "diagram": diagram, "element": places, "source": c, "target": o })).unwrap();
        let changes = 10;
        // What the window draws: two tables on the diagram, the foreign key column in Order.
        let listed = tool("er_entity_list", json!({ "schema": schema })).unwrap();
        assert_eq!(listed.as_array().unwrap().len(), 2, "{listed}");
        let shown = tool("diagram_get", json!({ "diagram": diagram })).unwrap().to_string();
        assert!(shown.contains(&customer) && shown.contains(&order) && shown.contains(&places), "{shown}");
        // Refused calls change nothing.
        let before = revision();
        assert!(tool("er_entity_add", json!({ "schema": "not-an-id", "name": "X" })).is_err());
        assert!(tool("er_entity_add", json!({ "schema": schema, "name": "X", "colour": "red" })).unwrap_err().contains("colour"));
        let taken = tool("er_attribute_add", json!({ "entity": customer, "name": "customer_id" })).unwrap_err();
        assert!(taken.contains("customer_id") && taken.to_lowercase().contains("already"), "a name already taken: {taken}");
        assert_eq!(revision(), before, "refused calls leave the model as it was");
        // Undo takes it apart, one step per change, down to the empty project.
        for step in 0..changes {
            tool("undo", json!({})).unwrap_or_else(|e| panic!("undo {step}: {e}"));
        }
        assert!(tool("undo", json!({})).is_err(), "nothing more to undo");
        let left = tool("er_schema_list", json!({})).unwrap();
        assert_eq!(left, json!([]), "the project is empty again");
    }

    /// The control channel's save is refused while no project is open, and refused with a key it
    /// does not take.
    #[test]
    fn save_needs_an_open_project() {
        let mut shell = Shell::new(archforge_ui_egui::Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
        let refused = archforge_ui_egui::control::answer(&mut shell, "app.save", &serde_json::json!({})).unwrap_err();
        assert!(refused.contains("no project is open"), "{refused}");
        assert!(archforge_ui_egui::control::answer(&mut shell, "app.save", &serde_json::json!({ "path": "x" })).is_err(), "it takes no such key");
    }

    /// An agent reads a package's effective contents through the MCP tools and the control channel
    /// (398-K2): asked for, then ready on UML's worker; its members a page at a time, at the method
    /// list's default size with no cursor, each giving the id its attribute was added with; a
    /// member's sources by its handle; and a page past 100 refused before UML is asked.
    #[test]
    fn an_agent_pages_a_packages_effective_contents_through_the_tools() {
        use serde_json::{Value, json};
        let mut n: u128 = 0;
        let ids = Box::new(move || {
            n += 1;
            archforge_mof::Uuid(n.to_le_bytes())
        });
        let session = archforge_notations::NOTATIONS.new_project_session("Shop", ids).unwrap();
        let infos: Vec<Value> = session.registry().infos(&session.facts()).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect();
        let methods: Vec<Value> = archforge_notations::NOTATIONS.methods().map(|(_, m)| serde_json::to_value(m.info().unwrap()).unwrap()).collect();
        let catalog = archforge_mcp::Catalog::new(&infos, false).methods(&methods);
        let mut shell = Shell::new(archforge_ui_egui::Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
        shell.session = Some(session);
        let agent = Direct(std::cell::RefCell::new(shell));
        let tool = |name: &str, args: Value| -> Result<Value, String> {
            let call = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
            let reply = archforge_mcp::handle(call.to_string().as_bytes(), &agent, &catalog).unwrap();
            let text = reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string();
            if reply["result"]["isError"] == true { Err(text) } else { Ok(serde_json::from_str::<Value>(&text).unwrap()) }
        };
        // A command's tool answers its result, a method's tool its answer as it is.
        let id = |v: Result<Value, String>| v.unwrap()["result"]["id"].as_str().unwrap().to_string();
        let sales = id(tool("uml_package_add", json!({ "name": "Sales" })));
        let order = id(tool("uml_class_add", json!({ "package": sales, "name": "Order" })));
        let total = id(tool("uml_attribute_add", json!({ "class": order, "name": "total", "type": "Integer" })));
        let mut status = tool("uml_package_effective_request", json!({ "package": sales })).unwrap();
        let request = status["request"].clone();
        for _ in 0..2000 {
            if status["state"] != "pending" {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            status = tool("uml_package_effective_status", json!({ "request": request })).unwrap();
        }
        assert_eq!(status["state"], "ready", "{status}");
        let page = tool("uml_package_effective_members", json!({ "request": request })).unwrap();
        assert_eq!((&page["page_size"], &page["total"], &page["members"][0]["sources"]), (&json!(100), &json!(1), &json!([total])));
        let handle = &page["members"][0]["pages"]["sources"];
        let sources = tool("uml_package_effective_sources", json!({ "request": request, "cursor": handle })).unwrap();
        assert_eq!((&sources["sources"][0]["source"], &sources["sources"][0]["package"]), (&json!(total), &json!(sales)));
        let refused = tool("uml_package_effective_members", json!({ "request": request, "page_size": 101 })).unwrap_err();
        assert!(refused.contains("page_size"), "{refused}");
    }

    /// An agent reads a schema and its export skills as resources, to generate DDL from them.
    #[test]
    fn an_agent_reads_a_schema_and_its_export_skills_as_resources_to_generate_ddl() {
        use serde_json::{Value, json};
        let mut n: u128 = 0;
        let ids = Box::new(move || {
            n += 1;
            archforge_mof::Uuid(n.to_le_bytes())
        });
        let session = archforge_notations::NOTATIONS.new_project_session("Shop", ids).unwrap();
        let infos: Vec<Value> = session.registry().infos(&session.facts()).into_iter().map(|i| serde_json::to_value(i).unwrap()).collect();
        let catalog = archforge_mcp::Catalog::new(&infos, false);
        let mut shell = Shell::new(archforge_ui_egui::Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
        shell.session = Some(session);
        let agent = Direct(std::cell::RefCell::new(shell));
        let rpc = |method: &str, params: Value| {
            archforge_mcp::handle(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string().as_bytes(), &agent, &catalog)
                .unwrap()
        };
        let tool = |name: &str, args: Value| -> Value {
            let reply = rpc("tools/call", json!({ "name": name, "arguments": args }));
            assert_eq!(reply["result"]["isError"], false, "{name}: {reply}");
            serde_json::from_str::<Value>(reply["result"]["content"][0]["text"].as_str().unwrap()).unwrap()["result"].clone()
        };
        let read = |uri: &str| -> Value {
            let reply = rpc("resources/read", json!({ "uri": uri }));
            serde_json::from_str(reply["result"]["contents"][0]["text"].as_str().unwrap_or_else(|| panic!("{uri}: {reply}"))).unwrap()
        };
        let id = |v: Value| v["id"].as_str().unwrap().to_string();
        // A small shop: customers place orders, keys and the foreign key the relationship makes.
        let schema = id(tool("er_schema_add", json!({ "name": "shop" })));
        let customer = id(tool("er_entity_add", json!({ "schema": schema, "name": "customer" })));
        tool("er_attribute_add", json!({ "entity": customer, "name": "customer_id", "type": "BIGINT", "primary_key": true }));
        tool("er_attribute_add", json!({ "entity": customer, "name": "email", "type": "TEXT" }));
        let order = id(tool("er_entity_add", json!({ "schema": schema, "name": "purchase_order" })));
        tool("er_attribute_add", json!({ "entity": order, "name": "order_id", "type": "BIGINT", "primary_key": true }));
        tool("er_relationship_add", json!({ "from": customer, "to": order, "name": "places", "create_foreign_key": true }));
        // An export skill for the whole project, one of its name on the schema that overrides it with
        // a dialect, and one on the order table alone.
        let everywhere =
            id(tool("skill_add", json!({ "name": "DDL conventions", "body": "Plain CREATE TABLE statements.", "triggers": ["export"] })));
        let on_schema = id(tool(
            "skill_add",
            json!({ "subject": schema, "name": "DDL conventions", "body": "PostgreSQL; a named constraint per key.", "triggers": ["export"], "dialect": "PostgreSQL" }),
        ));
        let on_order =
            id(tool("skill_add", json!({ "subject": order, "name": "Order history", "body": "Add a created_at column.", "triggers": ["export"] })));
        let revision = agent.0.borrow().session.as_ref().unwrap().revision();
        // Found by listing, then read: the schema with both its tables, its foreign key column too.
        let listed = rpc("resources/list", json!({}));
        assert!(listed["result"]["resources"].as_array().unwrap().iter().any(|r| r["uri"] == "archforge://skills"));
        let model = read(&format!("archforge://element/{schema}"));
        assert_eq!((model["kind"].as_str(), model["revision"].as_u64()), (Some("schema"), Some(revision)));
        let tables = model["schema"]["entities"].to_string();
        for column in ["customer_id", "email", "order_id", "customer_customer_id"] {
            assert!(tables.contains(column), "{column} in {tables}");
        }
        assert_eq!(model["schema"]["entities"].as_array().unwrap().len(), 2);
        assert_eq!(model["schema"]["relationships"][0]["name"], "places");
        // The export skills in effect on the schema agree with the tool's: the project's overridden
        // by the schema's, which carries the dialect.
        let effective = read(&format!("archforge://skills/effective/{schema}/export"));
        assert_eq!(effective["skills"], tool("skill_effective", json!({ "element": schema, "trigger": "export" }))["skills"]);
        let skills = effective["skills"].as_array().unwrap();
        let by_id = |id: &str| skills.iter().find(|s| s["id"] == id).unwrap_or_else(|| panic!("{id} in {skills:?}")).clone();
        assert_eq!(by_id(&everywhere)["overridden_by"], on_schema.as_str());
        assert_eq!(by_id(&on_schema)["dialect"], "PostgreSQL");
        assert!(!skills.iter().any(|s| s["id"] == on_order.as_str()), "the order table's skill is its own");
        // The order table, a second scope, adds its own.
        let on_table = read(&format!("archforge://skills/effective/{order}/export"));
        assert!(on_table["skills"].as_array().unwrap().iter().any(|s| s["id"] == on_order.as_str()), "{on_table}");
        // Reading changed nothing: neither the model nor its history.
        let s = &agent.0.borrow();
        let session = s.session.as_ref().unwrap();
        assert_eq!(session.revision(), revision);
        assert_eq!(session.undo_label(), Some("Add skill"));
    }

    /// Every MCP tool's method is one the shell answers, with the keys the shell takes.
    #[test]
    fn the_mcp_tools_and_the_shells_methods_never_drift_apart() {
        let shell: Vec<&str> = archforge_ui_egui::control::METHODS.iter().map(|(m, _)| *m).collect();
        let (tools, call_app) = archforge_mcp::tool_methods();
        for (m, keys) in &tools {
            let taken = archforge_ui_egui::control::METHODS.iter().find(|(name, _)| name == m).map(|(_, k)| *k);
            let taken = taken.unwrap_or_else(|| panic!("the tool's method {m} is not one the shell answers"));
            let mut a: Vec<&str> = keys.iter().map(String::as_str).collect();
            let mut b: Vec<&str> = taken.to_vec();
            a.sort();
            b.sort();
            assert_eq!(a, b, "the tool for {m} and the shell differ in its keys");
        }
        for m in &shell {
            assert!(call_app.contains(m), "call_app does not name the method {m}");
        }
        // A fixed tool says it only reads exactly when the shell's method it calls only reads;
        // call_app reaches every method, so it never says so.
        use archforge_ui_egui::control::READS;
        assert!(READS.iter().all(|m| shell.contains(m)), "every read is a method");
        for (name, method, read_only) in archforge_mcp::fixed_tools() {
            assert_eq!(read_only, method.is_some_and(|m| READS.contains(&m)), "{name} calls {method:?}");
        }
    }

    /// A shell with a fresh project, for the control channel tests.
    fn shell_with_project() -> Shell {
        let mut n: u128 = 0;
        let ids = Box::new(move || {
            n += 1;
            archforge_mof::Uuid(n.to_le_bytes())
        });
        let mut shell = Shell::new(archforge_ui_egui::Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
        shell.session = Some(archforge_notations::NOTATIONS.new_project_session("Shop", ids).unwrap());
        shell
    }

    /// The methods the shell calls reads change neither the model, its history nor the view.
    #[test]
    fn the_shells_reads_change_nothing() {
        use serde_json::json;
        let mut shell = shell_with_project();
        archforge_ui_egui::control::answer(&mut shell, "engine.execute", &json!({ "command": "er.schema.add", "params": { "name": "shop" } }))
            .unwrap();
        let state = |shell: &Shell| {
            let s = shell.session.as_ref().unwrap();
            (s.revision(), s.undo_label().map(str::to_string), s.journal().count(), s.view().selection.clone())
        };
        let before = state(&shell);
        for m in archforge_ui_egui::control::READS {
            let params = match m {
                "engine.describe" => json!({ "command": "er.schema.add" }),
                "app.saved" => json!({ "ticket": 1 }),
                _ => json!({}),
            };
            let _ = archforge_ui_egui::control::answer(&mut shell, m, &params);
            assert_eq!(state(&shell), before, "{m} is listed as a read");
        }
    }

    /// The origin `archforge-cli mcp --origin` sets travels the real control channel beside the
    /// parameters, labels the undo step each change makes, comes back in the result and in
    /// `document.inspect`, and cannot be set through the parameters.
    #[cfg(unix)]
    #[test]
    fn an_origin_labels_the_undo_steps_its_requests_make_through_the_control_channel() {
        use serde_json::{Value, json};
        let settings = std::env::temp_dir().join(format!("archforge-origin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&settings);
        std::fs::create_dir_all(&settings).unwrap();
        let (window, requests) = agents::Window::new();
        let server = agents::start_control(0, &settings, &window).unwrap();
        let port = server.port();
        let folder = settings.clone();
        let agent = std::thread::spawn(move || {
            let chat = archforge_control::Client::new(&folder, port).unwrap().with_origin(Some("Chat 1".into())).unwrap();
            let user = archforge_control::Client::new(&folder, port).unwrap();
            let schema = chat.call("engine.execute", json!({ "command": "er.schema.add", "params": { "name": "shop" } })).unwrap();
            let id = schema["result"]["id"].as_str().unwrap().to_string();
            let batch = chat
                .call(
                    "engine.batch",
                    json!({ "label": "Add tables", "steps": [
                        { "command": "er.entity.add", "params": { "schema": id, "name": "Customer" } },
                        { "command": "er.entity.add", "params": { "schema": id, "name": "Order" } },
                    ] }),
                )
                .unwrap();
            let inspected = chat.call("document.inspect", json!({})).unwrap();
            let spoof = chat.call("engine.execute", json!({ "command": "er.schema.add", "params": { "name": "x" }, "origin": "Spoof" }));
            let own = user.call("engine.execute", json!({ "command": "er.schema.add", "params": { "name": "mine" } })).unwrap();
            let undone = chat.call("engine.undo", json!({})).unwrap();
            let after = user.call("document.inspect", json!({})).unwrap();
            (schema, batch, inspected, spoof, own, undone, after)
        });
        // The window's side: each request answered by the shell, as a frame does.
        let mut shell = shell_with_project();
        while !agent.is_finished() {
            if let Ok(req) = requests.recv_timeout(std::time::Duration::from_millis(10)) {
                use std::sync::atomic::Ordering;
                let ws = archforge_ui_egui::control::WAITING;
                if req.state.compare_exchange(ws, archforge_ui_egui::control::TAKEN, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
                    assert!(!req.read_only, "the person's own access is never read-only");
                    let answer = archforge_ui_egui::control::answer_request(&mut shell, &req);
                    let _ = req.reply.send(answer);
                }
            }
        }
        let (schema, batch, inspected, spoof, own, undone, after) = agent.join().unwrap();
        assert_eq!((schema["undo"].as_str(), schema["origin"].as_str()), (Some("Chat 1: Add schema"), Some("Chat 1")), "{schema}");
        assert_eq!((batch["undo"].as_str(), batch["origin"].as_str()), (Some("Chat 1: Add tables"), Some("Chat 1")), "{batch}");
        assert_eq!((inspected["undo"].as_str(), inspected["undo_origin"].as_str()), (Some("Chat 1: Add tables"), Some("Chat 1")));
        let spoof = spoof.unwrap_err().to_string();
        assert!(spoof.contains("\"origin\""), "an origin among the parameters is refused: {spoof}");
        assert_eq!((own["undo"].as_str(), own.get("origin")), (Some("Add schema"), None), "the user's own change has no origin");
        assert_eq!(undone["undone"], "Add schema");
        assert_eq!((after["redo_origin"].clone(), after["undo_origin"].as_str()), (Value::Null, Some("Chat 1")));
        let session = shell.session.as_ref().unwrap();
        assert_eq!(session.undo_label(), Some("Chat 1: Add tables"));
        drop(server);
        let _ = std::fs::remove_dir_all(&settings);
    }

    /// The window refuses a revoked token's request in the control channel's own words.
    #[test]
    fn the_window_and_the_channel_say_revoked_alike() {
        assert_eq!(archforge_ui_egui::control::REVOKED, archforge_control::REVOKED);
    }

    /// `--control` takes a port from 1 to 65535 and refuses anything else.
    #[test]
    fn control_takes_a_port() {
        assert_eq!(args(&["--control", "47000"]).unwrap().control, Some(47000));
        for bad in [&["--control"][..], &["--control", "0"], &["--control", "port"], &["--control", "70000"]] {
            assert!(args(bad).is_err(), "{bad:?}");
        }
    }

    /// An unknown argument, a file among them, is a usage error naming it.
    #[test]
    fn an_unknown_argument_is_a_usage_error() {
        assert!(args(&["--bogus"]).unwrap_err().contains("--bogus"));
        assert!(args(&["model.archforge"]).is_err());
    }

    /// `--version` and `--help`, long or short, are read; neither is set without them.
    #[test]
    fn version_and_help_parse() {
        assert!(args(&["--version"]).unwrap().version);
        assert!(args(&["-h"]).unwrap().help);
        let none = args(&[]).unwrap();
        assert!(!none.version && !none.help);
    }

    /// Every stored preference is applied at start, and a preferences file that cannot be read is
    /// moved aside.
    #[test]
    fn every_preference_is_applied_and_a_damaged_file_is_set_aside() {
        let stored = prefs::Prefs {
            ui: archforge_ui_egui::UiState {
                theme: archforge_ui_egui::theme::ThemeKind::Dark,
                language: "de".to_string(),
                home_banner_closed: true,
                recent: vec![archforge_ui_egui::state::RecentProject {
                    name: "Commerce platform".into(),
                    path: std::env::temp_dir().join("Commerce platform.archforge"),
                    opened: 1_761_670_800,
                    view: None,
                    branch: Some("topic".into()),
                }],
                ..archforge_ui_egui::UiState::default()
            },
        };
        let mut shell = Shell::new(archforge_ui_egui::Services::default(), &archforge_notations::NOTATIONS, &SCREENS);
        prefs::apply(&stored, &mut shell);
        assert_eq!(prefs::capture(&shell), stored);
        // A recent entry the window does not take (here a relative folder) is dropped on applying.
        let mut planted = stored.clone();
        planted.ui.recent.push(archforge_ui_egui::state::RecentProject {
            name: "Elsewhere".into(),
            path: "../elsewhere".into(),
            opened: 1,
            view: None,
            branch: None,
        });
        prefs::apply(&planted, &mut shell);
        assert_eq!(prefs::capture(&shell), stored);
        assert_eq!(archforge_ui_egui::i18n::language(), "de");
        // A language no catalogue is registered under is said and replaced with English.
        let said = prefs::unknown_language("tlh").unwrap();
        assert!(said.contains("tlh") && said.contains("en"), "{said}");
        let mut klingon = stored.clone();
        klingon.ui.language = "tlh".to_string();
        prefs::apply(&klingon, &mut shell);
        assert_eq!((shell.state.language.as_str(), archforge_ui_egui::i18n::language()), ("en", "en"));
        let dir = std::env::temp_dir().join(format!("archforge-prefs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        prefs::save(&dir, &stored).unwrap();
        assert_eq!(prefs::load(&dir), (stored, None));
        std::fs::write(dir.join(prefs::FILE), b"{ damaged").unwrap();
        let (loaded, warning) = prefs::load(&dir);
        assert_eq!(loaded, prefs::Prefs::default());
        assert!(warning.unwrap().contains("set aside"));
        assert!(std::fs::read_dir(&dir).unwrap().map(Result::unwrap).any(|e| e.file_name().to_string_lossy().contains("damaged")));
        std::fs::write(dir.join(prefs::FILE), vec![b' '; usize::try_from(prefs::MAX_BYTES).unwrap() + 1]).unwrap();
        let (loaded, warning) = prefs::load(&dir);
        assert_eq!(loaded, prefs::Prefs::default());
        assert!(warning.unwrap().contains("bytes long"));
        // A file that is not text is set aside too, never overwritten unseen.
        std::fs::write(dir.join(prefs::FILE), [0xff, 0xfe, 0x00]).unwrap();
        let (loaded, warning) = prefs::load(&dir);
        assert_eq!(loaded, prefs::Prefs::default());
        assert!(warning.unwrap().contains("set aside"));
        assert!(!dir.join(prefs::FILE).exists(), "the unreadable file was moved aside");
        std::fs::remove_dir_all(&dir).unwrap();
        archforge_ui_egui::i18n::set_language("en");
    }

    /// The graphics plan skips a choice that crashed before and prefers the adapter driving the
    /// monitor, never one that cannot present.
    #[test]
    fn the_graphics_plan_skips_a_choice_that_crashed_and_prefers_the_monitors_gpu() {
        let dir = std::env::temp_dir().join(format!("archforge-gpu-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let marker = dir.join("gpu-starting");
        assert_eq!(graphics::plan(&marker), vec![graphics::Choice::Primary, graphics::Choice::Fallback]);
        graphics::begin(&marker, graphics::Choice::Primary);
        assert_eq!(graphics::plan(&marker), vec![graphics::Choice::Fallback]);
        graphics::healthy(&marker);
        assert!(!marker.exists());
        std::fs::remove_dir_all(&dir).unwrap();
        let adapters = [(0x8086, 1, true), (0x10de, 2, true), (0x1002, 3, false)];
        assert_eq!(graphics::choose_adapter(&adapters, &[(0x10de, 2)]), Some(1));
        assert_eq!(graphics::choose_adapter(&adapters, &[(0x1002, 3)]), Some(0), "an adapter that cannot present is never chosen");
        assert_eq!(graphics::choose_adapter(&adapters, &[]), Some(0));
        assert_eq!(graphics::choose_adapter(&[], &[]), None);
    }

    /// Without build metadata the version line says it is a dev build.
    #[test]
    fn the_version_line_says_dev_build_without_metadata() {
        if build_info::COMMIT.is_none() {
            assert!(build_info::version_line().ends_with("(dev build)"));
        }
    }
}
