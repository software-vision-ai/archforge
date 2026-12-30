#![cfg(target_os = "macos")]

use std::str::FromStr;
use std::sync::mpsc::{Receiver, Sender, channel};

use muda::accelerator::Accelerator;
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

use archforge_ui_egui::Shell;
use archforge_ui_egui::actions::{self, ABOUT, COPY, CUT, Keys, PASTE, QUIT, REDO, SELECT_ALL, SETTINGS, UNDO, VERSIONS_MENU};
use archforge_ui_egui::i18n::{tr, tr_ctx};
use archforge_ui_egui::model_menu;
use archforge_ui_egui::view_menu::VIEW_MENU;

type Group = &'static [&'static str];
#[derive(Default)]
struct Items {
    plain: Vec<(&'static str, MenuItem)>,
    ticked: Vec<(&'static str, CheckMenuItem)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Title {
    App,
    File,
    Edit,
    View,
    Model,
    Versions,
    Window,
    Help,
}

const BAR: [Title; 8] = [Title::App, Title::File, Title::Edit, Title::View, Title::Model, Title::Versions, Title::Window, Title::Help];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Windows,
    Help,
}

fn role(title: Title) -> Option<Role> {
    match title {
        Title::Window => Some(Role::Windows),
        Title::Help => Some(Role::Help),
        Title::App | Title::File | Title::Edit | Title::View | Title::Model | Title::Versions => None,
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppRow {
    Table(&'static str),
    System(System),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum System {
    Services,
    Hide,
    HideOthers,
    ShowAll,
}

const APP: [&[AppRow]; 5] = [
    &[AppRow::Table(ABOUT)],
    &[AppRow::Table(SETTINGS)],
    &[AppRow::System(System::Services)],
    &[AppRow::System(System::Hide), AppRow::System(System::HideOthers), AppRow::System(System::ShowAll)],
    &[AppRow::Table(QUIT)],
];
const EDIT: [Group; 3] = [&[UNDO, REDO], &[CUT, COPY, PASTE], &[SELECT_ALL]];

pub struct NativeMenu {
    _menu: Menu,
    chosen: Receiver<MenuEvent>,
    items: Items,
    model: Submenu,
    model_rows: Vec<Vec<&'static str>>,
    failing: bool,
}

fn accelerator(keys: &Keys) -> Option<Accelerator> {
    let alt = if keys.modifiers.alt { "Alt+" } else { "" };
    let shift = if keys.modifiers.shift { "Shift+" } else { "" };
    let with = |key: &str| Accelerator::from_str(&format!("CmdOrCtrl+{alt}{shift}{key}")).ok();
    with(keys.key.symbol_or_name()).or_else(|| with(keys.key.name()))
}

fn item(shell: &Shell, id: &'static str, items: &mut Items) -> MenuItem {
    let new = MenuItem::with_id(id, actions::label(shell, id), false, actions::keys(id).and_then(accelerator));
    items.plain.push((id, new.clone()));
    new
}

fn ticked_item(shell: &Shell, id: &'static str, items: &mut Items) -> CheckMenuItem {
    let new = CheckMenuItem::with_id(id, actions::label(shell, id), false, false, actions::keys(id).and_then(accelerator));
    items.ticked.push((id, new.clone()));
    new
}

fn append_groups<G: AsRef<[&'static str]>>(shell: &Shell, menu: &Submenu, groups: &[G], items: &mut Items) -> Result<(), muda::Error> {
    for (n, group) in groups.iter().enumerate() {
        if n > 0 {
            menu.append(&PredefinedMenuItem::separator())?;
        }
        for id in group.as_ref() {
            match actions::ticked(shell, id) {
                Some(_) => menu.append(&ticked_item(shell, id, items))?,
                None => menu.append(&item(shell, id, items))?,
            }
        }
    }
    Ok(())
}

fn system_item(row: System) -> PredefinedMenuItem {
    match row {
        System::Services => PredefinedMenuItem::services(Some(&tr("Services"))),
        System::Hide => PredefinedMenuItem::hide(Some(&tr("Hide Archforge"))),
        System::HideOthers => PredefinedMenuItem::hide_others(Some(&tr("Hide Others"))),
        System::ShowAll => PredefinedMenuItem::show_all(Some(&tr("Show All"))),
    }
}

fn app_rows() -> impl Iterator<Item = Option<AppRow>> {
    APP.iter().enumerate().flat_map(|(n, group)| (n > 0).then_some(None).into_iter().chain(group.iter().map(|&row| Some(row))))
}

fn app_menu(shell: &Shell, items: &mut Items) -> Result<Submenu, muda::Error> {
    let menu = Submenu::new("Archforge", true);
    for row in app_rows() {
        match row {
            None => menu.append(&PredefinedMenuItem::separator())?,
            Some(AppRow::Table(id)) => menu.append(&item(shell, id, items))?,
            Some(AppRow::System(system)) => menu.append(&system_item(system))?,
        }
    }
    Ok(menu)
}

fn window_items() -> [PredefinedMenuItem; 2] {
    [PredefinedMenuItem::minimize(Some(&tr("Minimise"))), PredefinedMenuItem::zoom(Some(&tr_ctx("window", "Zoom")))]
}

fn help_title() -> String {
    tr("Help")
}

fn submenu(shell: &Shell, title: Title, model: &Submenu, items: &mut Items) -> Result<Submenu, muda::Error> {
    let filled = |name: String, groups: &[&[&'static str]], items: &mut Items| {
        let menu = Submenu::new(name, true);
        append_groups(shell, &menu, groups, items).map(|()| menu)
    };
    match title {
        Title::App => app_menu(shell, items),
        Title::File => {
            let menu = Submenu::new(actions::file_title(shell), true);
            append_groups(shell, &menu, &actions::file_menu(shell), items).map(|()| menu)
        }
        Title::Edit => filled(tr("Edit"), &EDIT, items),
        Title::View => filled(tr_ctx("menu", "View"), &VIEW_MENU, items),
        Title::Model => Ok(model.clone()),
        Title::Versions => filled(tr("Versions"), &VERSIONS_MENU, items),
        Title::Window => {
            let window = Submenu::new(tr_ctx("menu", "Window"), true);
            let [minimise, zoom] = window_items();
            window.append_items(&[&minimise, &zoom]).map(|()| window)
        }
        Title::Help => Ok(Submenu::new(help_title(), true)),
    }
}

fn install_and_register<M>(menus: &[(Title, M)], install: impl FnOnce(), mut register: impl FnMut(Role, &M)) {
    install();
    for (title, menu) in menus {
        if let Some(role) = role(*title) {
            register(role, menu);
        }
    }
}

fn register(role: Role, menu: &Submenu) {
    match role {
        Role::Windows => menu.set_as_windows_menu_for_nsapp(),
        Role::Help => menu.set_as_help_menu_for_nsapp(),
    }
}

pub fn build(shell: &Shell, ctx: egui::Context) -> Result<NativeMenu, String> {
    let err = |e: muda::Error| e.to_string();
    let menu = Menu::new();
    let mut items = Items::default();
    let model = Submenu::new(tr("Model"), true);
    let mut menus = Vec::with_capacity(BAR.len());
    for title in BAR {
        let built = submenu(shell, title, &model, &mut items).map_err(err)?;
        menu.append(&built).map_err(err)?;
        menus.push((title, built));
    }
    let (sender, chosen) = channel();
    MenuEvent::set_event_handler(Some(forward(sender, ctx)));
    install_and_register(&menus, || menu.init_for_nsapp(), register);
    Ok(NativeMenu { _menu: menu, chosen, items, model, model_rows: Vec::new(), failing: false })
}

fn forward(sender: Sender<MenuEvent>, ctx: egui::Context) -> impl Fn(MenuEvent) + Send + Sync + 'static {
    move |event| {
        if sender.send(event).is_ok() {
            ctx.request_repaint();
        }
    }
}

fn run_chosen(chosen: &Receiver<MenuEvent>, shell: &mut Shell) {
    while let Ok(event) = chosen.try_recv() {
        actions::run(shell, event.id().0.as_str());
    }
}

impl NativeMenu {
    pub fn frame(&mut self, shell: &mut Shell) {
        run_chosen(&self.chosen, shell);
        self.follow_diagram(shell);
        for (id, item) in &self.items.plain {
            item.set_enabled(actions::available(shell, id));
        }
        for (id, item) in &self.items.ticked {
            item.set_enabled(actions::available(shell, id));
            item.set_checked(actions::ticked(shell, id) == Some(true));
        }
    }

    fn follow_diagram(&mut self, shell: &Shell) {
        let rows = model_menu::sections(shell);
        if rows == self.model_rows {
            return;
        }
        while self.model.remove_at(0).is_some() {}
        self.items.plain.retain(|(id, _)| !id.starts_with("model."));
        let built = append_groups(shell, &self.model, &rows, &mut self.items);
        self.model_rows = settle(rows, built, &mut self.failing);
    }
}

fn settle(rows: Vec<Vec<&'static str>>, built: Result<(), muda::Error>, failing: &mut bool) -> Vec<Vec<&'static str>> {
    if !*failing && let Err(e) = &built {
        log::warn!("the Model menu could not be rebuilt, trying again: {e}");
    }
    *failing = built.is_err();
    if *failing { Vec::new() } else { rows }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use archforge_ui_egui::{CreateError, Opened, Picked, ProjectHost, SaveError, Saved, SavedBy, Services};
    use muda::MenuId;

    use archforge_ui_egui::actions::{
        BACK, BRANCHES, CLOSE, COMPARE, FIND, GENERATE, NEW, NEW_BRANCH, NEWER, OLDER, OPEN, SAVE, SAVE_VERSION, VERSIONS,
    };
    use archforge_ui_egui::view_menu::{APPEARANCE, CHAT, DIAGRAMS, MINIMAP, MODELS, PROPERTIES, SKILLS, WHOLE, ZOOM_IN, ZOOM_OUT};

    const ITEMS: [&str; 14] = [ABOUT, SETTINGS, QUIT, NEW, OPEN, CLOSE, SAVE, GENERATE, UNDO, REDO, CUT, COPY, PASTE, SELECT_ALL];
    const VERSION_ITEMS: [&str; 8] = [SAVE_VERSION, VERSIONS, COMPARE, NEW_BRANCH, BRANCHES, OLDER, NEWER, BACK];
    const VIEW_ITEMS: [&str; 12] =
        [FIND, ZOOM_IN, ZOOM_OUT, WHOLE, MINIMAP, DIAGRAMS, MODELS, archforge_ui_egui::view_menu::VERSIONS, CHAT, APPEARANCE, PROPERTIES, SKILLS];

    fn event(id: &str) -> MenuEvent {
        MenuEvent { id: MenuId::new(id) }
    }

    #[derive(Default)]
    struct CountingHost(AtomicUsize);

    impl ProjectHost for CountingHost {
        fn create(&self, _folder: &Path, _name: &str) -> Receiver<Result<Opened, CreateError>> {
            channel().1
        }

        fn save(&self, _project: &Path, _description: Option<String>, _by: SavedBy) -> Receiver<Result<Saved, SaveError>> {
            self.0.fetch_add(1, Ordering::SeqCst);
            channel().1
        }
    }

    fn shell_with_project() -> (Shell, Arc<CountingHost>, Arc<AtomicUsize>) {
        let host = Arc::new(CountingHost::default());
        let picks = Arc::new(AtomicUsize::new(0));
        let counted = picks.clone();
        let services = Services {
            projects: Some(host.clone()),
            pick_project: Some(Arc::new(move |_| {
                counted.fetch_add(1, Ordering::SeqCst);
                Picked::at_once(None)
            })),
            ..Default::default()
        };
        let mut shell = Shell::new(services, &archforge_notations::NOTATIONS, &crate::SCREENS);
        let mut n: u128 = 0;
        let ids = Box::new(move || {
            n += 1;
            archforge_mof::Uuid(n.to_le_bytes())
        });
        shell.session = Some(archforge_notations::NOTATIONS.new_project_session("Shop", ids).unwrap());
        shell.project = Some(Opened { name: "Shop".to_string(), path: "/shop.archforge".into(), model: None, unsaved: false, notice: None });
        (shell, host, picks)
    }

    fn choose(item: &str, shell: &mut Shell) {
        let (sender, chosen) = channel();
        forward(sender, egui::Context::default())(event(item));
        run_chosen(&chosen, shell);
    }

    #[test]
    fn the_menus_are_the_tables_with_the_designs_keys() {
        let (shell, ..) = shell_with_project();
        let file = actions::file_menu(&shell);
        let file: Vec<&[&str]> = file.iter().map(Vec::as_slice).collect();
        let app: Vec<&str> = APP.concat().into_iter().filter_map(|row| if let AppRow::Table(id) = row { Some(id) } else { None }).collect();
        let listed: Vec<&str> = [&[&app[..]][..], &file[..], &EDIT[..], &VIEW_MENU[..], &VERSIONS_MENU[..]].concat().concat();
        let mut sorted_items = [&ITEMS[..], &VERSION_ITEMS[..], &VIEW_ITEMS[..]].concat();
        sorted_items.sort_unstable();
        let mut sorted = listed.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, sorted_items);
        let keyed = [
            (SETTINGS, Some("CmdOrCtrl+Comma")),
            (QUIT, Some("CmdOrCtrl+Q")),
            (OPEN, Some("CmdOrCtrl+O")),
            (SAVE, Some("CmdOrCtrl+S")),
            (GENERATE, Some("CmdOrCtrl+Shift+G")),
            (UNDO, Some("CmdOrCtrl+Z")),
            (REDO, Some("CmdOrCtrl+Shift+Z")),
            (CUT, Some("CmdOrCtrl+X")),
            (COPY, Some("CmdOrCtrl+C")),
            (PASTE, Some("CmdOrCtrl+V")),
            (SELECT_ALL, Some("CmdOrCtrl+A")),
            (SAVE_VERSION, Some("CmdOrCtrl+Shift+S")),
            (VERSIONS, Some("CmdOrCtrl+Shift+H")),
            (BRANCHES, Some("CmdOrCtrl+Shift+B")),
            (OLDER, Some("CmdOrCtrl+Alt+ArrowLeft")),
            (NEWER, Some("CmdOrCtrl+Alt+ArrowRight")),
            (BACK, Some("CmdOrCtrl+Shift+H")),
            (FIND, Some("CmdOrCtrl+K")),
            (CLOSE, Some("CmdOrCtrl+W")),
            (COMPARE, None),
            (NEW_BRANCH, None),
            (ZOOM_IN, None),
            (WHOLE, None),
            (SKILLS, None),
            (ABOUT, None),
            (NEW, None),
        ];
        for (id, wanted) in keyed {
            assert!(!actions::label(&shell, id).is_empty(), "{id}");
            let keys = actions::keys(id).and_then(accelerator);
            assert_eq!(keys, wanted.map(|w| Accelerator::from_str(w).unwrap()), "{id}");
        }
    }

    #[test]
    fn a_failed_rebuild_of_model_is_tried_again() {
        let (rows, mut failing) = (vec![vec!["model.note", "model.link"]], false);
        assert_eq!((settle(rows.clone(), Err(muda::Error::NotAChildOfThisMenu), &mut failing), failing), (vec![], true));
        assert_eq!((settle(rows.clone(), Ok(()), &mut failing), failing), (rows, false));
    }

    #[test]
    fn the_application_menu_has_the_systems_rows_in_their_usual_order() {
        use AppRow::{System as Own, Table};
        let own = [System::Services, System::Hide, System::HideOthers, System::ShowAll];
        let [services, hide, others, all] = own.map(|row| Some(Own(row)));
        let rows = [Some(Table(ABOUT)), None, Some(Table(SETTINGS)), None, services, None, hide, others, all, None, Some(Table(QUIT))];
        assert_eq!(app_rows().collect::<Vec<_>>(), rows);
        for (code, words) in [
            ("en", ["Services", "Hide Archforge", "Hide Others", "Show All"]),
            ("de", ["Dienste", "Archforge ausblenden", "Andere ausblenden", "Alle einblenden"]),
        ] {
            assert!(archforge_ui_egui::i18n::set_language(code), "{code}");
            assert_eq!(own.map(|row| system_item(row).text()), words, "{code}");
        }
    }

    #[test]
    fn a_window_menu_of_minimise_and_zoom_follows_versions() {
        use Title::{App, Edit, File, Help, Model, Versions, View, Window};
        assert_eq!(BAR, [App, File, Edit, View, Model, Versions, Window, Help]);
        for (code, words) in [("en", ["Minimise", "Zoom"]), ("de", ["Minimieren", "Zoomen"])] {
            assert!(archforge_ui_egui::i18n::set_language(code), "{code}");
            assert_eq!(window_items().map(|item| item.text()), words, "{code}");
        }
    }

    #[test]
    fn window_and_help_get_their_roles_once_the_bar_is_installed() {
        let menus = [(Title::Help, 1), (Title::Versions, 2), (Title::Window, 3), (Title::Model, 4)];
        let steps = std::cell::RefCell::new(Vec::new());
        install_and_register(&menus, || steps.borrow_mut().push(None), |role, menu| steps.borrow_mut().push(Some((role, *menu))));
        assert_eq!(steps.into_inner(), vec![None, Some((Role::Help, 1)), Some((Role::Windows, 3))]);
    }

    #[test]
    fn the_bar_ends_in_a_help_menu_in_the_catalogues_words() {
        assert_eq!(BAR.last(), Some(&Title::Help));
        for (code, words) in [("en", "Help"), ("de", "Hilfe"), ("ja", "ヘルプ")] {
            assert!(archforge_ui_egui::i18n::set_language(code), "{code}");
            assert_eq!(help_title(), words, "{code}");
        }
    }

    #[test]
    fn every_item_wakes_the_window_and_is_waiting_when_it_wakes() {
        for item in ITEMS.into_iter().chain(VERSION_ITEMS).chain(VIEW_ITEMS) {
            let ctx = egui::Context::default();
            let (sender, chosen) = channel();
            let chosen = Mutex::new(chosen);
            let woken = Arc::new(Mutex::new(Vec::new()));
            let seen = woken.clone();
            ctx.set_request_repaint_callback(move |_| {
                let waiting = chosen.lock().unwrap().try_recv().map(|e: MenuEvent| e.id.0);
                seen.lock().unwrap().push(waiting);
            });
            forward(sender, ctx.clone())(event(item));
            assert_eq!(*woken.lock().unwrap(), vec![Ok(item.to_string())], "{item} must wake the window once, already queued");
        }
    }

    #[test]
    fn about_opens_its_dialog() {
        let (mut shell, ..) = shell_with_project();
        choose(ABOUT, &mut shell);
        assert!(shell.about.is_some());
        assert!(shell.generate.is_none(), "only About was chosen");
    }

    #[test]
    fn generate_opens_its_dialog() {
        let (mut shell, ..) = shell_with_project();
        choose(GENERATE, &mut shell);
        assert!(shell.generate.is_some());
        assert!(shell.about.is_none(), "only Generate was chosen");
    }

    #[test]
    fn open_asks_for_a_project() {
        let (mut shell, host, picks) = shell_with_project();
        choose(OPEN, &mut shell);
        assert_eq!(picks.load(Ordering::SeqCst), 1);
        assert_eq!(host.0.load(Ordering::SeqCst), 0, "only Open was chosen");
    }

    #[test]
    fn save_asks_the_host_to_save() {
        let (mut shell, host, picks) = shell_with_project();
        if let Some(s) = shell.session.as_mut() {
            s.mark_unsaved();
        }
        choose(SAVE, &mut shell);
        assert_eq!(host.0.load(Ordering::SeqCst), 1);
        assert_eq!(picks.load(Ordering::SeqCst), 0, "only Save was chosen");
    }

    #[test]
    fn quit_closes_the_window_on_the_next_frame() {
        let mut shell = Shell::new(Services::default(), &archforge_notations::NOTATIONS, &crate::SCREENS);
        choose(QUIT, &mut shell);
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| shell.logic(ui.ctx()));
        output.textures_delta.clear();
        let commands = &output.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(commands.contains(&egui::ViewportCommand::Close), "{commands:?}");
    }
}
