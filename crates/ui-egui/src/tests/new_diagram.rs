use super::*;

mod context;
mod gone;
mod keys;
mod list;

struct OutlineKind {
    kind: &'static str,
    told_apart: bool,
}

static OUTLINE_KIND: OutlineKind = OutlineKind { kind: archforge_notations::fake::OUTLINE, told_apart: false };

static OUTLINE_APART: OutlineKind = OutlineKind { kind: archforge_notations::fake::OUTLINE, told_apart: true };

static OUTLINE_THEN_SKETCH: &[&dyn crate::kinds::DiagramKind] = &[&OUTLINE_KIND, &SketchKind(SKETCH)];

static SKETCH_THEN_OUTLINE: &[&dyn crate::kinds::DiagramKind] = &[&SketchKind(SKETCH), &OUTLINE_KIND];

static APART_THEN_SKETCH: &[&dyn crate::kinds::DiagramKind] = &[&OUTLINE_APART, &SketchKind(SKETCH)];
static SKETCH_THEN_APART: &[&dyn crate::kinds::DiagramKind] = &[&SketchKind(SKETCH), &OUTLINE_APART];

static UNKNOWN_OUTLINE: &[&dyn crate::kinds::DiagramKind] = &[&OutlineKind { kind: "test.unknown", told_apart: false }];

impl crate::kinds::DiagramKind for OutlineKind {
    fn kind(&self) -> &'static str {
        self.kind
    }
    fn tools(&self) -> &'static [archforge_shell_api::kinds::KindTool] {
        &[]
    }
    fn menu_rows(&self) -> &'static [&'static [crate::kinds::ModelRow]] {
        &[]
    }
    fn word(&self) -> String {
        "Outline".into()
    }
    fn icon(&self) -> &'static crate::ux::Icon {
        &crate::ux::icons::TABLE
    }
    fn group_word(&self) -> String {
        "Outlines".into()
    }
    fn description(&self) -> String {
        "An outline of a package".into()
    }
    fn new_word(&self) -> String {
        "New outline".into()
    }
    fn owner_word(&self) -> String {
        "Context".into()
    }
    fn new_owner(&self) -> String {
        "New package".into()
    }
    fn owners(&self, store: &archforge_mof::Store) -> Vec<archforge_mof::Obj> {
        let packages = sketch_packages(store).into_iter();
        if self.told_apart { packages.flat_map(|p| std::iter::once(p).chain(sketch_classes(store, p))).collect() } else { packages.collect() }
    }
    fn owner_of(&self, store: &archforge_mof::Store, selected: archforge_mof::Obj) -> Option<archforge_mof::Obj> {
        if self.told_apart && self.owners(store).contains(&selected) { Some(selected) } else { sketch_package_of(store, Some(selected)) }
    }
    fn owner_face(&self) -> Option<fn(&archforge_mof::Store, archforge_mof::Obj) -> archforge_shell_api::kinds::OwnerFace> {
        self.told_apart.then_some(|store, o| {
            let class = store.class_of(o).ok() == Some(archforge_mof::toy::CLASS);
            let (icon, word) = if class { (&crate::ux::icons::TABLE, "Class") } else { (&crate::ux::icons::FOLDER, "Package") };
            archforge_shell_api::kinds::OwnerFace { icon, word: word.into() }
        })
    }
    fn owner_gone(&self, called: &str) -> Option<crate::kinds::OwnerGone> {
        let why = format!("{called} was removed. Choose another context.");
        self.told_apart.then(|| crate::kinds::OwnerGone { ask: "Choose a context".into(), why })
    }
    fn add_owner(&self, _: &mut crate::cx::Ctx, _: &str) -> Result<String, String> {
        Err("the outline's package is made with its diagram".into())
    }
    fn new_owner_command(&self, _: &archforge_mof::Store, name: &str) -> Option<(&'static str, serde_json::Value)> {
        Some(("sketch.package.add", serde_json::json!({ "name": name })))
    }
    fn name_follows_owner(&self) -> bool {
        true
    }
    fn takes_part(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> bool {
        false
    }
    fn place(&self, _: &mut crate::cx::Ctx, _: &'static str, _: archforge_mof::Obj, _: f64, _: f64) {}
    fn connect(&self, _: &mut crate::cx::Ctx, _: &'static str, _: archforge_mof::Obj, _: archforge_mof::Uuid, _: archforge_mof::Uuid) {}
    fn connect_to_new(&self, _: &mut crate::cx::Ctx, _: &'static str, _: archforge_mof::Obj, _: archforge_mof::Uuid, _: f64, _: f64) {}
    fn rename(&self, _: &mut crate::cx::Ctx, _: archforge_mof::Uuid, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn open(&self, _: &mut crate::cx::Ctx, _: archforge_mof::Uuid, _: Option<usize>) {}
    fn menu(&self, _: &archforge_mof::Store, _: archforge_mof::Obj, _: bool) -> Option<Vec<crate::kinds::MenuRow>> {
        None
    }
}

fn with_packages(theme: ThemeKind, kinds: &'static [&'static dyn crate::kinds::DiagramKind], packages: &[&str]) -> Harness<'static, Shell> {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    h.state_mut().kinds = kinds;
    for name in packages {
        h.state_mut().session.as_mut().unwrap().execute("sketch.package.add", &serde_json::json!({ "name": name })).unwrap();
    }
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
    h.run();
    h
}

fn run_in(h: &mut Harness<'static, Shell>, cmd: &str, params: serde_json::Value) {
    h.state_mut().session.as_mut().unwrap().execute(cmd, &params).unwrap();
}

fn to_details(h: &mut Harness<'static, Shell>) {
    click_id(h, "workspace.tabs.add");
    click_id(h, "workspace.new-diagram.continue");
    assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.step), Some(crate::diagrams::Step::Details));
}

fn pick_owner(h: &mut Harness<'static, Shell>, n: usize) {
    click_id(h, "workspace.new-diagram.schema");
    click_id(h, &format!("workspace.new-diagram.schema.{n}"));
}

fn reached(h: &Harness<'static, Shell>) -> Option<usize> {
    h.state().diagrams.new.as_ref()?.owners.menu.reached.as_ref().filter(|(of, _)| of == "workspace.new-diagram.schema").map(|(_, i)| *i)
}

fn type_name(h: &mut Harness<'static, Shell>, text: &str) {
    click_id(h, "workspace.new-diagram.name");
    key(h, egui::Key::A, egui::Modifiers::COMMAND);
    if text.is_empty() {
        key(h, egui::Key::Backspace, egui::Modifiers::NONE);
    } else {
        h.event(egui::Event::Text(text.into()));
        h.run();
    }
}

fn name(h: &Harness<'static, Shell>) -> String {
    h.state().diagrams.new.as_ref().expect("the dialog is open").name.clone()
}

fn made(h: &Harness<'static, Shell>) -> (Vec<String>, Vec<String>) {
    let store = h.state().session.as_ref().unwrap().doc();
    let diagrams = store
        .alive()
        .filter(|o| store.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM))
        .map(|d| store.get(d, archforge_diagram::diagram::NAME).unwrap().as_str().unwrap_or_default().to_string())
        .collect();
    (sketch_packages(store).into_iter().map(|o| archforge_core::name_of(store, o)).collect(), diagrams)
}

fn names(packages: &[&str], diagrams: &[&str]) -> (Vec<String>, Vec<String>) {
    let all = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    (all(packages), all(diagrams))
}

#[test]
fn create_makes_the_package_and_the_diagram_in_one_undo_step() {
    for (theme, by_enter) in [(ThemeKind::Light, false), (ThemeKind::Dark, true)] {
        let mut h = with_packages(theme, OUTLINE_THEN_SKETCH, &["Sales"]);
        let before = h.state().session.as_ref().unwrap().undo_label().map(str::to_string);
        to_details(&mut h);
        pick_owner(&mut h, 1);
        type_name(&mut h, "Billing");
        if by_enter {
            key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        } else {
            click_id(&mut h, "workspace.new-diagram.create");
        }
        assert!(h.state().diagrams.new.is_none(), "{theme:?}: {:?}", h.state().diagrams.new);
        assert_eq!(made(&h), names(&["Sales", "Billing"], &["Billing"]), "{theme:?}");
        let store = h.state().session.as_ref().unwrap().doc();
        let open = store.by_uuid(h.state().canvas.active.expect("it opens at once")).unwrap();
        let of = store.get(open, archforge_diagram::diagram::ELEMENT).unwrap().as_ref().unwrap();
        assert_eq!(archforge_core::name_of(store, of), "Billing", "{theme:?}: of the new package");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!(made(&h), names(&["Sales"], &[]), "{theme:?}: one undo takes both back");
        assert_eq!(h.state().session.as_ref().unwrap().undo_label().map(str::to_string), before, "{theme:?}: and nothing before them");
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        h.run();
        assert_eq!(made(&h), names(&["Sales", "Billing"], &["Billing"]), "{theme:?}: one redo brings both back");
    }
}

#[test]
fn a_refused_create_leaves_nothing_behind() {
    for (kinds, typed, why) in [(OUTLINE_THEN_SKETCH, "Sales", "Sales"), (UNKNOWN_OUTLINE, "Billing", "test.unknown")] {
        let mut h = with_packages(ThemeKind::Light, kinds, &["Sales"]);
        let state = |h: &Harness<'static, Shell>| {
            let s = h.state().session.as_ref().unwrap();
            (made(h), s.undo_label().map(str::to_string), s.revision())
        };
        let before = state(&h);
        to_details(&mut h);
        pick_owner(&mut h, 1);
        type_name(&mut h, typed);
        click_id(&mut h, "workspace.new-diagram.create");
        let refused = h.state().diagrams.new.as_ref().and_then(|n| n.refusal().map(str::to_string)).expect("refused, and the dialog stays");
        assert!(refused.contains(why), "{refused}");
        assert_eq!(state(&h), before, "{typed}: nothing made");
        assert_eq!(name(&h), typed, "the name kept");
    }
}

#[test]
fn the_name_follows_the_package_until_one_is_typed() {
    let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales", "Billing"]);
    to_details(&mut h);
    assert_eq!(name(&h), "Sales", "the first package's");
    pick_owner(&mut h, 1);
    assert_eq!(name(&h), "Billing");
    pick_owner(&mut h, 2);
    assert_eq!(name(&h), "Diagram 1", "a new package has no name yet");
    pick_owner(&mut h, 0);
    assert_eq!(name(&h), "Sales");
    type_name(&mut h, "Billing");
    pick_owner(&mut h, 1);
    pick_owner(&mut h, 0);
    assert_eq!(name(&h), "Billing", "typed, though it is a package's name");
    click_id(&mut h, "workspace.new-diagram.back");
    click_id(&mut h, "workspace.new-diagram.continue");
    assert_eq!((name(&h).as_str(), h.state().diagrams.new.as_ref().unwrap().of.element()), ("Billing", owner_named(&h, "Sales")), "Back keeps both");
    type_name(&mut h, "");
    pick_owner(&mut h, 1);
    assert_eq!(name(&h), "Billing", "emptied, it follows again");
    pick_owner(&mut h, 0);
    assert_eq!(name(&h), "Sales");
}

#[test]
fn a_key_that_changes_nothing_types_nothing() {
    use egui::{Event, ImeEvent, Key, Modifiers};
    let compose = |text: &str| Event::Ime(ImeEvent::Preedit { text: text.into(), active_range_chars: None });
    let commit = |text: &str| Event::Ime(ImeEvent::Commit(text.into()));
    let press = |key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    let all = Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    let cases: [(&str, Vec<Event>, &str); 9] = [
        ("Backspace at its start", vec![press(Key::Home), press(Key::Backspace)], "Billing"),
        ("Delete at its end", vec![press(Key::End), press(Key::Delete)], "Billing"),
        ("called off by an empty composition", vec![press(Key::End), compose("´"), compose("é"), compose("")], "Billing"),
        ("called off by an empty commit", vec![press(Key::End), compose("´"), compose("é"), commit("")], "Billing"),
        ("a letter", vec![press(Key::End), Event::Text("!".into())], "Sales!"),
        ("a letter taken out", vec![press(Key::End), press(Key::Backspace)], "Sale"),
        ("composed", vec![press(Key::End), compose("´"), compose("é"), commit("é")], "Salesé"),
        ("composed over it, the same", vec![all.clone(), compose("Sales"), commit("Sales")], "Sales"),
        ("typed over it, the same", vec![all, Event::Text("Sales".into())], "Sales"),
    ];
    for (what, events, wanted) in cases {
        let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales", "Billing"]);
        to_details(&mut h);
        assert_eq!(name(&h), "Sales");
        for event in events {
            h.event(event);
            h.run();
        }
        pick_owner(&mut h, 1);
        assert_eq!(name(&h), wanted, "{what}");
    }
    let long = "n".repeat(archforge_diagram::rules::MAX_NAME);
    let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &[&long, "Billing"]);
    to_details(&mut h);
    h.event(Event::Text("!".into()));
    h.run();
    assert_eq!(name(&h), long);
    pick_owner(&mut h, 1);
    assert_eq!(name(&h), "Billing", "a letter without room");
}

fn owner_named(h: &Harness<'static, Shell>, name: &str) -> Option<archforge_mof::Uuid> {
    let store = h.state().session.as_ref().unwrap().doc();
    sketch_packages(store).into_iter().find(|o| archforge_core::name_of(store, *o) == name).and_then(|o| store.uuid(o).ok())
}

#[test]
fn the_dialog_starts_with_the_selections_package() {
    let mut h = with_packages(ThemeKind::Light, SKETCH_THEN_OUTLINE, &["Sales", "Billing"]);
    let billing = owner_named(&h, "Billing").unwrap();
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [billing.to_string()] })).unwrap();
    h.run();
    let shown = |h: &Harness<'static, Shell>| h.state().diagrams.new.as_ref().map(|n| (n.kind, n.name.clone(), n.of.element())).unwrap();
    let outline = archforge_notations::fake::OUTLINE;
    click_id(&mut h, "workspace.tabs.add");
    assert_eq!(shown(&h), (outline, "Billing".into(), Some(billing)));
    let (sketch, card) = (format!("workspace.new-diagram.type.{SKETCH}"), format!("workspace.new-diagram.type.{outline}"));
    click_id(&mut h, &sketch);
    assert_eq!(shown(&h), (SKETCH, "Sales".into(), owner_named(&h, "Sales")));
    click_id(&mut h, &card);
    assert_eq!(shown(&h), (outline, "Billing".into(), Some(billing)), "the selection's again");
    click_id(&mut h, "workspace.new-diagram.continue");
    type_name(&mut h, "Goals");
    click_id(&mut h, "workspace.new-diagram.back");
    click_id(&mut h, &sketch);
    click_id(&mut h, &card);
    assert_eq!(shown(&h).1, "Goals", "a typed name stays");
}

#[test]
fn a_kind_without_the_hooks_keeps_its_dialog() {
    let mut h = with_packages(ThemeKind::Light, SKETCH_THEN_OUTLINE, &["Sales", "Billing"]);
    click_id(&mut h, "workspace.tabs.add");
    click_id(&mut h, "workspace.new-diagram.continue");
    click_id(&mut h, "workspace.new-diagram.continue");
    assert_eq!(name(&h), "Sales");
    pick_owner(&mut h, 1);
    assert_eq!(name(&h), "Sales", "the name stays");
    pick_owner(&mut h, 2);
    assert_eq!(name(&h), "Sales", "for a new package too");
    click_id(&mut h, "workspace.new-diagram.create");
    let refused = h.state().diagrams.new.as_ref().and_then(|n| n.refusal().map(str::to_string));
    assert_eq!(refused.as_deref(), Some("the sketch makes no package"), "asked through add_owner");
    pick_owner(&mut h, 1);
    click_id(&mut h, "workspace.new-diagram.create");
    assert_eq!(made(&h), names(&["Sales", "Billing"], &["Sales"]));
}

fn focus(h: &mut Harness<'static, Shell>, id: &str) {
    h.ctx.memory_mut(|m| m.request_focus(crate::widgets::egui_id(id)));
    h.run();
}

fn has_keyboard(h: &Harness<'static, Shell>, id: &str) -> bool {
    h.ctx.memory(|m| m.focused()) == Some(crate::widgets::egui_id(id))
}

fn enter(h: &mut Harness<'static, Shell>) {
    key(h, egui::Key::Enter, egui::Modifiers::NONE);
}

fn on_to_details(h: &mut Harness<'static, Shell>) {
    click_id(h, "workspace.tabs.add");
    while h.state().diagrams.new.as_ref().is_some_and(|n| n.step != crate::diagrams::Step::Details) {
        click_id(h, "workspace.new-diagram.continue");
    }
}

#[test]
fn after_a_refused_create_the_name_has_the_keyboard() {
    type Ask = fn(&mut Harness<'static, Shell>);
    let asks: [(&str, Ask); 4] = [
        ("Enter in the name", |h| {
            focus(h, "workspace.new-diagram.name");
            enter(h);
        }),
        ("a click on Create", |h| click_id(h, "workspace.new-diagram.create")),
        ("Enter on Create", |h| {
            focus(h, "workspace.new-diagram.create");
            enter(h);
        }),
        ("a screen reader's press of Create, the menu open", |h| {
            click_id(h, "workspace.new-diagram.schema");
            h.event(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target_tree: egui::accesskit::TreeId::ROOT,
                target_node: crate::widgets::egui_id("workspace.new-diagram.create").accesskit_id(),
                data: None,
            }));
            h.run();
        }),
    ];
    let refusals = [
        (OUTLINE_THEN_SKETCH, "", "Name the diagram"),
        (OUTLINE_THEN_SKETCH, "Sales", "Sales"),
        (UNKNOWN_OUTLINE, "Billing", "test.unknown"),
        (SKETCH_THEN_OUTLINE, "", "Name the diagram"),
        (SKETCH_THEN_OUTLINE, "Billing", "the sketch makes no package"),
    ];
    for (how, ask) in asks {
        for (kinds, typed, why) in refusals {
            let mut h = with_packages(ThemeKind::Light, kinds, &["Sales"]);
            on_to_details(&mut h);
            pick_owner(&mut h, 1);
            type_name(&mut h, typed);
            ask(&mut h);
            let edit = h.state().diagrams.new.clone().unwrap_or_else(|| panic!("{how}, {typed:?}: the dialog stays"));
            assert!(edit.refusal().is_some_and(|r| r.contains(why)), "{how}, {typed:?}: {:?}", edit.refused);
            assert_eq!(edit.menu, None, "{how}, {typed:?}: no menu over the refusal");
            assert!(has_keyboard(&h, "workspace.new-diagram.name"), "{how}, {typed:?}");
            h.event(egui::Event::Text("!".into()));
            h.run();
            assert_eq!(name(&h), format!("{typed}!"), "{how}: typed into the name");
            assert_eq!(made(&h), names(&["Sales"], &[]), "{how}, {typed:?}: nothing made");
        }
    }
}

#[test]
fn typing_goes_on_right_after_a_refused_enter() {
    let mut h = with_packages(ThemeKind::Dark, OUTLINE_THEN_SKETCH, &["Sales"]);
    to_details(&mut h);
    type_name(&mut h, "");
    h.key_down(egui::Key::Enter);
    h.key_up(egui::Key::Enter);
    h.event(egui::Event::Text("Goals".into()));
    h.run();
    assert_eq!(name(&h), "Goals");
    enter(&mut h);
    assert!(h.state().diagrams.new.is_none(), "{:?}", h.state().diagrams.new);
    assert_eq!(made(&h), names(&["Sales"], &["Goals"]));
}

#[test]
fn enter_held_or_repeated_makes_one_diagram() {
    let hold = |h: &mut Harness<'static, Shell>| {
        for _ in 0..8 {
            h.key_down(egui::Key::Enter);
        }
        h.run();
    };
    let revision = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().revision();
    let one_made = |h: &mut Harness<'static, Shell>, before: u64| {
        assert!(h.state().diagrams.new.is_none());
        assert_eq!(made(h), names(&["Sales"], &["Sales"]));
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        assert_eq!((made(h), revision(h)), (names(&["Sales"], &[]), before));
    };
    let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales"]);
    click_id(&mut h, "workspace.tabs.add");
    hold(&mut h);
    assert_eq!(h.state().diagrams.new.as_ref().map(|n| (n.step, n.refusal())), Some((crate::diagrams::Step::Details, None)));
    assert!(has_keyboard(&h, "workspace.new-diagram.name"));
    assert_eq!(made(&h), names(&["Sales"], &[]), "nothing made unread");
    h.key_up(egui::Key::Enter);
    let before = revision(&h);
    hold(&mut h);
    one_made(&mut h, before);
    let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales"]);
    to_details(&mut h);
    let before = revision(&h);
    for _ in 0..4 {
        h.key_down(egui::Key::Enter);
        h.key_up(egui::Key::Enter);
    }
    h.run();
    one_made(&mut h, before);
    let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales"]);
    to_details(&mut h);
    type_name(&mut h, "");
    hold(&mut h);
    assert_eq!(h.state().diagrams.new.as_ref().and_then(|n| n.refusal().map(str::to_string)).as_deref(), Some("Name the diagram"));
    assert!(has_keyboard(&h, "workspace.new-diagram.name"));
    assert_eq!(made(&h), names(&["Sales"], &[]));
}

#[test]
fn the_closed_menu_gives_its_field_the_keyboard_back() {
    for (press, owner) in [(egui::Key::Enter, "Billing"), (egui::Key::Escape, "Sales")] {
        let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales", "Billing"]);
        to_details(&mut h);
        focus(&mut h, "workspace.new-diagram.schema");
        key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        assert_eq!(reached(&h), Some(1), "{press:?}: from the row of the package chosen, the first");
        key(&mut h, press, egui::Modifiers::NONE);
        let edit = h.state().diagrams.new.clone().expect("the dialog stays");
        assert_eq!((edit.menu, edit.of.element()), (None, owner_named(&h, owner)), "{press:?}");
        assert!(has_keyboard(&h, "workspace.new-diagram.schema"), "{press:?}");
    }
}

fn quick(h: &mut Harness<'static, Shell>, frames: &[&[egui::Key]]) {
    for keys in frames {
        for pressed in [true, false] {
            h.input_mut().events.extend(keys.iter().map(|key| egui::Event::Key {
                key: *key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }));
        }
        h.step();
    }
    h.run();
}

#[test]
fn enter_right_after_tab_is_the_press_of_the_control_reached() {
    use crate::diagrams::{Field, Step};
    use egui::Key::{Enter, Tab};
    let ways: [(&str, &[&[egui::Key]]); 3] =
        [("in one frame", &[&[Tab, Enter]]), ("in the next frame", &[&[Tab], &[Enter]]), ("a frame later", &[&[Tab], &[], &[Enter]])];
    for kinds in [OUTLINE_THEN_SKETCH, SKETCH_THEN_OUTLINE] {
        for (how, last) in ways {
            let back = if kinds[0].types().is_empty() { Step::Kind } else { Step::Type };
            let left = [(Some((Step::Details, Some(Field::Owner))), false), (Some((back, None)), false), (None, true), (None, false)];
            for (n, (open, makes)) in left.into_iter().enumerate() {
                let mut h = with_packages(ThemeKind::Light, kinds, &["Sales"]);
                on_to_details(&mut h);
                assert!(has_keyboard(&h, "workspace.new-diagram.name"), "{how}");
                for _ in 0..n {
                    quick(&mut h, &[&[Tab]]);
                }
                quick(&mut h, last);
                let got = h.state().diagrams.new.as_ref().map(|d| (d.step, d.menu));
                assert_eq!(got, open, "{how}, {} further", n + 1);
                assert_eq!(made(&h).1, if makes { vec!["Sales".to_string()] } else { vec![] }, "{how}, {} further", n + 1);
            }
        }
    }
}

#[test]
fn enter_right_after_tab_on_the_cards_is_the_press_of_the_button_reached() {
    use crate::diagrams::Step;
    use egui::Key::{Enter, Tab};
    let ways: [&[&[egui::Key]]; 2] = [&[&[Tab, Enter]], &[&[Tab], &[Enter]]];
    for last in ways {
        for (reached, left) in [("workspace.new-diagram.back", Some(Step::Kind)), ("workspace.new-diagram.cancel", None)] {
            let mut h = with_packages(ThemeKind::Light, SKETCH_THEN_OUTLINE, &["Sales"]);
            click_id(&mut h, "workspace.tabs.add");
            click_id(&mut h, "workspace.new-diagram.continue");
            assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.step), Some(Step::Type));
            let want = crate::widgets::egui_id(reached);
            let mut before = None;
            for _ in 0..60 {
                let focused = h.ctx.memory(|m| m.focused());
                if focused == Some(want) {
                    break;
                }
                before = focused;
                quick(&mut h, &[&[Tab]]);
            }
            h.ctx.memory_mut(|m| m.request_focus(before.expect("Tab reaches it")));
            h.run();
            quick(&mut h, last);
            assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.step), left, "{reached}: {last:?}");
        }
    }
}

#[test]
fn a_free_name_is_looked_for_only_when_it_is_given() {
    let sought = || crate::diagrams::FREE_NAMES.get();
    let mut h = with_packages(ThemeKind::Light, SKETCH_THEN_OUTLINE, &["Sales", "Billing"]);
    let start = sought();
    let cards = [SKETCH, archforge_notations::fake::OUTLINE].map(|k| format!("workspace.new-diagram.type.{k}"));
    click_id(&mut h, "workspace.tabs.add");
    for card in [&cards[1], &cards[0], &cards[1]] {
        click_id(&mut h, card);
    }
    click_id(&mut h, "workspace.new-diagram.continue");
    pick_owner(&mut h, 1);
    assert_eq!((name(&h).as_str(), sought() - start), ("Billing", 0));
    pick_owner(&mut h, 2);
    assert_eq!((name(&h).as_str(), sought() - start), ("Diagram 1", 1), "a new package has no name yet");
    type_name(&mut h, "Goals");
    pick_owner(&mut h, 1);
    pick_owner(&mut h, 2);
    assert_eq!((name(&h).as_str(), sought() - start), ("Goals", 1), "a typed name stays, and no other is looked for");
}

#[test]
fn the_cards_leave_the_window_room_for_the_buttons_and_never_cut_a_name() {
    use crate::diagrams::{CARD, CARD_BELOW, CARD_GAP, CARD_LEAST, CARD_WORDS, CARDS_FOOT, CARDS_TOP, lay_cards};
    for width in (300..1700).step_by(7) {
        for height in [200, 400, 583, 600, 768, 800, 1000] {
            let window = egui::vec2(width as f32, height as f32);
            for count in 1..=5usize {
                for name in [0.0, 80.0, 142.3, 189.6, 215.0] {
                    let at = format!("{window:?}, {count} cards, a name {name} wide");
                    let words = |width: f32| (700.0 / width).ceil() * 16.0;
                    let laid = lay_cards(window, count, name, words);
                    let tall = laid.card.y;
                    assert!(tall >= CARD && tall - CARD_WORDS - words(laid.card.x - 32.0) >= CARD_BELOW, "{at}: the sentence whole, {laid:?}");
                    assert!(tall == CARD || tall <= CARD_WORDS + words(laid.card.x - 32.0) + CARD_BELOW + 1.0, "{at}: no higher, {laid:?}");
                    assert!(laid.width <= window.x - 32.0, "{at}: {laid:?}");
                    assert!(CARDS_TOP + laid.shown + CARDS_FOOT <= window.y - 32.0, "{at}: {laid:?}");
                    let n = count as f32;
                    let beside = laid.card.x * n + CARD_GAP * (n - 1.0) + 40.0;
                    if laid.stacked {
                        assert_eq!(laid.height, tall * n + CARD_GAP * (n - 1.0), "{at}");
                        let need = (name.ceil() + 32.0).max(CARD_LEAST);
                        assert!(need * n + CARD_GAP * (n - 1.0) + 40.0 > window.x - 32.0, "{at}: they fit side by side, {laid:?}");
                    } else {
                        assert!((beside - laid.width).abs() < 0.01, "{at}: {laid:?}");
                        assert!(count == 1 || laid.card.x >= (name.ceil() + 32.0).max(CARD_LEAST), "{at}: {laid:?}");
                        assert_eq!(laid.height, tall, "{at}");
                    }
                    assert!(laid.shown == laid.height || laid.height + CARDS_TOP + CARDS_FOOT > window.y - 32.0, "{at}: {laid:?}");
                }
            }
        }
    }
}

#[test]
fn a_double_click_on_a_card_half_in_view_goes_on_with_it() {
    use crate::diagrams::{Field, Step};
    let outline = archforge_notations::fake::OUTLINE;
    let mut h = with_packages(ThemeKind::Light, SKETCH_THEN_OUTLINE, &["Sales"]);
    h.set_size(egui::vec2(360.0, 420.0));
    h.run();
    crate::diagrams::open_new(h.state_mut());
    h.run();
    let card = |h: &Harness<'static, Shell>, k: &str| rect_of(h, &format!("workspace.new-diagram.type.{k}"));
    let buttons = rect_of(&h, "workspace.new-diagram.continue").top();
    let second = card(&h, outline);
    assert!(second.top() < buttons - 24.0 && second.bottom() > buttons, "the second card shows in part: {second:?}, the buttons at {buttons}");
    let at = egui::pos2(second.center().x, second.top() + 12.0);
    for _ in 0..2 {
        for pressed in [true, false] {
            h.input_mut().events.extend([
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
            ]);
            h.step();
        }
    }
    h.run();
    let left = h.state().diagrams.new.as_ref().map(|n| (n.kind, n.step, n.menu));
    assert_eq!(left, Some((outline, Step::Details, None::<Field>)));
    click_id(&mut h, "workspace.new-diagram.back");
    for (press, kind) in [(egui::Key::ArrowUp, SKETCH), (egui::Key::ArrowDown, outline)] {
        key(&mut h, press, egui::Modifiers::NONE);
        assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.kind), Some(kind));
        let (card, buttons) = (card(&h, kind), rect_of(&h, "workspace.new-diagram.continue").top());
        assert!(card.top() >= 0.0 && card.bottom() <= buttons, "{kind}: {card:?}, the buttons at {buttons}");
    }
}

#[test]
fn the_chosen_card_stays_in_view_in_a_smaller_window() {
    let sizes = [egui::vec2(1600.0, 420.0), egui::vec2(560.0, 420.0), egui::vec2(360.0, 420.0), egui::vec2(360.0, 380.0)];
    let types = crate::kinds::DiagramKind::types(&SketchKind(SKETCH));
    for steps in [&sizes[..], &sizes[2..3]] {
        for by_mouse in [true, false] {
            for on_types in [false, true] {
                let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales"]);
                h.run();
                crate::diagrams::open_new(h.state_mut());
                h.run();
                let mut last = format!("workspace.new-diagram.type.{SKETCH}");
                click_id(&mut h, &last);
                if on_types {
                    click_id(&mut h, "workspace.new-diagram.continue");
                    last = format!("workspace.new-diagram.diagram-type.{}", types.last().unwrap().key);
                    click_id(&mut h, &last);
                }
                if !by_mouse {
                    h.state_mut().diagrams.new.as_mut().unwrap().in_view = None;
                }
                for size in steps {
                    h.set_size(*size);
                    h.run();
                    let (card, buttons) = (rect_of(&h, &last), rect_of(&h, "workspace.new-diagram.continue"));
                    let at = format!("{last} at {size:?}, by the mouse: {by_mouse}, {card:?}, the buttons at {buttons:?}");
                    assert!(card.top() >= 0.0 && card.bottom() <= buttons.top() && card.height() >= crate::diagrams::CARD, "{at}");
                }
            }
        }
    }
}

#[test]
fn an_arrow_key_takes_the_keyboard_with_the_choice() {
    use crate::diagrams::Step;
    use egui::{Key, Modifiers};
    let marked = |h: &Harness<'static, Shell>| {
        let edit = h.state().diagrams.new.as_ref().expect("the dialog stays");
        match (edit.step, edit.ty) {
            (Step::Type, Some(ty)) => format!("workspace.new-diagram.diagram-type.{ty}"),
            _ => format!("workspace.new-diagram.type.{}", edit.kind),
        }
    };
    for size in [egui::vec2(1600.0, 1000.0), egui::vec2(360.0, 420.0)] {
        for on_types in [false, true] {
            for tabs in 0..6 {
                for arrows in
                    [&[Key::ArrowRight][..], &[Key::ArrowDown], &[Key::ArrowLeft], &[Key::ArrowUp], &[Key::ArrowDown, Key::ArrowDown, Key::ArrowUp]]
                {
                    let at = format!("{size:?}, on the types: {on_types}, {tabs} tabs, {arrows:?}");
                    let mut h = with_packages(ThemeKind::Light, SKETCH_THEN_OUTLINE, &["Sales"]);
                    h.set_size(size);
                    h.run();
                    crate::diagrams::open_new(h.state_mut());
                    h.run();
                    if on_types {
                        enter(&mut h);
                        assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.step), Some(Step::Type), "{at}");
                    }
                    h.ctx.memory_mut(|m| m.stop_text_input());
                    for _ in 0..tabs {
                        key(&mut h, Key::Tab, Modifiers::NONE);
                    }
                    let held = h.ctx.memory(|m| m.focused()).is_some();
                    assert_eq!(held, tabs > 0, "{at}");
                    for arrow in arrows {
                        key(&mut h, *arrow, Modifiers::NONE);
                        let on = h.ctx.memory(|m| m.focused());
                        assert_eq!(on, held.then(|| crate::widgets::egui_id(&marked(&h))), "{at}: on {}", marked(&h));
                    }
                    let (kind, ty) = h.state().diagrams.new.as_ref().map(|n| (n.kind, n.ty)).unwrap();
                    enter(&mut h);
                    let next = if !on_types && kind == SKETCH { Step::Type } else { Step::Details };
                    let left = h.state().diagrams.new.as_ref().map(|n| (n.step, n.kind, n.ty));
                    assert_eq!(left, Some((next, kind, ty)), "{at}: Enter goes on with the card marked");
                }
            }
        }
    }
}

#[test]
fn the_keys_open_walk_and_leave_the_dialog_without_the_window_behind() {
    use crate::diagrams::{Field, Step};
    let at = |h: &Harness<'static, Shell>| h.state().diagrams.new.as_ref().map(|n| (n.step, n.menu));
    let round = |h: &mut Harness<'static, Shell>, from: &str, want: &[&str]| {
        focus(h, from);
        let mut reached = Vec::new();
        for _ in 0..12 {
            key(h, egui::Key::Tab, egui::Modifiers::NONE);
            let on = h.ctx.memory(|m| m.focused());
            let ids: Vec<String> = h.state().widgets().iter().map(|w| w.id.clone()).collect();
            let id = ids.into_iter().find(|id| Some(crate::widgets::egui_id(id)) == on);
            reached.push(id.unwrap_or_else(|| format!("no control: {on:?}")));
        }
        for want in want {
            assert!(reached.iter().any(|r| r == want), "{want} in {reached:?}");
        }
        assert!(reached.iter().all(|r| r.starts_with("workspace.new-diagram.")), "{reached:?}");
    };
    for (kinds, typed) in [(OUTLINE_THEN_SKETCH, false), (SKETCH_THEN_OUTLINE, true)] {
        for by in [egui::Key::Enter, egui::Key::Space] {
            let mut h = with_packages(ThemeKind::Light, kinds, &["Sales", "Billing"]);
            let before = made(&h);
            focus(&mut h, "workspace.tabs.add");
            let press = |pressed, repeat| egui::Event::Key { key: by, physical_key: None, pressed, repeat, modifiers: egui::Modifiers::NONE };
            h.input_mut().events.push(press(true, false));
            h.step();
            for _ in 0..4 {
                h.input_mut().events.push(press(true, true));
                h.step();
            }
            h.input_mut().events.push(press(false, false));
            h.run();
            assert_eq!(at(&h), Some((Step::Kind, None)), "{by:?}: at the cards");
            let id = |name: &str| format!("workspace.new-diagram.{name}");
            round(&mut h, &id("cancel"), &[&id("continue"), &id("cancel")]);
            click_id(&mut h, &id("continue"));
            if typed {
                assert_eq!(at(&h), Some((Step::Type, None)));
                round(&mut h, &id("cancel"), &[&id("back"), &id("continue"), &id("cancel")]);
                click_id(&mut h, &id("continue"));
            }
            let fields = [id("name"), id("schema"), id("back"), id("create"), id("cancel")];
            let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
            round(&mut h, &id("name"), &fields);
            focus(&mut h, &id("schema"));
            key(&mut h, by, egui::Modifiers::NONE);
            assert_eq!(at(&h), Some((Step::Details, Some(Field::Owner))));
            let mut went = vec![reached(&h)];
            for _ in 0..3 {
                key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
                assert!(has_keyboard(&h, &id("schema")), "{by:?}");
                went.push(reached(&h));
            }
            assert_eq!(went, [Some(0), Some(1), Some(2), Some(0)], "{by:?}: Sales, Billing, a new one and round");
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            assert_eq!(at(&h), Some((Step::Details, None)), "Escape closes the menu alone");
            for (press, held) in
                [(egui::Key::Z, egui::Modifiers::COMMAND), (egui::Key::Y, egui::Modifiers::COMMAND), (egui::Key::Delete, egui::Modifiers::NONE)]
            {
                key(&mut h, press, held);
                assert_eq!((made(&h), at(&h)), (before.clone(), Some((Step::Details, None))), "{press:?}");
            }
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            assert_eq!((made(&h), at(&h)), (before, None), "{by:?}: left without a trace");
            assert!(has_keyboard(&h, "workspace.tabs.add"), "{by:?}: the keyboard is back at the button");
        }
    }
}

#[test]
fn a_groups_plus_and_the_dialogs_select_are_said_as_the_others_are() {
    use crate::testing::{off_words, said, unnamed};
    use egui_kittest::kittest::NodeT as _;
    in_both_appearances(|theme| {
        crate::i18n::set_language("en");
        let mut h = with_packages(theme, OUTLINE_THEN_SKETCH, &["Sales"]);
        h.state_mut().state.show_explorer(crate::state::Explorer::Diagrams);
        h.run();
        let plus = crate::diagrams::add_id(archforge_notations::fake::OUTLINE);
        assert_eq!(said(&h, &plus), Some(("New diagram · Outlines".into(), false, String::new())), "{theme:?}");
        click_id(&mut h, &plus);
        let select = |h: &Harness<'static, Shell>| {
            let id = crate::widgets::egui_id("workspace.new-diagram.schema").accesskit_id();
            let node = h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == id).expect("the select is said");
            (node.accesskit_node().role(), node.accesskit_node().data().is_expanded())
        };
        assert_eq!(select(&h), (egui::accesskit::Role::Button, Some(false)), "{theme:?}");
        click_id(&mut h, "workspace.new-diagram.schema");
        assert_eq!(select(&h), (egui::accesskit::Role::Button, Some(true)), "{theme:?}");
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{theme:?}");

        let (mut h, host, earlier) = work_and_earlier();
        h.state_mut().state.theme = theme;
        h.state_mut().kinds = OUTLINE_THEN_SKETCH;
        h.state_mut().state.show_explorer(crate::state::Explorer::Diagrams);
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        assert_eq!(h.state().viewing(), Some("c1"));
        assert_eq!(said(&h, &plus), Some(("New diagram · Outlines".into(), true, off_words(h.state()))), "{theme:?}");
        click_id(&mut h, &plus);
        assert_eq!(h.state().diagrams.new, None, "{theme:?}: and it is");
    });
}

fn under(h: &Harness<'static, Shell>, prefix: &str) -> Vec<String> {
    ids(h).iter().filter_map(|i| i.strip_prefix(prefix)).map(String::from).collect()
}

#[test]
fn a_kind_that_shows_nothing_of_the_model_offers_no_link_and_no_routing() {
    use crate::actions::{available, run};
    use crate::canvas::Tool;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = with_packages(theme, SKETCH_THEN_OUTLINE, &["Sales"]);
        let store = h.state().session.as_ref().unwrap().doc();
        let sales = store.uuid(sketch_packages(store)[0]).unwrap().to_string();
        let mut diagram = |kind: &str| {
            let s = h.state_mut().session.as_mut().unwrap();
            let mut id = |c: &str, p: serde_json::Value| s.execute(c, &p).unwrap().value["id"].as_str().unwrap().to_string();
            let d = id("diagram.add", serde_json::json!({ "kind": kind, "element": sales, "name": kind }));
            let note = id("diagram.note", serde_json::json!({ "diagram": d, "text": "Why", "x": 100, "y": 100 }));
            [d, note].map(|id| archforge_mof::Uuid::parse(&id).unwrap())
        };
        let (sketch, outline) = (diagram(SKETCH), diagram(archforge_notations::fake::OUTLINE));
        h.state_mut().state.show_panel(crate::state::Panel::Appearance);
        for ([d, note], shows) in [(sketch, true), (outline, false), (sketch, true)] {
            let at = format!("{theme:?}, shows elements: {shows}");
            h.state_mut().canvas.tool = Tool::Link;
            crate::canvas::open(h.state_mut(), d);
            h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
            h.run();
            let left_armed = if shows { Tool::Link } else { Tool::Select };
            assert_eq!(h.state().canvas.tool, left_armed, "{at}");
            h.state_mut().canvas.tool = Tool::Select;
            let tools: Vec<String> =
                under(&h, "workspace.tools.").into_iter().filter(|t| ["note", "link", "grid", "arrange"].contains(&&**t)).collect();
            let wanted: &[&str] = if shows { &["note", "link", "grid", "arrange"] } else { &["note", "grid", "arrange"] };
            assert_eq!(tools, wanted, "{at}");
            let left = |key: &str| rect_of(&h, &format!("workspace.tools.{key}")).left();
            let marks = if ids(&h).iter().any(|i| i == "workspace.tools.key-status") { 34.0 } else { 0.0 };
            assert_eq!(left("grid") - left("note"), if shows { 81.0 } else { 47.0 } + marks, "{at}: no gap on the bar");
            assert_eq!(
                crate::model_menu::sections(h.state()).last().unwrap().as_slice(),
                if shows { ["model.note", "model.link"].as_slice() } else { &["model.note"] },
                "{at}"
            );
            assert_eq!((available(h.state(), "model.note"), available(h.state(), "model.link")), (true, shows), "{at}");
            run(h.state_mut(), "model.link");
            assert_eq!(h.state().canvas.tool, left_armed, "{at}: by the menu's row");
            h.state_mut().canvas.tool = Tool::Select;
            let texts = painted(&h);
            assert_eq!(!under(&h, "workspace.appearance.routing.").is_empty(), shows, "{at}");
            assert_eq!(texts.iter().any(|t| t == "Line routing"), shows, "{at}: {texts:?}");
            assert_eq!(texts.iter().any(|t| t == "Select an element or a line on the diagram"), shows, "{at}: {texts:?}");
            assert_eq!(texts.iter().any(|t| t == "Select a note on the diagram"), !shows, "{at}: {texts:?}");
            h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [note.to_string()] })).unwrap();
            h.run();
            assert_eq!(ids(&h).iter().any(|i| i == "workspace.canvas.adorn.link"), shows, "{at}: the note's link handle");
            assert!(!under(&h, "workspace.appearance.").is_empty(), "{at}: the note's own look");
        }
    }
}
