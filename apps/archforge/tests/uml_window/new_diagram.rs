use super::effective::cut_short;
use super::toolbars::press;
use super::*;
use archforge_ui_egui::diagrams::{Field, Step};
use egui::{Event, Key, Modifiers};

const NAME: &str = "workspace.new-diagram.name";
const OF: &str = "workspace.new-diagram.schema";
const BACK: &str = "workspace.new-diagram.back";
const CREATE: &str = "workspace.new-diagram.create";
const CONTINUE: &str = "workspace.new-diagram.continue";
const CANCEL: &str = "workspace.new-diagram.cancel";

const SHIFT: Modifiers = Modifiers::SHIFT;

fn kinds() -> impl Iterator<Item = &'static str> {
    SCREENS.kinds().iter().map(|k| k.kind())
}

fn workspace(size: egui::Vec2) -> Harness<'static, Shell> {
    let mut h = workspace_harness(ThemeKind::Light, size);
    for name in ["Sales", "Billing"] {
        for cmd in ["uml.package.add", "er.schema.add"] {
            archforge_ui_egui::testing::run(h.state_mut(), cmd, serde_json::json!({ "name": name })).unwrap();
        }
    }
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [] })).unwrap();
    h.run();
    h
}

fn open(h: &mut Harness<'static, Shell>, kind: &str) {
    press(h, "workspace.tabs.add");
    press(h, &format!("workspace.new-diagram.type.{kind}"));
}

fn open_details(h: &mut Harness<'static, Shell>, kind: &str) {
    open(h, kind);
    while step(h) != Some(Step::Details) {
        press(h, CONTINUE);
    }
}

fn details(kind: &str) -> Harness<'static, Shell> {
    let mut h = workspace(egui::vec2(1440.0, 900.0));
    open_details(&mut h, kind);
    h
}

fn package_named(h: &Harness<'static, Shell>, name: &str) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    let package = |o: &archforge_mof::Obj| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE) && archforge_core::name_of(st, *o) == name;
    st.uuid(st.alive().find(package).unwrap()).unwrap().to_string()
}

fn step(h: &Harness<'static, Shell>) -> Option<Step> {
    h.state().diagrams.new.as_ref().map(|n| n.step)
}

fn name(h: &Harness<'static, Shell>) -> String {
    h.state().diagrams.new.as_ref().expect("the dialog is open").name.clone()
}

fn refused(h: &Harness<'static, Shell>) -> Option<String> {
    h.state().diagrams.new.as_ref().and_then(|n| n.refusal().map(str::to_string))
}

fn made(h: &Harness<'static, Shell>) -> usize {
    let st = h.state().session.as_ref().unwrap().doc();
    st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM)).count()
}

pub(super) fn keyboard(h: &Harness<'static, Shell>) -> Option<String> {
    let focused = h.ctx.memory(|m| m.focused())?;
    Some(ids(h).into_iter().find(|id| archforge_ui_egui::widgets::egui_id(id) == focused).unwrap_or_else(|| format!("{focused:?}")))
}

fn focus(h: &mut Harness<'static, Shell>, id: &str) {
    h.ctx.memory_mut(|m| m.request_focus(archforge_ui_egui::widgets::egui_id(id)));
}

pub(super) fn quick(h: &mut Harness<'static, Shell>, frames: &[&[(Key, Modifiers)]]) {
    for keys in frames {
        for (key, modifiers) in *keys {
            for pressed in [true, false] {
                h.input_mut().events.push(Event::Key { key: *key, physical_key: None, pressed, repeat: false, modifiers: *modifiers });
                if pressed && *key == Key::Space {
                    h.input_mut().events.push(Event::Text(" ".into()));
                }
            }
        }
        h.step();
    }
    h.run();
}

pub(super) fn reached(h: &Harness<'static, Shell>) -> Option<usize> {
    h.state().diagrams.new.as_ref()?.owners.menu.reached.as_ref().filter(|(of, _)| of == OF).map(|(_, row)| *row)
}

#[test]
fn no_key_reaches_a_control_behind_the_open_list() {
    let presses: [(Key, Modifiers); 6] = [
        (Key::Tab, Modifiers::NONE),
        (Key::Tab, SHIFT),
        (Key::ArrowDown, Modifiers::NONE),
        (Key::ArrowUp, Modifiers::NONE),
        (Key::ArrowLeft, Modifiers::NONE),
        (Key::ArrowRight, Modifiers::NONE),
    ];
    for kind in kinds() {
        for by_key in [false, true] {
            let opened = || {
                let mut h = details(kind);
                if by_key {
                    key(&mut h, Key::Tab, Modifiers::NONE);
                    key(&mut h, Key::Space, Modifiers::NONE);
                } else {
                    press(&mut h, OF);
                }
                h
            };
            for (pressed, modifiers) in presses {
                let mut h = opened();
                let rows = owner_rows(&h).len();
                assert!(rows >= 3, "{kind}: two to choose from and a new one");
                let mut went = std::collections::BTreeSet::new();
                for n in 1..=2 * rows + 3 {
                    key(&mut h, pressed, modifiers);
                    let at = format!("{kind}, by a key: {by_key}, {modifiers:?} {pressed:?} {n} times");
                    assert_eq!(h.state().diagrams.new.as_ref().and_then(|e| e.menu), Some(Field::Owner), "{at}: the list stays");
                    assert_eq!(keyboard(&h).as_deref(), Some(OF), "{at}");
                    went.extend(reached(&h));
                }
                let all = if matches!(pressed, Key::ArrowLeft | Key::ArrowRight) { 1 } else { rows };
                assert_eq!(went.len(), all, "{kind}: {modifiers:?} {pressed:?} reaches each row: {went:?}");
            }
            let mut h = opened();
            for pressed in [Key::Tab, Key::Enter] {
                key(&mut h, pressed, Modifiers::NONE);
            }
            assert_eq!((step(&h), made(&h)), (Some(Step::Details), 0), "{kind}: Create is not pressed");
            let edit = h.state().diagrams.new.clone().unwrap();
            let st = h.state().session.as_ref().unwrap().doc();
            let owners = SCREENS.kinds().iter().find(|k| k.kind() == kind).unwrap().owners(st);
            assert_eq!((edit.menu, edit.of.element()), (None, st.uuid(owners[1]).ok()), "{kind}: the second row is picked");
        }
        for behind in [NAME, BACK, CREATE, CANCEL] {
            for pressed in [Key::Enter, Key::Space] {
                let mut h = details(kind);
                press(&mut h, OF);
                let before = name(&h);
                focus(&mut h, behind);
                quick(&mut h, &[&[(pressed, Modifiers::NONE)]]);
                assert_eq!((step(&h), made(&h)), (Some(Step::Details), 0), "{kind}: {pressed:?} on {behind}");
                assert_eq!((name(&h), refused(&h)), (before, None), "{kind}: {pressed:?} on {behind}");
            }
        }
    }
}

#[test]
fn a_list_opened_by_a_screen_reader_keeps_its_row() {
    for kind in kinds() {
        let mut h = details(kind);
        let chosen = |h: &Harness<'static, Shell>| h.state().diagrams.new.as_ref().and_then(|edit| edit.of.element());
        let before = chosen(&h);
        press(&mut h, NAME);
        assert_eq!(keyboard(&h).as_deref(), Some(NAME), "{kind}");
        let (action, target_tree) = (egui::accesskit::Action::Click, egui::accesskit::TreeId::ROOT);
        let target_node = archforge_ui_egui::widgets::egui_id(OF).accesskit_id();
        h.input_mut().events.push(Event::AccessKitActionRequest(egui::accesskit::ActionRequest { action, target_tree, target_node, data: None }));
        h.step();
        let opened = reached(&h);
        assert!(opened.is_some(), "{kind}: open at the row chosen");
        h.run();
        assert_eq!((reached(&h), keyboard(&h).as_deref()), (opened, Some(OF)), "{kind}");
        key(&mut h, Key::ArrowDown, Modifiers::NONE);
        assert_eq!(reached(&h), opened.map(|row| row + 1), "{kind}: the arrows go on from it");
        key(&mut h, Key::Enter, Modifiers::NONE);
        assert_ne!(chosen(&h), before, "{kind}: Enter picks the row reached");
    }
}

#[test]
fn a_list_open_behind_the_dialog_leaves_its_list_alone() {
    use archforge_mof::Uuid;
    use archforge_uml_ui::snapshot::uml_supplier::Pending;
    let supplier = "Create supplier";
    for behind in ["workspace.properties.class.visibility", "workspace.properties.class.owner", supplier] {
        for kind in kinds() {
            let (mut h, made, cards) = super::use_case_contexts::drawn_library();
            for n in 0..40 {
                for cmd in ["uml.package.add", "er.schema.add"] {
                    super::use_case_contexts::run(&mut h, cmd, serde_json::json!({ "name": format!("Area {n}") }));
                }
            }
            h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
            super::use_case_contexts::select(&mut h, &[&made["Shop.Desk"]]);
            if behind == supplier {
                let id = |id: &str| Uuid::parse(id).unwrap();
                let (source, node, diagram) = (id(&made["Shop.Desk"]), id(&cards["Shop.Desk"]), h.state().canvas.active.unwrap());
                uml_of_mut(h.state_mut()).supplier = Some(Pending { source, node, diagram, package: id(&made["Shop"]), at: (500.0, 300.0) });
                h.run();
            } else {
                press_by_key(&mut h, behind, Key::Space);
            }
            let open = |h: &Harness<'static, Shell>| (h.state().panels.menu, uml_of(h.state()).supplier.is_some());
            let was = open(&h);
            assert_eq!((was.0.is_some(), was.1), (behind != supplier, behind == supplier), "{behind}: open");
            let add = group_add(&mut h, kind);
            press_by_key(&mut h, &add, Key::Space);
            if step(&h) != Some(Step::Details) {
                press_by_key(&mut h, CONTINUE, Key::Enter);
            }
            assert_eq!(step(&h), Some(Step::Details), "{kind} over {behind}");
            let chosen = |h: &Harness<'static, Shell>| h.state().diagrams.new.as_ref().and_then(|edit| edit.of.element());
            let before = chosen(&h);
            tab_to(&mut h, OF);
            key(&mut h, Key::Enter, Modifiers::NONE);
            let opened = reached(&h).unwrap_or_else(|| panic!("{kind} over {behind}: open at the row chosen"));
            for _ in 0..=opened {
                key(&mut h, Key::ArrowUp, Modifiers::NONE);
            }
            let last = reached(&h).filter(|row| *row >= 40).unwrap_or_else(|| panic!("{kind} over {behind}: the arrows go round to the last row"));
            assert!(ids(&h).contains(&format!("{OF}.{last}")), "{kind} over {behind}: the row marked is in sight");
            key(&mut h, Key::Enter, Modifiers::NONE);
            assert_ne!(chosen(&h), before, "{kind} over {behind}: Enter picks the row reached");
            assert_eq!(open(&h), was, "{kind} over {behind}: what is behind is left alone");
        }
    }
}

#[test]
fn a_change_of_the_model_leaves_the_open_list_where_it_is() {
    for kind in kinds() {
        let mut h = workspace(egui::vec2(1440.0, 900.0));
        for n in 0..40 {
            for cmd in ["uml.package.add", "er.schema.add"] {
                super::use_case_contexts::run(&mut h, cmd, serde_json::json!({ "name": format!("Area {n}") }));
            }
        }
        let last = package_named(&h, "Area 39");
        open_details(&mut h, kind);
        press(&mut h, OF);
        for _ in 0..reached(&h).unwrap_or_else(|| panic!("{kind}: open at the row chosen")) + 6 {
            key(&mut h, Key::ArrowUp, Modifiers::NONE);
        }
        let at = |h: &Harness<'static, Shell>| {
            let row = format!("{OF}.{}", reached(h)?);
            let said = owner_rows(h).into_iter().find(|(id, _)| *id == row)?.1;
            Some((said, rect_of(h, &row)))
        };
        let before = at(&h).unwrap_or_else(|| panic!("{kind}: a row is marked, in sight"));
        assert!(!ids(&h).contains(&format!("{OF}.0")), "{kind}: scrolled");
        super::use_case_contexts::run(&mut h, "uml.class.add", serde_json::json!({ "package": last, "name": "Desk" }));
        assert_eq!(at(&h).as_ref(), Some(&before), "{kind}: a class was added");
        super::use_case_contexts::undo(&mut h);
        assert_eq!(at(&h).as_ref(), Some(&before), "{kind}: and taken back");
        key(&mut h, Key::Enter, Modifiers::NONE);
        let (st, chosen) = (h.state().session.as_ref().unwrap().doc(), h.state().diagrams.new.as_ref().unwrap().of.element());
        let chosen = archforge_core::name_of(st, st.by_uuid(chosen.unwrap()).unwrap());
        assert!(chosen.starts_with("Area ") && before.0.contains(&chosen), "{kind}: {chosen} is picked, {} was marked", before.0);
    }
}

fn marked(h: &Harness<'static, Shell>) -> Option<String> {
    let row = format!("{OF}.{}", reached(h)?);
    owner_rows(h).into_iter().find(|(id, _)| *id == row).map(|(_, said)| said)
}

fn go_to(h: &mut Harness<'static, Shell>, words: &str) {
    for _ in 0..60 {
        if marked(h).is_some_and(|said| said == words || said.starts_with(&format!("{words} · ")) || said.contains(&format!(" › {words} · "))) {
            return;
        }
        key(h, Key::ArrowDown, Modifiers::NONE);
    }
    panic!("no row says {words}: {:?}", owner_rows(h));
}

fn chosen(h: &Harness<'static, Shell>) -> Option<String> {
    h.state().diagrams.new.as_ref().expect("the dialog is open").of.element().map(|id| id.to_string())
}

fn agent(h: &mut Harness<'static, Shell>, command: &str, params: serde_json::Value) -> String {
    let made = archforge_ui_egui::testing::run(h.state_mut(), command, params).unwrap_or_else(|e| panic!("{command}: {e}"));
    made["id"].as_str().unwrap_or_default().to_string()
}

fn areas(kind: &str) -> (Harness<'static, Shell>, Vec<String>) {
    let mut h = workspace(egui::vec2(1440.0, 900.0));
    let add = if kind == archforge_er::DIAGRAM_KIND { "er.schema.add" } else { "uml.package.add" };
    let made = (0..8).map(|n| agent(&mut h, add, serde_json::json!({ "name": format!("Area {n}") }))).collect();
    agent(&mut h, "view.select", serde_json::json!({ "ids": [] }));
    h.run();
    (h, made)
}

#[test]
fn a_rename_leaves_the_row_reached_marked() {
    for kind in kinds() {
        let context = kind == archforge_uml::USE_CASE_DIAGRAM;
        for renamed in ["the element", "what holds it", "the project"] {
            let (mut h, areas) = areas(kind);
            let of =
                if context { agent(&mut h, "uml.class.add", serde_json::json!({ "package": areas[3], "name": "Desk" })) } else { areas[3].clone() };
            let st = h.state().session.as_ref().unwrap().doc();
            let root = st.uuid(archforge_uml::commands::root_package(st).unwrap()).unwrap().to_string();
            open_details(&mut h, kind);
            press(&mut h, OF);
            go_to(&mut h, if context { "Desk" } else { "Area 3" });
            let before = marked(&h);
            let (command, params) = match (renamed, kind) {
                ("the project", _) => ("uml.package.rename", serde_json::json!({ "package": root, "name": "Shop" })),
                ("the element", archforge_er::DIAGRAM_KIND) => ("er.schema.rename", serde_json::json!({ "schema": of, "name": "Till" })),
                ("the element", _) if context => ("uml.class.rename", serde_json::json!({ "class": of, "name": "Till" })),
                (_, archforge_er::DIAGRAM_KIND) => continue,
                _ => ("uml.package.rename", serde_json::json!({ "package": areas[3], "name": "Till" })),
            };
            agent(&mut h, command, params);
            h.run();
            let after = marked(&h).unwrap_or_else(|| panic!("{kind}, {renamed}: the row stays marked"));
            assert_eq!(Some(&after) == before.as_ref(), renamed == "the project" && !context, "{kind}, {renamed}: {before:?}, then {after}");
            key(&mut h, Key::Enter, Modifiers::NONE);
            assert_eq!(chosen(&h), Some(of), "{kind}, {renamed}: Enter picks the row marked, {after}");
        }
    }
}

#[test]
fn the_row_reached_is_its_elements_among_ones_called_alike() {
    for kind in [archforge_uml::USE_CASE_DIAGRAM, archforge_uml::STRUCTURE_DIAGRAM] {
        for removed in [0, 1] {
            let (mut h, areas) = areas(kind);
            let mut class = |name: &str| agent(&mut h, "uml.class.add", serde_json::json!({ "package": areas[0], "name": name }));
            let (desk, loan) = (class("Desk"), class("Loan"));
            let alike: Vec<String> = (1..4)
                .map(|n| match kind {
                    archforge_uml::USE_CASE_DIAGRAM => agent(&mut h, "uml.association-class.add", serde_json::json!({ "from": desk, "to": loan })),
                    _ => agent(&mut h, "uml.package.add", serde_json::json!({ "name": "Stock", "parent": areas[n] })),
                })
                .collect();
            agent(&mut h, "view.select", serde_json::json!({ "ids": [] }));
            open_details(&mut h, kind);
            press(&mut h, OF);
            if kind == archforge_uml::USE_CASE_DIAGRAM {
                go_to(&mut h, "Desk → Loan (2)");
            } else {
                go_to(&mut h, "Stock");
                key(&mut h, Key::ArrowDown, Modifiers::NONE);
                go_to(&mut h, "Stock");
            }
            let before = chosen(&h);
            agent(&mut h, "element.remove", serde_json::json!({ "ids": [alike[removed]] }));
            h.run();
            assert_eq!(marked(&h).is_some(), removed == 0, "{kind}: {:?} is marked", marked(&h));
            key(&mut h, Key::Enter, Modifiers::NONE);
            let picked = if removed == 0 { Some(alike[1].clone()) } else { before };
            assert_eq!(chosen(&h), picked, "{kind}: {removed} of {alike:?} was removed");
        }
    }
}

#[test]
fn an_arrow_in_the_frame_of_a_change_goes_on_from_the_element_marked() {
    for kind in kinds() {
        for (arrow, to) in [(Key::ArrowDown, 4), (Key::ArrowUp, 2)] {
            for added in [true, false] {
                let (mut h, areas) = areas(kind);
                open_details(&mut h, kind);
                press(&mut h, OF);
                go_to(&mut h, "Area 3");
                let row = reached(&h).unwrap();
                if !added {
                    agent(&mut h, "element.remove", serde_json::json!({ "ids": [areas[0]] }));
                } else if kind == archforge_er::DIAGRAM_KIND {
                    continue;
                } else {
                    agent(&mut h, "uml.package.add", serde_json::json!({ "name": "Stock", "parent": areas[0] }));
                }
                quick(&mut h, &[&[(arrow, Modifiers::NONE)]]);
                let moved = |by: usize| if arrow == Key::ArrowDown { row + 1 + by } else { row - 1 + by };
                assert_eq!(reached(&h), Some(if added { moved(1) } else { moved(0) - 1 }), "{kind}, {arrow:?}, one added: {added}");
                key(&mut h, Key::Enter, Modifiers::NONE);
                assert_eq!(chosen(&h).as_ref(), Some(&areas[to]), "{kind}, {arrow:?}, one added: {added}");
            }
        }
    }
}

#[test]
fn the_projects_package_stays_chosen_as_an_agent_makes_it() {
    for kind in [archforge_uml::STRUCTURE_DIAGRAM, archforge_uml::USE_CASE_DIAGRAM] {
        for way in ["Enter", "held", "Escape", "list closed", "first step", "undone", "made again"] {
            let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
            let sales = |h: &mut Harness<'static, Shell>| agent(h, "uml.package.add", serde_json::json!({ "name": "Sales" }));
            open(&mut h, kind);
            if way == "first step" {
                sales(&mut h);
                h.run();
            }
            while step(&h) != Some(Step::Details) {
                press(&mut h, CONTINUE);
            }
            if !["first step", "list closed"].contains(&way) {
                press(&mut h, OF);
                assert_eq!(marked(&h).as_deref(), Some("Commerce platform"), "{kind}, {way}: the one row");
            }
            let button = |h: &mut Harness<'static, Shell>, pressed| {
                let pos = rect_of(h, &format!("{OF}.0")).center();
                h.event(Event::PointerMoved(pos));
                h.event(Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
                h.run();
            };
            if way == "held" {
                button(&mut h, true);
            }
            if way != "first step" {
                sales(&mut h);
                h.run();
            }
            for back in [true, false].into_iter().take(["undone", "made again"].iter().position(|w| *w == way).map_or(0, |n| n + 1)) {
                let session = h.state_mut().session.as_mut().unwrap();
                if back {
                    session.undo().unwrap()
                } else {
                    session.redo().unwrap()
                };
                h.run();
            }
            if reached(&h).is_some() {
                assert!(marked(&h).unwrap().starts_with("Commerce platform"), "{kind}, {way}: {:?} is marked", marked(&h));
            }
            match way {
                "Enter" | "undone" | "made again" => key(&mut h, Key::Enter, Modifiers::NONE),
                "held" => button(&mut h, false),
                "Escape" => key(&mut h, Key::Escape, Modifiers::NONE),
                _ => {}
            }
            assert!(!ids(&h).contains(&format!("{OF}.0")), "{kind}, {way}: the list is closed");
            let root = |h: &Harness<'static, Shell>| {
                let st = h.state().session.as_ref().unwrap().doc();
                archforge_uml::commands::root_package(st).map(|root| st.uuid(root).unwrap().to_string())
            };
            assert_eq!((chosen(&h).is_some(), chosen(&h)), (way != "undone", root(&h)), "{kind}, {way}");
            press(&mut h, CREATE);
            let st = h.state().session.as_ref().unwrap().doc();
            let of = st.get(st.by_uuid(h.state().canvas.active.unwrap()).unwrap(), archforge_diagram::diagram::ELEMENT).unwrap().as_ref();
            assert_eq!(of, archforge_uml::commands::root_package(st), "{kind}, {way}: what the diagram is of");
            let packages = archforge_uml::commands::all_packages(st).len();
            assert_eq!(packages, if way == "undone" { 1 } else { 2 }, "{kind}, {way}: the project's and the agent's alone");
        }
    }
}

#[test]
fn the_projects_package_stays_chosen_as_a_project_with_its_own_replaces_it() {
    let size = egui::vec2(1440.0, 900.0);
    let project = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        let root = archforge_uml::commands::root_package(st).map(|root| st.uuid(root).unwrap().to_string());
        (root, archforge_uml::commands::all_packages(st).len())
    };
    for kind in [archforge_uml::STRUCTURE_DIAGRAM, archforge_uml::USE_CASE_DIAGRAM] {
        for is_made in [false, true] {
            let mut h = workspace_harness(ThemeKind::Light, size);
            let mut other = workspace_of(Some(rows_now(&h)), ThemeKind::Light, size);
            agent(&mut other, "uml.package.add", serde_json::json!({ "name": "Billing" }));
            let theirs = project(&other).0.expect("the other project made its own");
            agent(&mut other, "uml.package.rename", serde_json::json!({ "package": theirs, "name": "Trading platform" }));
            if is_made {
                agent(&mut h, "uml.package.add", serde_json::json!({ "name": "Sales" }));
                agent(&mut h, "view.select", serde_json::json!({ "ids": [] }));
            }
            open_details(&mut h, kind);
            let ours = project(&h).0;
            assert_eq!((ours.is_some(), chosen(&h)), (is_made, ours.clone()), "{kind}, made: {is_made}: the project's is chosen");
            assert_ne!(ours.as_ref(), Some(&theirs), "{kind}, made: {is_made}: made separately");
            let shown = |h: &Harness<'static, Shell>| archforge_ui_egui::testing::said(h, OF).unwrap().0;
            assert!(shown(&h).contains("Commerce platform"), "{kind}, made: {is_made}: {}", shown(&h));
            let session = archforge_ui_egui::testing::build_session(h.state(), &rows_now(&other)).unwrap();
            archforge_ui_egui::testing::install_session(h.state_mut(), session, false);
            h.run();
            assert_eq!((refused(&h), chosen(&h)), (None, Some(theirs.clone())), "{kind}, made: {is_made}: nothing is asked");
            assert!(shown(&h).contains("Trading platform"), "{kind}, made: {is_made}: {}", shown(&h));
            press(&mut h, CREATE);
            assert!(h.state().diagrams.new.is_none(), "{kind}, made: {is_made}: {:?}", refused(&h));
            let st = h.state().session.as_ref().unwrap().doc();
            let of = st.get(st.by_uuid(h.state().canvas.active.unwrap()).unwrap(), archforge_diagram::diagram::ELEMENT).unwrap().as_ref();
            assert_eq!(of.map(|of| st.uuid(of).unwrap().to_string()), Some(theirs.clone()), "{kind}, made: {is_made}: what the diagram is of");
            assert_eq!(project(&h), (Some(theirs), 2), "{kind}, made: {is_made}: the two packages there alone");
        }
    }
}

#[test]
fn a_new_one_stays_a_new_one_as_an_agent_makes_another() {
    for kind in kinds() {
        let er = kind == archforge_er::DIAGRAM_KIND;
        let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
        let add = if er { "er.schema.add" } else { "uml.package.add" };
        if !er {
            agent(&mut h, add, serde_json::json!({ "name": "Sales" }));
        }
        let word = if er { "New schema" } else { "New package" };
        open_details(&mut h, kind);
        for round in 0..2 {
            press(&mut h, OF);
            go_to(&mut h, word);
            agent(&mut h, add, serde_json::json!({ "name": format!("Billing {round}") }));
            h.run();
            assert_eq!(marked(&h).as_deref(), Some(word), "{kind}, {round}");
            key(&mut h, Key::Enter, Modifiers::NONE);
            assert_eq!(chosen(&h), None, "{kind}, {round}: a new one is picked");
            agent(&mut h, add, serde_json::json!({ "name": format!("Till {round}") }));
            h.run();
            assert_eq!(chosen(&h), None, "{kind}, {round}: and stays so");
        }
    }
}

#[test]
fn a_press_held_over_a_change_picks_no_other_package_of_that_name() {
    for goes in [false, true] {
        let mut h = workspace(egui::vec2(1440.0, 900.0));
        let mut package = |params| super::use_case_contexts::run(&mut h, "uml.package.add", params);
        let parent = package(serde_json::json!({ "name": "Stock" }));
        let inner = package(serde_json::json!({ "name": "Desk", "parent": parent }));
        package(serde_json::json!({ "name": "Desk" }));
        let to = package(serde_json::json!({ "name": "Rooms" }));
        open_details(&mut h, archforge_uml::STRUCTURE_DIAGRAM);
        press(&mut h, OF);
        let desks =
            |h: &Harness<'static, Shell>| -> Vec<String> { owner_rows(h).into_iter().filter(|(_, said)| said == "Desk").map(|(id, _)| id).collect() };
        let [first, second] = desks(&h).try_into().expect("two of one name");
        let height = rect_of(&h, &first).height();
        assert_eq!(rect_of(&h, &second), rect_of(&h, &first).translate(egui::vec2(0.0, height)), "one under the other");
        let (pos, before) = (rect_of(&h, &first).center(), chosen(&h));
        let button = |h: &mut Harness<'static, Shell>, pressed| {
            h.event(Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            h.run();
        };
        h.event(Event::PointerMoved(pos));
        button(&mut h, true);
        if goes {
            super::use_case_contexts::run(&mut h, "element.remove", serde_json::json!({ "ids": [inner] }));
        } else {
            super::use_case_contexts::run(&mut h, "uml.package.move", serde_json::json!({ "package": inner, "to": to }));
        }
        assert!(desks(&h).contains(&first), "the other one stands there now");
        button(&mut h, false);
        assert_eq!(chosen(&h), if goes { before } else { Some(inner) }, "gone: {goes}");
    }
}

#[test]
fn a_refusal_goes_as_soon_as_the_name_is_corrected() {
    for kind in kinds() {
        for (typed, why) in [("", "Name the diagram"), ("Sales", "Sales")] {
            let mut h = details(kind);
            press(&mut h, OF);
            let (new, _) = owner_rows(&h).pop().unwrap();
            press(&mut h, &new);
            press(&mut h, NAME);
            key(&mut h, Key::A, Modifiers::COMMAND);
            key(&mut h, Key::Backspace, Modifiers::NONE);
            if !typed.is_empty() {
                h.event(Event::Text(typed.into()));
                h.run();
            }
            key(&mut h, Key::Enter, Modifiers::NONE);
            assert!(refused(&h).is_some_and(|r| r.contains(why)), "{kind}, {typed:?}: {:?}", refused(&h));
            assert!(ids(&h).iter().any(|id| id == "workspace.new-diagram.notice"), "{kind}, {typed:?}");
            key(&mut h, Key::End, Modifiers::NONE);
            if typed.is_empty() {
                h.event(Event::Text(" ".into()));
                h.run();
            }
            assert!(refused(&h).is_some(), "{kind}, {typed:?}: still refused");
            h.event(Event::Text("2".into()));
            h.run();
            assert_eq!(refused(&h), None, "{kind}, {typed:?}: corrected");
            assert!(!ids(&h).iter().any(|id| id == "workspace.new-diagram.notice"), "{kind}, {typed:?}: nor is it shown");
        }
    }
}

#[test]
fn a_refusal_does_not_come_back_once_what_it_names_is_gone() {
    for kind in kinds() {
        let mut h = details(kind);
        let pick = |h: &mut Harness<'static, Shell>, word: &str| {
            press(h, OF);
            let rows = owner_rows(h);
            let (row, _) =
                rows.iter().find(|(_, said)| said.split(" · ").next().is_some_and(|path| path.ends_with(word))).unwrap_or_else(|| panic!("{rows:?}"));
            press(h, row);
        };
        let new = if kind == archforge_er::DIAGRAM_KIND { "New schema" } else { "New package" };
        pick(&mut h, new);
        press(&mut h, NAME);
        key(&mut h, Key::A, Modifiers::COMMAND);
        h.event(Event::Text("Sales".into()));
        h.run();
        press(&mut h, CREATE);
        assert!(refused(&h).is_some_and(|why| why.contains("Sales")), "{kind}: {:?}", refused(&h));
        pick(&mut h, "Sales");
        let sales = chosen(&h).unwrap();
        super::use_case_contexts::run(&mut h, "element.remove", serde_json::json!({ "ids": [sales] }));
        if kind == archforge_uml::USE_CASE_DIAGRAM {
            pick(&mut h, new);
        }
        assert_eq!((chosen(&h), name(&h).as_str(), refused(&h)), (None, "Sales", None), "{kind}");
        press(&mut h, CREATE);
        assert_eq!((h.state().diagrams.new.is_none(), made(&h)), (true, 1), "{kind}");
    }
}

#[test]
fn a_refusal_stays_as_an_agent_makes_the_projects_package() {
    for kind in [archforge_uml::STRUCTURE_DIAGRAM, archforge_uml::USE_CASE_DIAGRAM] {
        let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
        open_details(&mut h, kind);
        press(&mut h, NAME);
        key(&mut h, Key::A, Modifiers::COMMAND);
        key(&mut h, Key::Backspace, Modifiers::NONE);
        press(&mut h, CREATE);
        assert_eq!((refused(&h).as_deref(), chosen(&h)), (Some("Name the diagram"), None), "{kind}");
        agent(&mut h, "uml.package.add", serde_json::json!({ "name": "Sales" }));
        h.run();
        assert!(chosen(&h).is_some(), "{kind}: it is made");
        assert_eq!((name(&h).as_str(), refused(&h).as_deref()), ("", Some("Name the diagram")), "{kind}");
    }
}

type Left = (Option<(Step, Option<Field>)>, usize);

#[test]
fn a_press_right_after_tab_or_shift_tab_is_the_control_reached_ones() {
    let on_details = [NAME, OF, BACK, CREATE, CANCEL];
    for kind in kinds() {
        let typed = !SCREENS.kinds().iter().find(|k| k.kind() == kind).unwrap().types().is_empty();
        let before = if typed { Step::Type } else { Step::Kind };
        let left_by = |id: &str, pressed: Key| -> Left {
            match id {
                NAME if pressed == Key::Space => (Some((Step::Details, None)), 0),
                OF => (Some((Step::Details, Some(Field::Owner))), 0),
                BACK => (Some((before, None)), 0),
                CANCEL => (None, 0),
                _ => (None, 1),
            }
        };
        let left = |h: &Harness<'static, Shell>| -> Left { (h.state().diagrams.new.as_ref().map(|n| (n.step, n.menu)), made(h)) };
        for (i, from) in on_details.iter().enumerate() {
            for back in [false, true] {
                for pressed in [Key::Enter, Key::Space] {
                    for in_one in [true, false] {
                        let to = on_details[(i + if back { 4 } else { 1 }) % 5];
                        let mut h = details(kind);
                        focus(&mut h, from);
                        h.run();
                        let tab = (Key::Tab, if back { SHIFT } else { Modifiers::NONE });
                        let press = (pressed, Modifiers::NONE);
                        if in_one {
                            quick(&mut h, &[&[tab, press]]);
                        } else {
                            quick(&mut h, &[&[tab], &[press]]);
                        }
                        let at = format!("{kind}: {pressed:?} from {from} to {to}, in one frame: {in_one}");
                        assert_eq!(left(&h), left_by(to, pressed), "{at}");
                        if (to, pressed) == (NAME, Key::Space) {
                            assert!(name(&h).contains(' '), "{at}: typed, {:?}", name(&h));
                        }
                    }
                }
            }
        }
        let mut h = details(kind);
        key(&mut h, Key::End, Modifiers::NONE);
        let before = name(&h);
        h.input_mut().events.push(Event::Text("x".into()));
        quick(&mut h, &[&[(Key::Tab, Modifiers::NONE), (Key::Space, Modifiers::NONE)]]);
        assert_eq!((name(&h), left(&h)), (format!("{before}x"), left_by(OF, Key::Space)), "{kind}");
        let mut h = details(kind);
        quick(&mut h, &[&[(Key::Enter, Modifiers::NONE), (Key::Tab, Modifiers::NONE)]]);
        assert_eq!(left(&h), left_by(CREATE, Key::Enter), "{kind}");
        for on_types in [false, true] {
            if on_types && !typed {
                continue;
            }
            let after = if !on_types && typed { Step::Type } else { Step::Details };
            let steps: [(&str, Option<Step>); 2] = [(CANCEL, Some(after)), (CONTINUE, if on_types { Some(Step::Kind) } else { None })];
            for (from, left) in steps {
                for pressed in [Key::Enter, Key::Space] {
                    let mut h = workspace(egui::vec2(1440.0, 900.0));
                    open(&mut h, kind);
                    if on_types {
                        press(&mut h, CONTINUE);
                    }
                    focus(&mut h, from);
                    h.run();
                    quick(&mut h, &[&[(Key::Tab, SHIFT), (pressed, Modifiers::NONE)]]);
                    if let Some(left) = left {
                        assert_eq!(step(&h), Some(left), "{kind}: {pressed:?} back from {from}, on the types: {on_types}");
                    } else {
                        let last = SCREENS.kinds().last().unwrap().kind();
                        assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.kind), Some(last), "{kind}: {pressed:?} on the last card");
                    }
                }
            }
        }
    }
}

fn tab_to(h: &mut Harness<'static, Shell>, id: &str) {
    for _ in 0..20 {
        if keyboard(h).as_deref() == Some(id) {
            return;
        }
        key(h, Key::Tab, Modifiers::NONE);
    }
    panic!("Tab never comes to {id}");
}

type WayIn = (&'static str, fn(&mut Harness<'static, Shell>, &str));

fn group_add(h: &mut Harness<'static, Shell>, kind: &str) -> String {
    a_while_later(h);
    h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
    h.run();
    format!("workspace.diagrams.group.{kind}.add")
}

fn press_by_key(h: &mut Harness<'static, Shell>, id: &str, pressed: Key) {
    focus(h, id);
    h.run();
    key(h, pressed, Modifiers::NONE);
}

fn chosen_card(h: &Harness<'static, Shell>) -> String {
    let n = h.state().diagrams.new.as_ref().expect("the dialog is open");
    if n.step == Step::Kind {
        format!("workspace.new-diagram.type.{}", n.kind)
    } else {
        format!("workspace.new-diagram.diagram-type.{}", n.ty.expect("a kind with types"))
    }
}

fn double_click_card(h: &mut Harness<'static, Shell>, id: &str) {
    for _ in 0..60 {
        h.step();
    }
    let at = rect_of(h, id).center();
    double_click(h, at);
}

const WAYS_IN: [WayIn; 8] = [
    ("a click on the group's +, and Continue", |h, kind| {
        let add = group_add(h, kind);
        press(h, &add);
        if step(h) == Some(Step::Type) {
            press(h, CONTINUE);
        }
    }),
    ("a click on the group's +, and a double click on a type's card", |h, kind| {
        let add = group_add(h, kind);
        press(h, &add);
        if step(h) == Some(Step::Type) {
            double_click_card(h, &chosen_card(h));
        }
    }),
    ("Enter on the group's +", |h, kind| {
        let add = group_add(h, kind);
        press_by_key(h, &add, Key::Enter);
        if step(h) == Some(Step::Type) {
            key(h, Key::Enter, Modifiers::NONE);
        }
    }),
    ("Space on the group's +, and on Continue", |h, kind| {
        let add = group_add(h, kind);
        press_by_key(h, &add, Key::Space);
        if step(h) == Some(Step::Type) {
            tab_to(h, CONTINUE);
            key(h, Key::Space, Modifiers::NONE);
        }
    }),
    ("clicks on the cards and Continue", |h, kind| open_details(h, kind)),
    ("double clicks on the cards", |h, kind| {
        press(h, "workspace.tabs.add");
        double_click_card(h, &format!("workspace.new-diagram.type.{kind}"));
        if step(h) == Some(Step::Type) {
            double_click_card(h, &chosen_card(h));
        }
    }),
    ("the arrows and Enter on the cards", |h, kind| {
        press_by_key(h, "workspace.tabs.add", Key::Enter);
        for _ in kinds() {
            key(h, Key::ArrowLeft, Modifiers::NONE);
        }
        for _ in kinds().take_while(|k| *k != kind) {
            key(h, Key::ArrowRight, Modifiers::NONE);
        }
        key(h, Key::Enter, Modifiers::NONE);
        if step(h) == Some(Step::Type) {
            key(h, Key::Enter, Modifiers::NONE);
        }
    }),
    ("Tab and Space on the cards and Continue", |h, kind| {
        press_by_key(h, "workspace.tabs.add", Key::Space);
        tab_to(h, &format!("workspace.new-diagram.type.{kind}"));
        key(h, Key::Space, Modifiers::NONE);
        for _ in 0..2 {
            if step(h) != Some(Step::Details) {
                tab_to(h, CONTINUE);
                key(h, Key::Space, Modifiers::NONE);
            }
        }
    }),
];

#[test]
fn the_name_has_the_keyboard_whichever_way_the_details_open() {
    for kind in kinds() {
        for (how, way) in WAYS_IN {
            let mut h = workspace(egui::vec2(1440.0, 900.0));
            for time in ["first", "second"] {
                let at = format!("{kind}: {how}, the {time} time");
                way(&mut h, kind);
                assert_eq!((step(&h), keyboard(&h).as_deref()), (Some(Step::Details), Some(NAME)), "{at}");
                let given = name(&h);
                for typed in [" ", "B", "2"] {
                    h.event(Event::Text(typed.into()));
                    h.step();
                }
                assert_eq!(name(&h), format!("{given} B2"), "{at}");
                let before = made(&h);
                if time == "first" {
                    key(&mut h, Key::Escape, Modifiers::NONE);
                    assert_eq!((step(&h), made(&h)), (None, before), "{at}: Escape");
                } else {
                    key(&mut h, Key::Enter, Modifiers::NONE);
                    assert_eq!((step(&h), made(&h)), (None, before + 1), "{at}: Enter");
                }
            }
        }
    }
}

#[test]
fn what_is_typed_goes_on_at_the_end_of_a_name_the_dialog_changed() {
    let start = |kind: &str| {
        let mut h = workspace(egui::vec2(1440.0, 900.0));
        archforge_ui_egui::testing::run(h.state_mut(), "uml.package.add", serde_json::json!({ "name": "HR" })).unwrap();
        let sales = package_named(&h, "Sales");
        archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [sales] })).unwrap();
        h.run();
        open_details(&mut h, kind);
        h
    };
    let goes_on = |h: &mut Harness<'static, Shell>, at: &str| {
        assert_eq!((step(h), keyboard(h).as_deref()), (Some(Step::Details), Some(NAME)), "{at}");
        let given = name(h);
        for typed in [" ", "2"] {
            h.event(Event::Text(typed.into()));
            h.step();
        }
        assert_eq!(name(h), format!("{given} 2"), "{at}");
    };
    let to_details = |h: &mut Harness<'static, Shell>| {
        while step(h) != Some(Step::Details) {
            press(h, CONTINUE);
        }
    };
    for kind in kinds() {
        let mut h = start(kind);
        press(&mut h, OF);
        let rows = owner_rows(&h).len();
        let mut given = std::collections::BTreeSet::new();
        for (row, before) in (0..rows).flat_map(|row| ["nothing", "the name emptied", "a refusal"].map(|before| (row, before))) {
            for by_key in [true, false] {
                let mut h = start(kind);
                let at = format!("{kind}, row {row}, after {before}, by key: {by_key}");
                if before != "nothing" {
                    key(&mut h, Key::A, Modifiers::COMMAND);
                    key(&mut h, Key::Backspace, Modifiers::NONE);
                }
                if before == "a refusal" {
                    key(&mut h, Key::Enter, Modifiers::NONE);
                    assert!(refused(&h).is_some(), "{at}");
                    goes_on(&mut h, &at);
                    key(&mut h, Key::A, Modifiers::COMMAND);
                    key(&mut h, Key::Backspace, Modifiers::NONE);
                }
                if by_key {
                    key(&mut h, Key::Tab, Modifiers::NONE);
                    key(&mut h, Key::Enter, Modifiers::NONE);
                    while reached(&h) != Some(row) {
                        key(&mut h, Key::ArrowDown, Modifiers::NONE);
                    }
                    key(&mut h, Key::Enter, Modifiers::NONE);
                    key(&mut h, Key::Tab, SHIFT);
                } else {
                    press(&mut h, OF);
                    press(&mut h, &format!("{OF}.{row}"));
                    press(&mut h, BACK);
                    to_details(&mut h);
                }
                given.insert(name(&h));
                goes_on(&mut h, &at);
            }
        }
        if kind == archforge_uml::USE_CASE_DIAGRAM {
            assert!(["Billing", "HR", "Sales"].iter().all(|n| given.contains(*n)) && given.len() == rows, "{given:?}");
        }
        for other in kinds() {
            let mut h = start(kind);
            while step(&h) != Some(Step::Kind) {
                press(&mut h, BACK);
            }
            press(&mut h, &format!("workspace.new-diagram.type.{other}"));
            to_details(&mut h);
            goes_on(&mut h, &format!("{kind}, then {other}"));
        }
        let mut h = start(kind);
        key(&mut h, Key::Home, Modifiers::NONE);
        key(&mut h, Key::Escape, Modifiers::NONE);
        let billing = package_named(&h, "Billing");
        archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [billing] })).unwrap();
        open_details(&mut h, kind);
        goes_on(&mut h, &format!("{kind}, opened again"));
    }
}

#[test]
fn undo_in_the_name_knows_nothing_of_the_dialog_before() {
    let undo = |h: &mut Harness<'static, Shell>| key(h, Key::Z, Modifiers::COMMAND);
    let retype = |h: &mut Harness<'static, Shell>, text: &str| {
        key(h, Key::A, Modifiers::COMMAND);
        h.event(Event::Text(text.into()));
        for _ in 0..90 {
            h.step();
        }
    };
    for kind in kinds() {
        for closing in ["Cancel", "Escape", "Create"] {
            let mut h = details(kind);
            let given = name(&h);
            retype(&mut h, "Forgotten");
            retype(&mut h, "Gone");
            undo(&mut h);
            assert_eq!(name(&h), "Forgotten", "{kind}: undo in the dialog itself");
            match closing {
                "Cancel" => press(&mut h, CANCEL),
                "Escape" => key(&mut h, Key::Escape, Modifiers::NONE),
                _ => press(&mut h, CREATE),
            }
            assert_eq!(step(&h), None, "{kind}");
            open_details(&mut h, kind);
            let start = name(&h);
            for _ in 0..3 {
                undo(&mut h);
                assert_eq!(name(&h), start, "{kind}: after {closing}");
            }
            assert_eq!(start, given, "{kind}: the name it opens with");
            retype(&mut h, "Kept");
            press(&mut h, BACK);
            press(&mut h, CONTINUE);
            undo(&mut h);
            assert_eq!(name(&h), start, "{kind}: undo reaches over Back");
        }
    }
}

fn heard(h: &Harness<'static, Shell>, id: &str) -> Option<(egui::accesskit::Role, String, Option<String>)> {
    use egui_kittest::kittest::NodeT;
    let node = archforge_ui_egui::widgets::egui_id(id).accesskit_id();
    let found = h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == node)?;
    let node = found.accesskit_node();
    Some((node.role(), node.label().or_else(|| node.value()).unwrap_or_default(), node.description()))
}

#[test]
fn a_screen_reader_hears_the_step_and_what_each_card_shows() {
    use egui::accesskit::Role;
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        for kind in SCREENS.kinds() {
            archforge_ui_egui::i18n::set_language(lang.code);
            let mut h = workspace(egui::vec2(1440.0, 900.0));
            h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            h.state_mut().state.language = lang.code.into();
            h.run();
            let hears = |h: &Harness<'static, Shell>, cards: Vec<(String, String, String)>| {
                let at = format!("{} {} {:?}", lang.code, kind.kind(), step(h));
                let (role, line, _) = heard(h, "workspace.new-diagram.step").unwrap_or_else(|| panic!("{at}: nothing says the step"));
                assert_eq!(role, Role::Label, "{at}");
                assert!(line.contains(" · ") && painted(h).contains(&line), "{at}: {line:?} is what the window shows");
                for (id, word, sentence) in cards {
                    assert_eq!(heard(h, &id), Some((Role::RadioButton, word, Some(sentence))), "{at}");
                }
            };
            open(&mut h, kind.kind());
            let cards = SCREENS.kinds().iter().map(|k| (format!("workspace.new-diagram.type.{}", k.kind()), k.word(), k.description()));
            hears(&h, cards.collect());
            press(&mut h, CONTINUE);
            if step(&h) == Some(Step::Type) {
                let cards = kind.types().iter();
                hears(&h, cards.map(|t| (format!("workspace.new-diagram.diagram-type.{}", t.key), (t.word)(), (t.description)())).collect());
                press(&mut h, CONTINUE);
            }
            assert_eq!(step(&h), Some(Step::Details));
            hears(&h, vec![]);
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn every_button_shows_its_whole_word_in_every_language() {
    use archforge_ui_egui::i18n::tr;
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        for size in [egui::vec2(1440.0, 900.0), egui::vec2(640.0, 400.0)] {
            for kind in kinds() {
                archforge_ui_egui::i18n::set_language(lang.code);
                let mut h = workspace(size);
                h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
                h.state_mut().state.language = lang.code.into();
                archforge_ui_egui::diagrams::open_new(h.state_mut());
                h.state_mut().diagrams.new.as_mut().unwrap().kind = kind;
                h.run();
                loop {
                    let shown = step(&h);
                    let at = format!("{} {size:?} {kind} {shown:?}", lang.code);
                    let words = [(BACK, tr("Back")), (CONTINUE, tr("Continue")), (CREATE, tr("Create")), (CANCEL, tr("Cancel"))];
                    let (drawn, cut, texts) = (ids(&h), cut_short(&h), text_boxes(&h));
                    let there: Vec<(egui::Rect, String)> =
                        words.into_iter().filter(|(id, _)| drawn.iter().any(|d| d == id)).map(|(id, word)| (rect_of(&h, id), word)).collect();
                    assert_eq!(there.len(), if shown == Some(Step::Kind) { 2 } else { 3 }, "{at}: {drawn:?}");
                    for (i, (b, word)) in there.iter().enumerate() {
                        assert!(!cut.contains(word), "{at}: {word} is cut short");
                        let inside = |r: &egui::Rect| b.shrink2(egui::vec2(8.0, 0.0)).contains_rect(*r);
                        assert!(texts.iter().any(|(t, r)| t == word && inside(r)), "{at}: {word} inside {b:?}, {texts:?}");
                        assert!(there[i + 1..].iter().all(|(o, _)| !o.intersects(*b)), "{at}: {there:?}");
                        assert!(egui::Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(*b), "{at}: {word} at {b:?}");
                    }
                    if shown == Some(Step::Details) {
                        break;
                    }
                    press(&mut h, CONTINUE);
                }
            }
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn a_refusal_shows_whole_in_every_language() {
    use archforge_ui_egui::i18n::{LANGUAGES, set_language};
    let long = "Order management and fulfilment of the wholesale and retail branches";
    for lang in LANGUAGES {
        for kind in kinds() {
            let mut h = workspace(egui::vec2(1440.0, 900.0));
            h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            for cmd in ["uml.package.add", "er.schema.add"] {
                archforge_ui_egui::testing::run(h.state_mut(), cmd, serde_json::json!({ "name": long })).unwrap();
            }
            h.state_mut().state.language = lang.code.into();
            h.run();
            open_details(&mut h, kind);
            press(&mut h, OF);
            let (new, _) = owner_rows(&h).pop().unwrap();
            press(&mut h, &new);
            let mut lines = Vec::new();
            for typed in ["", long] {
                h.state_mut().diagrams.new.as_mut().unwrap().name = typed.into();
                h.run();
                press(&mut h, CREATE);
                h.run();
                let why = refused(&h).unwrap_or_else(|| panic!("{}, {kind}, {typed:?}: refused", lang.code));
                assert!(why.contains(typed), "{}, {kind}: {why}", lang.code);
                assert!(!cut_short(&h).contains(&why), "{}, {kind}: cut short: {why}", lang.code);
                let notice = rect_of(&h, "workspace.new-diagram.notice");
                assert!(notice.top() > rect_of(&h, OF).bottom() && notice.bottom() < rect_of(&h, CREATE).top(), "{}, {kind}: {notice:?}", lang.code);
                lines.push(notice.height());
            }
            assert!(lines[0] == 24.0 && lines[1] > 24.0, "{}, {kind}: one line, then more: {lines:?}", lang.code);
        }
    }
    set_language("en");
}

#[test]
fn a_refusal_leaves_the_buttons_in_a_small_window() {
    let long: String = "Order management and fulfilment of every branch ".chars().cycle().take(127).chain(['s']).collect();
    for size in [egui::vec2(640.0, 400.0), egui::vec2(427.0, 267.0), egui::vec2(320.0, 200.0)] {
        for kind in kinds() {
            let mut h = workspace(egui::vec2(1440.0, 900.0));
            for cmd in ["uml.package.add", "er.schema.add"] {
                archforge_ui_egui::testing::run(h.state_mut(), cmd, serde_json::json!({ "name": long })).unwrap();
            }
            open_details(&mut h, kind);
            press(&mut h, OF);
            let (new, _) = owner_rows(&h).pop().unwrap();
            press(&mut h, &new);
            h.state_mut().diagrams.new.as_mut().unwrap().name = long.clone();
            h.run();
            press(&mut h, CREATE);
            h.set_size(size);
            h.run();
            h.run();
            let why = refused(&h).unwrap_or_else(|| panic!("{size:?}, {kind}: refused"));
            let notice = rect_of(&h, "workspace.new-diagram.notice");
            let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            for id in [BACK, CANCEL, CREATE] {
                let b = rect_of(&h, id);
                assert!(window.contains_rect(b) && b.top() > notice.bottom(), "{size:?}, {kind}: {id} at {b:?}, under {notice:?}");
            }
            assert_eq!(cut_short(&h).contains(&why), size.y < 400.0, "{size:?}, {kind}: whole where there is room");
            let said = heard(&h, "workspace.new-diagram.notice").map(|(role, words, _)| (role, words));
            assert_eq!(said, Some((egui::accesskit::Role::Status, why.clone())), "{size:?}, {kind}: said whole");
            h.hover_at(notice.center());
            h.run_steps(60);
            let shown = text_boxes(&h).iter().filter(|(t, _)| *t == why).count();
            assert_eq!(shown, if size.y < 400.0 { 2 } else { 1 }, "{size:?}, {kind}: the tooltip says one that is cut");
        }
    }
}

#[test]
fn no_card_cuts_a_word_short_in_any_language() {
    use archforge_ui_egui::i18n::{LANGUAGES, set_language};
    let mut wrong = Vec::new();
    for lang in LANGUAGES {
        for kind in kinds() {
            let mut h = workspace(egui::vec2(1440.0, 900.0));
            h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            h.state_mut().state.language = lang.code.into();
            h.run();
            let behind = cut_short(&h);
            archforge_ui_egui::diagrams::open_new(h.state_mut());
            h.state_mut().diagrams.new.as_mut().unwrap().kind = kind;
            h.run();
            while step(&h) != Some(Step::Details) {
                let cut: Vec<String> = cut_short(&h).into_iter().filter(|t| !behind.contains(t)).collect();
                if !cut.is_empty() {
                    wrong.push(format!("{}, {kind}, {:?}: {cut:?}", lang.code, step(&h)));
                }
                press(&mut h, CONTINUE);
            }
        }
    }
    set_language("en");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
