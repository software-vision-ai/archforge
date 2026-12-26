//! What a screen reader says of the shell's controls (AR-899), beside the offscreen screens' test,
//! which asks only that each has a name: the name is the one the interface shows, in states no
//! screen shows too, and a control that is off says so.

use super::*;
use crate::testing::{said, unnamed};

/// Nothing a screen reader reaches is without a name.
fn all_named(h: &Harness<'static, Shell>, what: &str) {
    let unnamed = unnamed(h);
    assert!(unnamed.is_empty(), "{what}: a screen reader finds these controls with no name: {unnamed:?}");
}

/// Whether a dialog called `title` is up.
pub(super) fn dialog_called(h: &Harness<'static, Shell>, title: &str) -> bool {
    use egui_kittest::kittest::Queryable as _;
    h.query_by_role_and_label(egui::accesskit::Role::Dialog, title).is_some()
}

/// What is said of a control that is on: its name, and nothing of being off.
fn on(h: &Harness<'static, Shell>, id: &str) -> Option<String> {
    said(h, id).filter(|(_, off, _)| !off).map(|(name, ..)| name)
}

/// What is said of a control that is off, with why.
fn off(name: &str, why: &str) -> Option<(String, bool, String)> {
    Some((name.to_string(), true, why.to_string()))
}

/// Home names a recent project by its name, in the list and the gallery, and a pinned folder by the
/// folder's, never by the path, and what the host cannot do is off and says so. In light and dark.
#[test]
fn home_says_its_projects_by_name_and_what_is_off() {
    in_both_appearances(|theme| {
        crate::i18n::set_language("en");
        let mut shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
        shell.state.theme = theme;
        shell.state.pin(std::path::Path::new("/Users/robin/Documents/Models"));
        shell.state.remember("Library system", std::path::Path::new("/Users/robin/Documents/Archforge/Library.archforge"), 1_761_670_800);
        let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1400.0)).build_ui_state(
            |ui, shell: &mut Shell| {
                shell.logic(ui.ctx());
                shell.ui(ui);
            },
            shell,
        );
        h.run();
        all_named(&h, "Home");
        let name = |id: &str| said(&h, id).map(|(name, ..)| name);
        assert_eq!(name("home.recent.0").as_deref(), Some("Library system"), "{theme:?}: by its name, not its path");
        h.state_mut().state.recent_view = crate::state::RecentView::Gallery;
        h.run();
        all_named(&h, "Home's gallery");
        let name = |id: &str| said(&h, id).map(|(name, ..)| name);
        assert_eq!(name("home.recent.0").as_deref(), Some("Library system"), "{theme:?}: in the gallery too");
        assert_eq!(name("home.pinned.0").as_deref(), Some("Models"), "{theme:?}: by its folder's name");
        let later = "Not available yet";
        for (id, words) in [
            ("strip.open-project", "Open project…"),
            ("home.pin-folder", "Pin a folder"),
            ("home.footer.help", "Help & shortcuts"),
            ("home.banner.whats-new", "What’s new"),
            ("home.banner.community", "Community"),
        ] {
            assert_eq!(said(&h, id), off(words, later), "{theme:?}: {id}");
        }
        // A card says the line it shows too, before why it is off.
        let (name, off, line) = said(&h, "home.start.open-project").unwrap();
        assert!(name == "Open a project" && off && line.ends_with(&format!(" · {later}")), "{theme:?}: {line}");
    });
}

/// Home's greeting, its headings and the lines under them are found by a screen reader, each at the
/// place it is painted, and its controls by what they are: a button, a card that opens, a row, a link.
/// In light and dark (AR-1020).
#[test]
fn home_says_its_texts_and_what_its_controls_are() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    in_both_appearances(|theme| {
        let mut shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
        shell.state.theme = theme;
        shell.state.remember("Library system", std::path::Path::new("/Users/robin/Documents/Archforge/Library.archforge"), 1_761_670_800);
        let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1400.0)).build_ui_state(
            |ui, shell: &mut Shell| {
                shell.logic(ui.ctx());
                shell.ui(ui);
            },
            shell,
        );
        h.run();
        for heading in ["Welcome to Archforge", "Build better, together.", "Start something", "Pinned folders", "Recent projects"] {
            assert!(h.query_by_role_and_label(Role::Heading, heading).is_some(), "{theme:?}: {heading}");
        }
        let title = h.get_by_role_and_label(Role::Heading, "Welcome to Archforge").accesskit_node().data().level();
        assert_eq!(title, Some(0), "{theme:?}: the page's heading, counted from 0");
        assert_eq!(said(&h, "home.recent.sort").map(|(name, ..)| name).as_deref(), Some("Sort: Last opened"), "{theme:?}");
        let texts: Vec<_> = h.query_all_by_role(Role::Label).filter_map(|n| n.accesskit_node().value()).collect();
        for text in [
            "Start with the big picture. Or with one detail. Bring it all together.",
            "Pick up in the exact view you left.",
            "Your models, your workspace.",
        ] {
            assert!(texts.iter().any(|t| t == text), "{theme:?}: {text} in {texts:?}");
        }
        for (id, is) in [
            ("strip.theme", Role::Button),
            ("strip.home", Role::Tab),
            ("home.start.new-project", Role::Button),
            ("home.recent.0", Role::Row),
            ("home.footer.help", Role::Link),
        ] {
            let id_of = crate::widgets::egui_id(id).accesskit_id();
            let node = h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == id_of).map(|n| n.accesskit_node().role());
            assert_eq!(node, Some(is), "{theme:?}: {id}");
        }
        let (_, _, line) = said(&h, "home.recent.0").unwrap();
        assert!(line.contains("Archforge") && line.contains("ago"), "{theme:?}: where it is and when it was opened: {line}");
    });
}

/// What a screen reader says a recorded control is, and whether it is on.
fn state_of(h: &Harness<'static, Shell>, id: &str) -> Option<(egui::accesskit::Role, bool)> {
    use egui_kittest::kittest::NodeT as _;
    let id = crate::widgets::egui_id(id).accesskit_id();
    let node = h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == id)?.accesskit_node();
    let on = node.is_selected().or_else(|| node.toggled().map(|t| t == egui::accesskit::Toggled::True))?;
    Some((node.role(), on))
}

/// A tab says whether it is the one shown, a switch whether it is on and a choice whether it is the
/// one made, and says otherwise once another is picked. In light and dark (AR-1021).
#[test]
fn tabs_switches_and_choices_say_whether_they_are_on() {
    use egui::accesskit::Role::{Button, RadioButton, Switch, Tab};
    in_both_appearances(|theme| {
        let (mut h, _customer, diagram) = diagram_harness();
        h.state_mut().state.theme = theme;
        h.run();
        let tab = format!("workspace.tabs.{diagram}");
        for (id, is) in [
            ("workspace.header.home", (Tab, false)),
            ("workspace.header.project.0", (Tab, true)),
            ("workspace.explorers.models", (Tab, true)),
            ("workspace.explorers.diagrams", (Tab, false)),
            (tab.as_str(), (Tab, true)),
            ("workspace.tools.select", (Button, true)),
            ("workspace.tools.pan", (Button, false)),
        ] {
            assert_eq!(state_of(&h, id), Some(is), "{theme:?}: {id}");
        }
        let grid = h.state().canvas.grid;
        assert_eq!(state_of(&h, "workspace.tools.grid"), Some((Switch, grid)), "{theme:?}");
        for id in ["workspace.tools.grid", "workspace.tools.pan", "workspace.explorers.diagrams"] {
            click_id(&mut h, id);
        }
        for (id, is) in [
            ("workspace.tools.grid", (Switch, !grid)),
            ("workspace.tools.select", (Button, false)),
            ("workspace.tools.pan", (Button, true)),
            ("workspace.explorers.models", (Tab, false)),
            ("workspace.explorers.diagrams", (Tab, true)),
        ] {
            assert_eq!(state_of(&h, id), Some(is), "{theme:?}: {id} once clicked");
        }
        click_id(&mut h, "workspace.header.home");
        for (view, list) in [(crate::state::RecentView::List, true), (crate::state::RecentView::Gallery, false)] {
            h.state_mut().state.recent_view = view;
            h.run();
            assert_eq!(state_of(&h, "home.recent.list"), Some((RadioButton, list)), "{theme:?}");
            assert_eq!(state_of(&h, "home.recent.grid"), Some((RadioButton, !list)), "{theme:?}");
        }
    });
}

/// New project's close button is called Close whether or not it can be used; while the project is
/// created it and the others are off.
#[test]
fn new_project_s_buttons_keep_their_names_while_it_is_created() {
    let (mut h, _host) = creating_harness();
    let buttons = [("new-project.close", "Close"), ("new-project.cancel", "Cancel"), ("new-project.create", "Create project")];
    all_named(&h, "New project");
    for (id, name) in buttons {
        assert_eq!(on(&h, id).as_deref(), Some(name), "{id}");
    }
    let at = centre_of(&h, "new-project.create");
    press(&mut h, at);
    assert!(h.state().new_project.as_ref().is_some_and(|d| d.creating()));
    all_named(&h, "New project, creating");
    for (id, name) in buttons.into_iter().take(2) {
        assert_eq!(said(&h, id).map(|(name, off, _)| (name, off)), Some((name.to_string(), true)), "{id}: off, by the same name");
    }
}

/// In Models a row's fold arrow and drag handle, a stop of the keyboard each, say what they do and to
/// which element; the add menu's rows, and the delete dialog's buttons, are named by their words. In
/// light and dark.
#[test]
fn models_says_its_row_parts_its_add_menu_and_its_delete_dialog() {
    in_both_appearances(|theme| {
        let (mut h, customer) = table_harness_in(theme);
        let shop = {
            let st = h.state().session.as_ref().unwrap().doc();
            let owner = st.container(st.by_uuid(archforge_mof::Uuid::parse(&customer).unwrap()).unwrap()).unwrap().unwrap().0;
            st.uuid(owner).unwrap()
        };
        let part = |h: &Harness<'static, Shell>, row: &str, part: &str| on(h, &format!("workspace.explorer.row.{row}.{part}"));
        h.state_mut().explorer.expanded.remove(&shop);
        h.run();
        assert_eq!(part(&h, &shop.to_string(), "fold").as_deref(), Some("Expand Shop"), "{theme:?}");
        h.state_mut().explorer.expanded.insert(shop);
        h.run();
        assert_eq!(part(&h, &shop.to_string(), "fold").as_deref(), Some("Collapse Shop"), "{theme:?}");
        assert_eq!(part(&h, &customer, "drag").as_deref(), Some("Drag Customer"), "{theme:?}");
        all_named(&h, "Models");

        click_id(&mut h, "workspace.explorer.add");
        assert!(h.state().explorer.menu_open);
        all_named(&h, "the add menu");
        assert_eq!(on(&h, "workspace.explorer.add.package").as_deref(), Some("Package"), "{theme:?}");
        assert_eq!(said(&h, "workspace.explorer.add.folder"), off("Folder", "Not available yet"), "{theme:?}");
        h.state_mut().explorer.menu_open = false;

        h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [customer] })).unwrap();
        crate::explorer::remove_selection(h.state_mut());
        h.run();
        assert!(h.state().explorer.delete.is_some(), "{theme:?}: the dialog asks");
        all_named(&h, "the delete dialog");
        assert_eq!(on(&h, "workspace.explorer.delete.confirm").as_deref(), Some("Delete"), "{theme:?}");
        assert_eq!(on(&h, "workspace.explorer.delete.cancel").as_deref(), Some("Cancel"), "{theme:?}");
    });
}

/// Copy request, with nothing to copy yet, and what Chat holds back while a reply runs are off and say
/// so, by their own names. In light and dark.
#[test]
fn copy_request_and_chat_s_controls_say_when_they_are_off() {
    in_both_appearances(|theme| {
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
        crate::generate::open(h.state_mut());
        h.run();
        assert_eq!(said(&h, "generate.copy"), off("Copy request", "Not available yet"), "{theme:?}");
        all_named(&h, "Generate");

        let (mut h, _rig) = chat_harness(theme, true);
        assert_eq!(on(&h, "workspace.chat.new").as_deref(), Some("New conversation"), "{theme:?}");
        ask_in_chat(&mut h, "Describe Order.");
        let wait = "Stop the reply first";
        for (id, name) in [
            ("workspace.chat.new", "New conversation"),
            ("workspace.chat.history", "Conversations"),
            ("workspace.chat.allow-changes", "Allow changes to the model"),
            ("workspace.chat.badge", "Agent and model: Claude · Sonnet"),
        ] {
            assert_eq!(said(&h, id), off(name, wait), "{theme:?}: {id}");
        }
        all_named(&h, "Chat while a reply runs");
    });
}

/// Save version… is a dialog of that name. In light and dark.
#[test]
fn the_save_version_dialog_is_said_as_a_dialog_with_its_name() {
    in_both_appearances(|theme| {
        let (mut h, _host) = changes_panel(theme);
        add_schema(&mut h, "crm");
        compared(&mut h);
        key(&mut h, egui::Key::S, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT);
        assert!(h.state().versions.dialog.is_some(), "{theme:?}: it asks for the description");
        assert!(dialog_called(&h, "Save version"), "{theme:?}");
        all_named(&h, "Save version");
    });
}

/// One of the shell's dialogs: the title it shows, and how it is opened over a workspace.
type Opens = (&'static str, &'static dyn Fn(&mut Shell));

/// The shell's dialogs that had no name (AR-1014).
const DIALOGS: [Opens; 8] = {
    use crate::diagrams::{NewDiagram, Step};
    [
        ("About Archforge", &crate::support::open),
        ("Settings", &crate::settings::open),
        ("New project", &crate::new_project::open),
        ("Generate", &Shell::open_generate),
        ("Save the changes to Commerce platform?", &|s| {
            s.ask = Some(crate::close_ask::Ask::Unsaved { path: s.project.as_ref().unwrap().path.clone() });
        }),
        ("Delete Customer from the model?", &|s| {
            s.explorer.delete = Some(crate::explorer::Delete { name: "Customer".into(), ..Default::default() });
        }),
        ("New diagram", &|s| {
            s.diagrams.new = Some(NewDiagram {
                step: Step::Kind,
                name: "".into(),
                given: None,
                kind: SKETCH,
                ty: None,
                owner: None,
                home: false,
                menu: None,
                owners: Default::default(),
                refused: None,
                opened: false,
                in_view: None,
            });
        }),
        ("Delete Sales?", &|s| {
            let session = s.session.as_mut().unwrap();
            let mut run = |cmd: &str, p: serde_json::Value| session.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string();
            let package = run("sketch.package.add", serde_json::json!({ "name": "sales" }));
            let d = run("diagram.add", serde_json::json!({ "kind": SKETCH, "element": package, "name": "Sales" }));
            crate::diagram_delete::open(s, archforge_mof::Uuid::parse(&d).unwrap());
        }),
    ]
};

/// Each dialog is said as a dialog with the title it shows, and Tab, all the way round, stops only on
/// its controls that can be used: never on its veil or frame, on nothing off, and on nothing behind
/// it. Closed, it gives the keyboard back to what had it. In light and dark (AR-1014).
#[test]
fn every_dialog_is_said_by_its_title_and_tab_stays_on_what_can_be_used() {
    const BEFORE: &str = "workspace.explorer.filter";
    in_both_appearances(|theme| {
        for (title, open) in DIALOGS {
            let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
            let behind = ids(&h);
            h.ctx.memory_mut(|m| m.request_focus(crate::widgets::egui_id(BEFORE)));
            h.run();
            open(h.state_mut());
            h.run();
            assert!(dialog_called(&h, title), "{theme:?}: a dialog called {title}");
            all_named(&h, title);
            let mut stops = std::collections::BTreeSet::new();
            // On round the dialog, then back round it with Shift.
            for n in 0..60 {
                key(&mut h, egui::Key::Tab, if n < 30 { egui::Modifiers::NONE } else { egui::Modifiers::SHIFT });
                let Some(id) = h.ctx.memory(|m| m.focused()) else { continue };
                let on = h.state().widgets().iter().find(|w| crate::widgets::egui_id(&w.id) == id).map(|w| w.id.clone());
                let on = on.unwrap_or_else(|| panic!("{theme:?} {title}: Tab stops on something not listed, {id:?}"));
                assert!(!behind.contains(&on), "{theme:?} {title}: Tab went behind the dialog, to {on}");
                let off = said(&h, &on).is_some_and(|(_, off, _)| off);
                assert!(!off, "{theme:?} {title}: Tab stops on {on}, which is off");
                stops.insert(on);
            }
            assert!(!stops.is_empty(), "{theme:?} {title}: Tab reaches its controls");
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            h.run();
            assert!(!dialog_called(&h, title), "{theme:?}: Escape closes {title}");
            // The default-deletion dialog gives it to the row or canvas it was opened from (AR-656).
            assert!(title == "Delete Sales?" || focused_on(&h, BEFORE), "{theme:?} {title}: the keyboard is back where it was");
        }
    });
}

/// Opened from a row of Models the keyboard is on, no dialog lets a key through to the tree: Delete,
/// Backspace, the arrows and F2 delete, select and rename nothing behind it. In light and dark
/// (AR-1014).
#[test]
fn no_key_reaches_models_behind_a_dialog() {
    in_both_appearances(|theme| {
        for (title, open) in DIALOGS {
            let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
            let session = h.state_mut().session.as_mut().unwrap();
            // On no diagram and holding nothing, so Delete in the tree asks nothing first.
            let mut add = |name: &str| {
                let made = session.execute("sketch.package.add", &serde_json::json!({ "name": name })).unwrap().value["id"].clone();
                made.as_str().unwrap().to_string()
            };
            let (_, row) = (add("Above"), add("Spare"));
            h.run();
            focus_on(&mut h, &format!("workspace.explorer.row.{row}"));
            key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
            assert!(h.state().explorer.focused && selected_name(&h) == "Spare", "{theme:?} {title}: the row is selected");
            open(h.state_mut());
            h.run();
            let held = |h: &Harness<'static, Shell>| {
                let s = h.state().session.as_ref().unwrap();
                (s.token(), s.view().selection.clone(), h.state().explorer.rename.is_some())
            };
            let before = held(&h);
            use egui::Key::{ArrowDown, ArrowUp, Backspace, Delete, F2};
            for k in [Delete, Backspace, ArrowUp, ArrowDown, F2] {
                key(&mut h, k, egui::Modifiers::NONE);
                assert_eq!(held(&h), before, "{theme:?} {title}: {k:?} went behind the dialog");
            }
            assert!(dialog_called(&h, title), "{theme:?}: {title} is still up");
        }
    });
}

/// A dialog closed by its own button gives the keyboard back too, though the button had it last; and
/// a dialog over another gives it to that one's field, which gives it on as it closes. In light and
/// dark (AR-1014).
#[test]
fn a_dialog_closed_by_its_button_or_over_another_gives_the_keyboard_back() {
    const BEFORE: &str = "workspace.explorer.filter";
    let buttons = [
        "about.done",
        "settings.done",
        "new-project.cancel",
        "generate.close",
        "close-ask.cancel",
        "workspace.explorer.delete.cancel",
        "workspace.new-diagram.cancel",
    ];
    in_both_appearances(|theme| {
        for ((title, open), button) in DIALOGS.into_iter().zip(buttons) {
            let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
            focus_on(&mut h, BEFORE);
            open(h.state_mut());
            h.run();
            focus_on(&mut h, button);
            assert!(focused_on(&h, button), "{theme:?} {title}: {button} takes the keyboard");
            key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
            h.run();
            assert!(!dialog_called(&h, title), "{theme:?}: {button} closes {title}");
            assert!(focused_on(&h, BEFORE), "{theme:?} {title}: the keyboard is back where it was");
        }
        // About over Settings, as the native menu opens it.
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
        focus_on(&mut h, BEFORE);
        crate::settings::open(h.state_mut());
        h.run();
        focus_on(&mut h, "settings.name");
        crate::support::open(h.state_mut());
        h.run();
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        h.run();
        assert!(!dialog_called(&h, "About Archforge") && dialog_called(&h, "Settings"), "{theme:?}: About alone closes");
        assert!(focused_on(&h, "settings.name"), "{theme:?}: back in Settings' field");
        focus_on(&mut h, "settings.done");
        key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
        h.run();
        assert!(!dialog_called(&h, "Settings") && focused_on(&h, BEFORE), "{theme:?}: and then where it was before both");
        // Over the default-deletion dialog, which goes round its own controls, Tab is About's.
        let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
        DIALOGS[7].1(h.state_mut());
        h.run();
        crate::support::open(h.state_mut());
        h.run();
        key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
        let on = focused(&h).unwrap_or_default();
        assert!(on.starts_with("about."), "{theme:?}: Tab in About, on {on:?}");
    });
}

/// New project in a window so low that the dialog reaches into the title strip: a drag there moves
/// the window, on the dialog as beside it, and one below the strip does not (AR-1014).
#[test]
fn new_project_s_strip_moves_the_window_where_the_dialog_reaches_it() {
    in_both_appearances(|theme| {
        for (at, moves) in [(egui::pos2(600.0, 24.0), true), (egui::pos2(20.0, 24.0), true), (egui::pos2(20.0, 300.0), false)] {
            let mut h = workspace_harness(theme, egui::vec2(1200.0, 600.0));
            h.state_mut().top_inset = 28.0;
            crate::new_project::open(h.state_mut());
            h.run();
            let mut started = false;
            let mut step = |h: &mut Harness<'static, Shell>, e: egui::Event| {
                h.event(e);
                h.step();
                started |= h.output().viewport_output[&egui::ViewportId::ROOT].commands.contains(&egui::ViewportCommand::StartDrag);
            };
            let (button, modifiers) = (egui::PointerButton::Primary, egui::Modifiers::NONE);
            step(&mut h, egui::Event::PointerMoved(at));
            step(&mut h, egui::Event::PointerButton { pos: at, button, pressed: true, modifiers });
            step(&mut h, egui::Event::PointerMoved(at + egui::vec2(30.0, 0.0)));
            assert_eq!(started, moves, "{theme:?}: a drag from {at:?}");
        }
    });
}
