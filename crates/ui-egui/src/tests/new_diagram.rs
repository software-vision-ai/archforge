//! New diagram for a kind that fills the dialog's optional hooks: the name it suggests follows what
//! the diagram is of until the user types one, and Create makes what the diagram is of and the
//! diagram in one undo step (AR-991). The fake notation's outline
//! ([`archforge_notations::fake::OUTLINE`]) fills them; its sketch does not, so it shows the dialog
//! unchanged for every other kind.

use super::*;

/// An outline of a package in the shell, of the diagram kind given: the fake notation's, or one its
/// model does not know, whose diagrams are refused.
struct OutlineKind(&'static str);

/// The outline, then the sketch, which has types and fills no hook.
static OUTLINE_THEN_SKETCH: &[&dyn crate::kinds::DiagramKind] = &[&OutlineKind(archforge_notations::fake::OUTLINE), &SketchKind(SKETCH)];

/// The sketch, then the outline, so the dialog opens on a kind that fills no hook.
static SKETCH_THEN_OUTLINE: &[&dyn crate::kinds::DiagramKind] = &[&SketchKind(SKETCH), &OutlineKind(archforge_notations::fake::OUTLINE)];

/// An outline of a kind the model does not know, alone.
static UNKNOWN_OUTLINE: &[&dyn crate::kinds::DiagramKind] = &[&OutlineKind("test.unknown")];

impl crate::kinds::DiagramKind for OutlineKind {
    fn kind(&self) -> &'static str {
        self.0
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
        sketch_packages(store)
    }
    fn owner_of(&self, store: &archforge_mof::Store, selected: archforge_mof::Obj) -> Option<archforge_mof::Obj> {
        sketch_package_of(store, Some(selected))
    }
    /// Never asked: Create runs [`new_owner_command`](crate::kinds::DiagramKind::new_owner_command).
    fn add_owner(&self, _: &mut crate::cx::Ctx, _: &str) -> Result<String, String> {
        Err("the outline's package is made with its diagram".into())
    }
    fn new_owner_command(&self, _: &archforge_mof::Store, name: &str) -> Option<(&'static str, serde_json::Value)> {
        Some(("sketch.package.add", serde_json::json!({ "name": name })))
    }
    fn suggested_name(&self, store: &archforge_mof::Store, owner: Option<archforge_mof::Obj>, free: &str) -> Option<String> {
        Some(owner.map_or_else(|| free.to_string(), |o| archforge_core::name_of(store, o)))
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

/// A workspace whose shell has `kinds`, with a package of each of `packages`.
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

/// Opens New diagram and goes on to the details of the kind it opens on, one without types.
fn to_details(h: &mut Harness<'static, Shell>) {
    click_id(h, "workspace.tabs.add");
    click_id(h, "workspace.new-diagram.continue");
    assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.step), Some(crate::diagrams::Step::Details));
}

/// Picks the row `n` of what the diagram is of.
fn pick_owner(h: &mut Harness<'static, Shell>, n: usize) {
    click_id(h, "workspace.new-diagram.schema");
    click_id(h, &format!("workspace.new-diagram.schema.{n}"));
}

/// Types `text` over the whole name.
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

/// The name in the open dialog.
fn name(h: &Harness<'static, Shell>) -> String {
    h.state().diagrams.new.as_ref().expect("the dialog is open").name.clone()
}

/// The names of the model's packages and of its diagrams.
fn made(h: &Harness<'static, Shell>) -> (Vec<String>, Vec<String>) {
    let store = h.state().session.as_ref().unwrap().doc();
    let diagrams = store
        .alive()
        .filter(|o| store.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM))
        .map(|d| store.get(d, archforge_diagram::diagram::NAME).unwrap().as_str().unwrap_or_default().to_string())
        .collect();
    (sketch_packages(store).into_iter().map(|o| archforge_core::name_of(store, o)).collect(), diagrams)
}

/// What [`made`] gives, written out.
fn names(packages: &[&str], diagrams: &[&str]) -> (Vec<String>, Vec<String>) {
    let all = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    (all(packages), all(diagrams))
}

/// Create with a new package makes the package and the diagram in one undo step, by the button and
/// by Enter: one undo takes both back, one redo brings both back, and the diagram opens at once.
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

/// A Create the package is refused for, and one the diagram is refused for once its package is made,
/// leave nothing behind and no undo step, and say why in the dialog.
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
        let refused = h.state().diagrams.new.as_ref().and_then(|n| n.refused.clone()).expect("refused, and the dialog stays");
        assert!(refused.contains(why), "{refused}");
        assert_eq!(state(&h), before, "{typed}: nothing made");
        assert_eq!(name(&h), typed, "the name kept");
    }
}

/// The name follows the package chosen until one is typed, a new package among them; a typed name
/// stays, equal to a suggestion or not, over Back too; emptied, the name follows again.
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
    assert_eq!((name(&h).as_str(), h.state().diagrams.new.as_ref().unwrap().owner), ("Billing", owner_named(&h, "Sales")), "Back keeps both");
    type_name(&mut h, "");
    pick_owner(&mut h, 1);
    assert_eq!(name(&h), "Billing", "emptied, it follows again");
    pick_owner(&mut h, 0);
    assert_eq!(name(&h), "Sales");
}

/// The id of the package named `name`.
fn owner_named(h: &Harness<'static, Shell>, name: &str) -> Option<archforge_mof::Uuid> {
    let store = h.state().session.as_ref().unwrap().doc();
    sketch_packages(store).into_iter().find(|o| archforge_core::name_of(store, *o) == name).and_then(|o| store.uuid(o).ok())
}

/// The dialog starts with the package of the selection, also when the kind is chosen after a kind
/// that takes no selection; a name typed survives the change of kind, and one suggested does not.
#[test]
fn the_dialog_starts_with_the_selections_package() {
    let mut h = with_packages(ThemeKind::Light, SKETCH_THEN_OUTLINE, &["Sales", "Billing"]);
    let billing = owner_named(&h, "Billing").unwrap();
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [billing.to_string()] })).unwrap();
    h.run();
    let shown = |h: &Harness<'static, Shell>| h.state().diagrams.new.as_ref().map(|n| (n.kind, n.name.clone(), n.owner)).unwrap();
    let outline = archforge_notations::fake::OUTLINE;
    // The selection chooses the kind that takes it.
    click_id(&mut h, "workspace.tabs.add");
    assert_eq!(shown(&h), (outline, "Billing".into(), Some(billing)));
    // To the sketch, whose first package is Sales, and back.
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

/// A kind that fills no hook has the dialog as it was: another package leaves the name, and Create
/// asks the kind to make a new package itself, whose refusal the dialog says.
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
    let refused = h.state().diagrams.new.as_ref().and_then(|n| n.refused.clone());
    assert_eq!(refused.as_deref(), Some("the sketch makes no package"), "asked through add_owner");
    pick_owner(&mut h, 1);
    click_id(&mut h, "workspace.new-diagram.create");
    assert_eq!(made(&h), names(&["Sales", "Billing"], &["Sales"]));
}

/// Gives the control `id` the keyboard, as Tab does.
fn focus(h: &mut Harness<'static, Shell>, id: &str) {
    h.ctx.memory_mut(|m| m.request_focus(crate::widgets::egui_id(id)));
    h.run();
}

/// Whether the control `id` has the keyboard.
fn has_keyboard(h: &Harness<'static, Shell>, id: &str) -> bool {
    h.ctx.memory(|m| m.focused()) == Some(crate::widgets::egui_id(id))
}

/// One press of Enter.
fn enter(h: &mut Harness<'static, Shell>) {
    key(h, egui::Key::Enter, egui::Modifiers::NONE);
}

/// Goes from the first step to the details, over the type for a kind that has types.
fn on_to_details(h: &mut Harness<'static, Shell>) {
    click_id(h, "workspace.tabs.add");
    while h.state().diagrams.new.as_ref().is_some_and(|n| n.step != crate::diagrams::Step::Details) {
        click_id(h, "workspace.new-diagram.continue");
    }
}

/// Whatever a Create is refused for (no name, the new package, the diagram, a kind's own making of
/// what it is of) and however it is asked for, with the menu of what the diagram is of open or not,
/// the dialog says why, that menu is closed, and the next letter typed goes into the name.
#[test]
fn after_a_refused_create_the_name_has_the_keyboard() {
    type Ask = fn(&mut Harness<'static, Shell>);
    let asks: [(&str, Ask); 5] = [
        ("Enter in the name", |h| {
            focus(h, "workspace.new-diagram.name");
            enter(h);
        }),
        ("a click on Create", |h| click_id(h, "workspace.new-diagram.create")),
        ("Enter on Create", |h| {
            focus(h, "workspace.new-diagram.create");
            enter(h);
        }),
        ("Enter in the name, the menu open", |h| {
            click_id(h, "workspace.new-diagram.schema");
            focus(h, "workspace.new-diagram.name");
            enter(h);
        }),
        ("Enter on Create, the menu open", |h| {
            click_id(h, "workspace.new-diagram.schema");
            focus(h, "workspace.new-diagram.create");
            enter(h);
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
            assert!(edit.refused.as_ref().is_some_and(|r| r.contains(why)), "{how}, {typed:?}: {:?}", edit.refused);
            assert_eq!(edit.menu, None, "{how}, {typed:?}: no menu over the refusal");
            assert!(has_keyboard(&h, "workspace.new-diagram.name"), "{how}, {typed:?}");
            h.event(egui::Event::Text("!".into()));
            h.run();
            assert_eq!(name(&h), format!("{typed}!"), "{how}: typed into the name");
            assert_eq!(made(&h), names(&["Sales"], &[]), "{how}, {typed:?}: nothing made");
        }
    }
}

/// A letter typed in the frame after the refused Enter is not lost, and the next Enter creates.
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

/// Enter held down, or pressed again and again, makes one diagram. Held from the card on, it stops
/// at the details, which the person has not read yet: the name keeps the keyboard, and Enter
/// pressed there creates.
#[test]
fn enter_held_or_repeated_makes_one_diagram() {
    let hold = |h: &mut Harness<'static, Shell>| {
        for _ in 0..8 {
            h.key_down(egui::Key::Enter);
        }
        h.run();
    };
    let revision = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().revision();
    // One diagram, and one undo back to `before`: nothing else was changed, before it or after it.
    let one_made = |h: &mut Harness<'static, Shell>, before: u64| {
        assert!(h.state().diagrams.new.is_none());
        assert_eq!(made(h), names(&["Sales"], &["Sales"]));
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        assert_eq!((made(h), revision(h)), (names(&["Sales"], &[]), before));
    };
    // Held from the first card on, then let go.
    let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales"]);
    click_id(&mut h, "workspace.tabs.add");
    hold(&mut h);
    assert_eq!(h.state().diagrams.new.as_ref().map(|n| (n.step, n.refused.clone())), Some((crate::diagrams::Step::Details, None)));
    assert!(has_keyboard(&h, "workspace.new-diagram.name"));
    assert_eq!(made(&h), names(&["Sales"], &[]), "nothing made unread");
    h.key_up(egui::Key::Enter);
    // Pressed in the name and held.
    let before = revision(&h);
    hold(&mut h);
    one_made(&mut h, before);
    // Pressed again and again.
    let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales"]);
    to_details(&mut h);
    let before = revision(&h);
    for _ in 0..4 {
        h.key_down(egui::Key::Enter);
        h.key_up(egui::Key::Enter);
    }
    h.run();
    one_made(&mut h, before);
    // Held on an empty name, it is refused once and the name keeps the keyboard.
    let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales"]);
    to_details(&mut h);
    type_name(&mut h, "");
    hold(&mut h);
    assert_eq!(h.state().diagrams.new.as_ref().and_then(|n| n.refused.clone()).as_deref(), Some("Name the diagram"));
    assert!(has_keyboard(&h, "workspace.new-diagram.name"));
    assert_eq!(made(&h), names(&["Sales"], &[]));
}

/// A row of the menu of what the diagram is of picked with Enter, or the menu closed with Escape,
/// gives the field the keyboard back, and the dialog stays.
#[test]
fn the_closed_menu_gives_its_field_the_keyboard_back() {
    for (press, owner) in [(egui::Key::Enter, "Billing"), (egui::Key::Escape, "Sales")] {
        let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales", "Billing"]);
        to_details(&mut h);
        focus(&mut h, "workspace.new-diagram.schema");
        key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
        focus(&mut h, "workspace.new-diagram.schema.1");
        key(&mut h, press, egui::Modifiers::NONE);
        let edit = h.state().diagrams.new.clone().expect("the dialog stays");
        assert_eq!((edit.menu, edit.owner), (None, owner_named(&h, owner)), "{press:?}");
        assert!(has_keyboard(&h, "workspace.new-diagram.schema"), "{press:?}");
    }
}
