//! The MVP's end-to-end tests: the real shell over the real project host, driven through
//! its controls as a user would, for each notation. UML: a new project from Home; a class diagram; classes placed with the
//! Class tool and named in place; an attribute and an operation added in Properties; one line of
//! each relationship kind drawn with the Relationship tool; undo and redo from the keyboard; Save;
//! the project closed and opened again from Home's recent list, its model and layout as they were.
//! ER: a new project; an ER diagram with its schema; two tables placed with the Entity tool; their
//! columns and primary keys in Properties; a one-to-many relationship chosen in the tool's popover
//! and drawn, its foreign key added; undo and redo; saved, closed, reopened and compared.
//! While the host works on its own threads the test draws only the frames the window asks for, as
//! the real window does, so a window that would wait for the pointer to move fails it.

use std::time::{Duration, Instant};

use archforge_ui_egui::{Folder, Services, Shell};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::test_host::Sandbox;

mod cut_off;

type H = Harness<'static, Shell>;

fn rect_of(h: &H, id: &str) -> egui::Rect {
    let w = h.state().widgets().iter().find(|w| w.id == id).unwrap_or_else(|| panic!("no control {id}"));
    egui::Rect::from_min_max(egui::pos2(w.rect[0], w.rect[1]), egui::pos2(w.rect[2], w.rect[3]))
}

fn click(h: &mut H, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.run();
}

fn click_on(h: &mut H, id: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
}

fn drag(h: &mut H, from: egui::Pos2, to: egui::Pos2) {
    h.event(egui::Event::PointerMoved(from));
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run();
    h.event(egui::Event::PointerMoved(to));
    h.run();
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run();
}

fn key(h: &mut H, key: egui::Key, modifiers: egui::Modifiers) {
    h.key_down_modifiers(modifiers, key);
    h.key_up_modifiers(modifiers, key);
    h.run();
}

fn type_text(h: &mut H, text: &str) {
    h.event(egui::Event::Text(text.into()));
    h.run();
}

/// The longest run of frames the window may ask for at once, each right after the last, before
/// the test calls it a window that never stops drawing. One answer from the host asks for one or
/// two such frames.
const AT_ONCE: usize = 30;

/// The delay the window asked for before its next frame; `Duration::MAX` when it asked for none.
fn asked(h: &H) -> Duration {
    h.output().viewport_output.get(&egui::ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay)
}

/// Waits until `done` holds, the host answering on its own threads, drawing only the frames the
/// window asks for, as the real window does: the next one once the delay it asked for has passed,
/// never one it did not ask for. A window that asks for no frame while `done` does not hold yet
/// would wait for the pointer to move, so the test fails there, naming the step. It draws one frame
/// at a time, not a harness `run`, whose few steps a chain of the host's answers can outlast on a
/// loaded machine; a window that asks for more than `AT_ONCE` frames in a row at once never stops
/// drawing and fails the test. Past a minute it fails too.
fn wait(h: &mut H, what: &str, done: impl Fn(&H) -> bool) {
    let started = Instant::now();
    let mut at_once = 0;
    while !done(h) {
        assert!(started.elapsed() < Duration::from_secs(60), "{what} did not happen in time");
        let delay = asked(h);
        assert!(delay != Duration::MAX, "{what}: the window asked for no frame and would wait for the pointer to move");
        at_once = if delay.is_zero() { at_once + 1 } else { 0 };
        assert!(at_once <= AT_ONCE, "{what}: the window asks for a frame at once on every frame and never stops drawing");
        std::thread::sleep(delay);
        h.step();
    }
}

/// Draws the frames the window asks for until it asks for none, so the reads it starts on its own
/// after an opening or a save (the versions, then the branches) have answered before the next
/// click. An answer that lands among a click's frames asks for frames of its own, and on a loaded
/// machine took a click past the harness's step limit.
fn settle(h: &mut H, what: &str) {
    wait(h, what, |h| asked(h) == Duration::MAX);
}

/// The open model's rows, as saving writes them: every element and every diagram's layout.
fn rows(h: &H) -> archforge_mof::rows::Rows {
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    archforge_mof::rows::snapshot(h.state().session.as_ref().expect("a model is open").doc(), &tables, &junctions).unwrap()
}

/// `rows` with each table's and each list's rows, their ranks with them, in one order, so two
/// snapshots of the same model compare equal whatever order their rows were read in.
fn sorted(mut rows: archforge_mof::rows::Rows) -> archforge_mof::rows::Rows {
    for t in &mut rows.tables {
        t.sort_by_key(|r| format!("{r:?}"));
    }
    for (j, ranks) in rows.junctions.iter_mut().zip(&mut rows.order.ranks) {
        let mut both: Vec<_> = j.drain(..).zip(ranks.drain(..).map(Some).chain(std::iter::repeat(None))).collect();
        both.sort_by_key(|(r, _)| format!("{r:?}"));
        for (r, rank) in both {
            j.push(r);
            ranks.extend(rank);
        }
    }
    rows
}

/// The node of the class named `name` on the open diagram, as the canvas registers it.
fn node_of(h: &H, name: &str) -> String {
    let s = h.state().session.as_ref().unwrap();
    let st = s.doc();
    let n = st
        .alive()
        .filter(|o| st.class_of(*o).ok() == Some(archforge_diagram::NODE))
        .find(|n| st.get(*n, archforge_diagram::node::ELEMENT).ok().and_then(|v| v.as_ref()).is_some_and(|e| archforge_core::name_of(st, e) == name))
        .unwrap_or_else(|| panic!("no node of {name}"));
    format!("workspace.canvas.node.{}", st.uuid(n).unwrap())
}

fn edges(h: &H) -> usize {
    let st = h.state().session.as_ref().unwrap().doc();
    st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_diagram::EDGE)).count()
}

/// The real shell over the real project host, in a folder of its own named after `journey`, on
/// Home: the harness, and the host's guard, which stops the host and removes the folder when the
/// test ends, failed or not.
fn start(journey: &str) -> (H, Sandbox) {
    let sandbox = Sandbox::named(&format!("acceptance-{journey}"), None);
    (window(&sandbox), sandbox)
}

/// The shell over `sandbox`'s project host, on Home.
fn window(sandbox: &Sandbox) -> H {
    archforge_ui_egui::i18n::set_language("en");
    let folder = sandbox.base.join("Documents/Archforge");
    std::fs::create_dir_all(&folder).unwrap();
    let services = Services {
        projects: Some(sandbox.host.clone()),
        ids: Some(std::sync::Arc::new(crate::services::fresh_id)),
        projects_folder: Some(Folder { path: folder.clone(), label: "Documents / Archforge".into() }),
        ..Services::default()
    };
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1000.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        Shell::new(services, &archforge_notations::NOTATIONS, &crate::SCREENS),
    );
    h.run();
    h
}

/// A new project named `name`, made from Home's start card, open and its model ready.
fn new_project(h: &mut H, name: &str) {
    click_on(h, "home.start.new-project");
    h.state_mut().new_project.as_mut().expect("the dialog opens").name = name.into();
    h.run();
    click_on(h, "new-project.create");
    wait(h, "the project opening", |h| h.state().session.is_some());
    settle(h, "the opened project's reads");
}

/// Save, close (nothing asks, since nothing is unsaved), and open the project again from Home's
/// recent list; gives the rows saved, to compare with what comes back.
fn save_close_reopen(h: &mut H) -> archforge_mof::rows::Rows {
    key(h, egui::Key::S, egui::Modifiers::COMMAND);
    wait(h, "the save", |h| h.state().session.as_ref().is_some_and(|x| !x.is_dirty()) && !h.state().is_saving());
    settle(h, "the saved project's reads");
    let saved = rows(h);
    click_on(h, "workspace.header.project.0.close");
    assert!(h.state().ask.is_none(), "a saved project closes without asking");
    wait(h, "the closing", |h| h.state().tabs.is_empty());
    click_on(h, "home.recent.0");
    wait(h, "the opening's answer", |h| !h.state().is_opening());
    assert!(h.state().session_error.is_none(), "{:?}", h.state().session_error);
    wait(h, "the opening again", |h| h.state().session.is_some());
    saved
}

/// A user models a class diagram through the real shell, saves, closes and reopens it unchanged.
#[test]
fn a_user_models_a_class_diagram_saves_it_closes_it_and_opens_it_again_as_it_was() {
    let (mut h, _sandbox) = start("uml");

    // 1. A new project from Home.
    new_project(&mut h, "Shop");
    assert_eq!(h.state().title(), "Shop — Archforge");

    // 2. A class diagram, its package made with it: the UML structure diagram card, then the class
    // diagram's, the type it starts on.
    click_on(&mut h, "workspace.tabs.add");
    click_on(&mut h, "workspace.new-diagram.type.uml.structure");
    click_on(&mut h, "workspace.new-diagram.continue");
    click_on(&mut h, "workspace.new-diagram.continue");
    h.state_mut().diagrams.new.as_mut().expect("New diagram opens").name = "Domain".into();
    h.run();
    click_on(&mut h, "workspace.new-diagram.create");
    assert!(h.state().diagrams.new.is_none());

    // 3. Five classes placed with the classifier tool, at its first kind, Class, and named in place.
    let canvas = rect_of(&h, "workspace.canvas");
    let c = canvas.center();
    for (name, dx, dy) in
        [("Order", -280.0, -170.0), ("Customer", 280.0, -170.0), ("Line", -280.0, 150.0), ("Payment", 280.0, 150.0), ("Card", 0.0, -40.0)]
    {
        click_on(&mut h, "workspace.tools.classifier");
        click(&mut h, c + egui::vec2(dx, dy));
        h.state_mut().canvas.rename.as_mut().unwrap_or_else(|| panic!("{name} is named in place")).text = name.into();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    }

    // 4. An attribute and an operation on Order, in Properties.
    let order = node_of(&h, "Order");
    click_on(&mut h, &order);
    h.state_mut().state.show_panel(archforge_ui_egui::state::Panel::Properties);
    h.run();
    click_on(&mut h, "workspace.properties.attributes.add");
    type_text(&mut h, "total");
    click_on(&mut h, "workspace.properties.member.type");
    let real = archforge_ui_egui_type_index(&h, "Real");
    click_on(&mut h, &format!("workspace.properties.member.type.{real}"));
    click_on(&mut h, "workspace.properties.member.apply");
    click_on(&mut h, "workspace.properties.operations.add");
    type_text(&mut h, "place");
    click_on(&mut h, "workspace.properties.member.apply");
    h.run();

    // 5. One line of each relationship kind.
    for (kind, from, to) in [
        ("association", "Customer", "Order"),
        ("directed", "Order", "Payment"),
        ("aggregation", "Customer", "Payment"),
        ("composition", "Order", "Line"),
        ("generalization", "Card", "Payment"),
        ("dependency", "Line", "Payment"),
    ] {
        click_on(&mut h, "workspace.tools.relationship-kinds");
        click_on(&mut h, &format!("workspace.relate.{kind}"));
        click_on(&mut h, "workspace.tools.relationship");
        let (a, b) = (rect_of(&h, &node_of(&h, from)).center(), rect_of(&h, &node_of(&h, to)).center());
        let before = edges(&h);
        drag(&mut h, a, b);
        assert_eq!(edges(&h), before + 1, "{kind} from {from} to {to}: {:?}", h.state().canvas.notice);
    }
    assert_eq!(edges(&h), 6);

    // 6. Undo and redo from the keyboard: the last two lines go and come back.
    click(&mut h, canvas.left_top() + egui::vec2(40.0, 40.0));
    let cmd = egui::Modifiers::COMMAND;
    key(&mut h, egui::Key::Z, cmd);
    key(&mut h, egui::Key::Z, cmd);
    assert_eq!(edges(&h), 4);
    key(&mut h, egui::Key::Z, cmd | egui::Modifiers::SHIFT);
    key(&mut h, egui::Key::Z, cmd | egui::Modifiers::SHIFT);
    assert_eq!(edges(&h), 6);

    // 7 and 8. Saved, closed and opened again from Home's recent list: the model and its layout
    // as they were, saved.
    let saved = save_close_reopen(&mut h);
    // The project hands rows back in id order, not the order they were made in: each table is
    // compared as the set of its rows.
    assert_eq!(sorted(rows(&h)), sorted(saved), "the model and its diagram come back exactly");
    assert!(!h.state().session.as_ref().unwrap().is_dirty());
    assert_eq!(h.state().title(), "Shop — Archforge");
}

/// The objects of class `class` in the open model.
fn count(h: &H, class: archforge_mof::ClassId) -> usize {
    let st = h.state().session.as_ref().unwrap().doc();
    st.alive().filter(|o| st.class_of(*o).ok() == Some(class)).count()
}

/// A column added to the selected table in Properties: its name, its type and whether it is the
/// table's primary key, then Apply.
fn add_column(h: &mut H, name: &str, ty: &str, primary_key: bool) {
    click_on(h, "workspace.properties.columns.add");
    let edit = archforge_er_ui::snapshot::er_table::column_edit_mut(archforge_ui_egui::testing::notation_states(h.state_mut()))
        .unwrap_or_else(|| panic!("{name}: the column editor opens"));
    edit.name = name.into();
    edit.ty = ty.into();
    edit.primary_key = primary_key;
    edit.not_null = primary_key;
    h.run();
    click_on(h, "workspace.properties.column.apply");
    assert!(
        archforge_er_ui::snapshot::er_table::column_edit(archforge_ui_egui::testing::notation_states_of(h.state())).is_none(),
        "{name}: Apply writes the column and closes the editor: {:?}",
        h.state().panels.notice
    );
}

/// A user models an ER diagram through the real shell, saves, closes and reopens it unchanged.
#[test]
fn a_user_models_an_er_diagram_saves_it_closes_it_and_opens_it_again_as_it_was() {
    // not a diagram kind: the journey's name, which names its sandbox
    let (mut h, _sandbox) = start("er");

    // 1. A new project from Home.
    new_project(&mut h, "Library");

    // 2. An ER diagram, its schema made with it.
    click_on(&mut h, "workspace.tabs.add");
    click_on(&mut h, "workspace.new-diagram.continue");
    h.state_mut().diagrams.new.as_mut().expect("New diagram opens").name = "Library schema".into();
    h.run();
    click_on(&mut h, "workspace.new-diagram.create");
    assert!(h.state().diagrams.new.is_none());
    assert_eq!(count(&h, archforge_er::SCHEMA), 1, "the diagram's schema is made with it");

    // 3. Two tables placed with the Entity tool and named in place.
    let canvas = rect_of(&h, "workspace.canvas");
    let c = canvas.center();
    for (name, dx) in [("Author", -260.0), ("Book", 260.0)] {
        click_on(&mut h, "workspace.tools.entity");
        click(&mut h, c + egui::vec2(dx, -60.0));
        h.state_mut().canvas.rename.as_mut().unwrap_or_else(|| panic!("{name} is named in place")).text = name.into();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    }
    assert_eq!(count(&h, archforge_er::ENTITY), 2);

    // 4. Columns in Properties, each table's first one its primary key.
    h.state_mut().state.show_panel(archforge_ui_egui::state::Panel::Properties);
    for (table, columns) in
        [("Author", [("author_id", "BIGINT", true), ("name", "TEXT", false)]), ("Book", [("book_id", "BIGINT", true), ("title", "TEXT", false)])]
    {
        let node = node_of(&h, table);
        click_on(&mut h, &node);
        for (name, ty, primary_key) in columns {
            add_column(&mut h, name, ty, primary_key);
        }
    }
    assert_eq!(count(&h, archforge_er::ATTRIBUTE), 4);
    assert_eq!(count(&h, archforge_er::PRIMARY_KEY), 2, "each table has its primary key");

    // 5. One to many, chosen in the Relationship tool's popover, drawn from Author to Book: the
    // line, and the foreign key with its column that it adds to Book.
    click(&mut h, canvas.left_top() + egui::vec2(40.0, 40.0));
    click_on(&mut h, "workspace.tools.relationship-types");
    click_on(&mut h, "workspace.cardinality.preset.0");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    click_on(&mut h, "workspace.tools.relationship");
    let (author, book) = (rect_of(&h, &node_of(&h, "Author")).center(), rect_of(&h, &node_of(&h, "Book")).center());
    drag(&mut h, author, book);
    assert_eq!(edges(&h), 1, "the relationship's line: {:?}", h.state().canvas.notice);
    assert_eq!(count(&h, archforge_er::RELATIONSHIP), 1);
    assert_eq!(count(&h, archforge_er::FOREIGN_KEY), 1, "drawing it adds Book's foreign key");
    assert_eq!(count(&h, archforge_er::ATTRIBUTE), 5, "and the column it refers to Author with");

    // 6. Undo and redo from the keyboard: the relationship, its key and column go and come back.
    click(&mut h, canvas.left_top() + egui::vec2(40.0, 40.0));
    let cmd = egui::Modifiers::COMMAND;
    key(&mut h, egui::Key::Z, cmd);
    assert_eq!((edges(&h), count(&h, archforge_er::FOREIGN_KEY), count(&h, archforge_er::ATTRIBUTE)), (0, 0, 4));
    key(&mut h, egui::Key::Z, cmd | egui::Modifiers::SHIFT);
    assert_eq!((edges(&h), count(&h, archforge_er::FOREIGN_KEY), count(&h, archforge_er::ATTRIBUTE)), (1, 1, 5));

    // 7 and 8. Saved, closed and opened again from Home's recent list: the model and its layout
    // as they were, saved.
    let saved = save_close_reopen(&mut h);
    assert_eq!(sorted(rows(&h)), sorted(saved), "the model and its diagram come back exactly");
    assert!(!h.state().session.as_ref().unwrap().is_dirty());
    assert_eq!(h.state().title(), "Library — Archforge");
}

/// A model the writer can't turn into rows is a write that failed, never lost silently: an agent's
/// save says why, and closing with Save asks before closing without writing. No command makes
/// such a model, so the test sets one in place.
#[test]
fn a_model_that_cannot_be_turned_into_rows_is_neither_saved_nor_closed_away() {
    use archforge_ui_egui::{ProjectHost, close_ask::Ask, control::answer};
    let (mut h, sandbox) = start("unbuildable");
    let host = &sandbox.host;
    new_project(&mut h, "Shop");
    let path = h.state().tabs[0].path.clone();
    let too_large = |st: &mut archforge_mof::Store| {
        let u = st.universe().clone();
        let class = u.classes().find(|c| u.class_name(*c) == "LiteralUnlimitedNatural").unwrap();
        let value = u.info(class).unwrap().stored.iter().copied().find(|p| u.prop(*p).is_some_and(|x| &*x.name == "value")).unwrap();
        let o = st.create(class).unwrap();
        st.set(o, value, archforge_mof::Value::Unlimited(Some(u64::MAX))).unwrap();
    };
    let mut session = archforge_notations::NOTATIONS.session_from_rows_repaired(&rows(&h), Box::new(crate::services::fresh_id), too_large).unwrap();
    session.execute("er.schema.add", &serde_json::json!({ "name": "shop" })).unwrap();
    h.state_mut().session = Some(session);
    h.step();
    wait(&mut h, "the write that fails", |_| host.writing(&path).error.is_some());
    let ticket = answer(h.state_mut(), "app.save", &serde_json::json!({})).unwrap()["ticket"].clone();
    h.step();
    wait(&mut h, "the save", |h| !h.state().is_saving());
    let failed = answer(h.state_mut(), "app.saved", &serde_json::json!({ "ticket": ticket })).unwrap_err();
    assert!(failed.contains("too large to store"), "{failed}");
    settle(&mut h, "the failed save's reads");

    click_on(&mut h, "workspace.header.project.0.close");
    assert!(matches!(h.state().ask, Some(Ask::Unsaved { .. })), "{:?}", h.state().ask);
    // Pressed without a harness run: the save's answer and the reads after it would outlast one.
    let at = rect_of(&h, "close-ask.save").center();
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.step();
    wait(&mut h, "the question after the save", |h| matches!(&h.state().ask, Some(Ask::CannotWrite { why, .. }) if why.contains("too large")));
    assert_eq!(h.state().tabs.len(), 1, "still open");
}

/// The rows of History, top first.
fn version_rows(s: &Shell) -> Vec<String> {
    let mut rows: Vec<_> = s.widgets().iter().filter(|w| w.id.starts_with("workspace.versions.row.") && w.id.matches('.').count() == 3).collect();
    rows.sort_by(|a, b| a.rect[1].total_cmp(&b.rect[1]));
    rows.into_iter().map(|w| w.id.clone()).collect()
}

/// Opens the details of the version `row` and Compare… there, and waits for what it finds: the
/// cards of the differences.
fn compared(h: &mut H, row: &str) -> usize {
    wait(h, "the version listed", |h| h.state().widgets().iter().any(|w| w.id == row));
    click_on(h, row);
    wait(h, "the details", |h| h.state().widgets().iter().any(|w| w.id == "workspace.version-details.compare"));
    click_on(h, "workspace.version-details.compare");
    wait(h, "the differences counted", |h| h.state().widgets().iter().any(|w| w.id == "workspace.version-compare.count"));
    h.state().widgets().iter().filter(|w| w.id.starts_with("workspace.version-compare.change.")).count()
}

/// A user saves two versions, then compares the older with current work, an unsaved change on top,
/// first from current work and then while the newer version is shown: the work set aside is what
/// it is compared with, not the version in view. Then the older with the newer, both read at their
/// revisions.
#[test]
fn a_user_compares_a_version_with_current_work_also_while_another_is_shown() {
    let (mut h, _sandbox) = start("compare");
    new_project(&mut h, "Shop");
    for schema in ["sales", "billing", "returns"] {
        h.state_mut().session.as_mut().unwrap().execute("er.schema.add", &serde_json::json!({ "name": schema })).unwrap();
        h.run();
        if schema != "returns" {
            key(&mut h, egui::Key::S, egui::Modifiers::COMMAND);
            wait(&mut h, "the version saved", |h| !h.state().is_saving() && h.state().session.as_ref().is_some_and(|x| !x.is_dirty()));
        }
    }
    click_on(&mut h, "workspace.explorers.source-control");
    wait(&mut h, "both versions listed", |h| version_rows(h.state()).len() == 2);
    let [newer, older] = <[String; 2]>::try_from(version_rows(h.state())).unwrap();
    assert_eq!(compared(&mut h, &older), 2, "billing and returns");
    click_on(&mut h, "workspace.version-compare.close");
    click_on(&mut h, &newer);
    click_on(&mut h, "workspace.version-details.view");
    wait(&mut h, "the newer version shown", |h| h.state().viewing().is_some());
    assert_eq!(compared(&mut h, &older), 2, "against the version in view, only billing");
    click_on(&mut h, "workspace.version-compare.after");
    click_on(&mut h, "workspace.version-compare.list.row.1");
    let changes = |h: &Shell| h.widgets().iter().filter(|w| w.id.starts_with("workspace.version-compare.change.")).count();
    wait(&mut h, "the newer version compared", |h| changes(h.state()) == 1);
}

/// Adds the schema `name` and saves it as a version.
fn saved_schema(h: &mut H, name: &str) {
    h.state_mut().session.as_mut().unwrap().execute("er.schema.add", &serde_json::json!({ "name": name })).unwrap();
    h.run();
    key(h, egui::Key::S, egui::Modifiers::COMMAND);
    wait(h, "the version saved", |h| !h.state().is_saving() && h.state().session.as_ref().is_some_and(|x| !x.is_dirty()));
    settle(h, "the saved project's reads");
}

/// A user saves a version on `main`, makes a branch, saves another there and goes back to `main`;
/// Compare then tells `main`'s version from the other branch's latest, which `main`'s line does not
/// hold.
#[test]
fn a_user_compares_a_version_with_another_branchs_latest() {
    let (mut h, sandbox) = start("compare-branch");
    new_project(&mut h, "Shop");
    saved_schema(&mut h, "sales");
    click_on(&mut h, "workspace.explorers.source-control");
    settle(&mut h, "the versions and branches read");
    click_on(&mut h, "workspace.versions.branches.new");
    type_text(&mut h, "side");
    click_on(&mut h, "branch-ask.create");
    wait(&mut h, "on the new branch", |h| {
        h.state().ask.is_none() && h.state().widgets().iter().any(|w| w.id == "workspace.versions.branch.row.side")
    });
    settle(&mut h, "the switch's reads");
    saved_schema(&mut h, "billing");
    click_on(&mut h, "workspace.versions.branch.row.main");
    wait(&mut h, "back on main", |h| !h.state().is_held() && version_rows(h.state()).len() == 1);
    settle(&mut h, "main's reads");
    let [sales] = <[String; 1]>::try_from(version_rows(h.state())).unwrap();
    h.state_mut().session.as_mut().unwrap().execute("er.schema.add", &serde_json::json!({ "name": "returns" })).unwrap();
    assert_eq!(compared(&mut h, &sales), 1, "returns, unsaved on main");
    click_on(&mut h, "workspace.version-compare.after");
    click_on(&mut h, "workspace.version-compare.list.row.3");
    let changes = |h: &Shell| h.widgets().iter().filter(|w| w.id.starts_with("workspace.version-compare.change.")).count();
    // The one difference is billing, which only the other branch holds: not returns, unsaved on main.
    let billing = |h: &H| h.query_by_label_contains("billing, ").is_some();
    wait(&mut h, "the other branch's latest compared", |h| changes(h.state()) == 1 && billing(h));
    // Deleted behind the list, which still offers it: the page says it can't be shown, translated.
    click_on(&mut h, "workspace.version-compare.close");
    let path = h.state().project.as_ref().unwrap().path.clone();
    archforge_ui_egui::ProjectHost::delete_branch(&*sandbox.host, &path, "side").recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
    assert_eq!(compared(&mut h, &sales), 1);
    click_on(&mut h, "workspace.version-compare.after");
    click_on(&mut h, "workspace.version-compare.list.row.3");
    let said = |h: &H| h.query_by_label_contains("This version can't be shown It isn't a version of this branch.").is_some();
    wait(&mut h, "the deleted branch said", said);
}

/// The names of the schemas in the open model.
fn schemas(h: &H) -> Vec<String> {
    let st = h.state().session.as_ref().unwrap().doc();
    let mut names: Vec<_> =
        st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_er::SCHEMA)).map(|o| archforge_core::name_of(st, o)).collect();
    names.sort();
    names
}

/// Clicks `id` and draws one frame, so that what the click asked of the host is still to come.
fn press(h: &mut H, id: &str) {
    let at = rect_of(h, id).center();
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.step();
}

/// Something else changes a row while a save runs that the user goes to another branch behind. The save is refused,
/// and so is the switch, as `main` can't take the work. In a new branch it is kept, and where going there at once
/// fails, the branch is chosen again from its row. What came from outside stays on `main`.
#[test]
fn a_user_keeps_work_that_was_refused_and_goes_to_the_branch_made_of_it() {
    use archforge_ui_egui::{ProjectHost, WriteError, close_ask::Ask};
    let (mut h, sandbox) = start("outside");
    let host = &sandbox.host;
    new_project(&mut h, "Shop");
    saved_schema(&mut h, "sales");
    let path = h.state().project.as_ref().unwrap().path.clone();
    ProjectHost::create_branch(&**host, &path, "side", None).recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
    click_on(&mut h, "workspace.explorers.source-control");
    settle(&mut h, "the versions and branches read");

    h.state_mut().session.as_mut().unwrap().execute("er.schema.add", &serde_json::json!({ "name": "mine" })).unwrap();
    h.run();
    assert_eq!(host.flush_for_test(&path), Ok(()));
    let by_hand = "UPDATE er_schema SET name = 'By hand' WHERE name = 'mine'";
    host.run_outside(&path, "main", by_hand);
    // The save looks only once the switch is asked for: before that the question would close.
    let (go, wait_for_it) = std::sync::mpsc::channel::<()>();
    let _held = host.on_writer(&path, move |_| wait_for_it.recv_timeout(Duration::from_secs(60)).map_err(|e| e.to_string()));
    h.state_mut().save();
    h.state_mut().ask_switch_branch("side".into()).unwrap();
    h.step();
    press(&mut h, "switch-ask.switch");
    assert!(h.state().is_held() && h.state().ask.is_none(), "it is on its way there");
    go.send(()).unwrap();
    let refused = |h: &H| !h.state().is_held() && matches!(h.state().ask, Some(Ask::Switch { .. }));
    wait(&mut h, "the switch's end", refused);
    settle(&mut h, "the refused switch's reads");
    assert!(h.query_by_label_contains("You are still on main and your work is unchanged.").is_some());
    assert_eq!(host.writing(&path).error, Some(WriteError::ChangedOutside));
    assert_eq!((schemas(&h), h.state().session.as_ref().unwrap().is_dirty()), (vec!["mine".to_string(), "sales".into()], true));
    click_on(&mut h, "switch-ask.close");

    click_on(&mut h, "workspace.versions.branches.new");
    type_text(&mut h, "kept");
    press(&mut h, "branch-ask.create");
    // The branch is there before the window hears of it, and somebody else is faster.
    assert!(host.flush_for_test(&path).is_err());
    host.run_outside(&path, "kept", by_hand);
    wait(&mut h, "the end of going there", refused);
    settle(&mut h, "the reads after that");
    assert!(h.query_by_label_contains("You are still on main and your work is unchanged.").is_some());
    click_on(&mut h, "switch-ask.close");
    host.run_outside(&path, "kept", "UPDATE er_schema SET name = 'mine' WHERE name = 'By hand'");
    click_on(&mut h, "workspace.versions.branch.row.kept");
    wait(&mut h, "on the new branch", |h| !h.state().is_held() && host.current_branch(&path).as_deref() == Some("kept"));
    settle(&mut h, "the switch's reads");
    assert!(h.state().ask.is_none() && host.writing(&path).error.is_none(), "{:?}", h.state().ask);
    assert_eq!((schemas(&h), h.state().session.as_ref().unwrap().is_dirty()), (vec!["mine".to_string(), "sales".into()], true));
    saved_schema(&mut h, "more");
    click_on(&mut h, "workspace.versions.branch.row.main");
    wait(&mut h, "back on main", |h| !h.state().is_held() && host.current_branch(&path).as_deref() == Some("main"));
    settle(&mut h, "main's reads");
    assert_eq!(schemas(&h), ["By hand", "sales"]);
}

/// How **New branch…** for `draft` ends in [`new_branch_tried`].
#[derive(Debug, Clone, Copy, PartialEq)]
enum Tried {
    /// Somebody made a branch of that name, and the dialog is cancelled.
    Taken,
    /// The branch is made, and the user keeps working where the answer running in Chat is asked about.
    KeepWorking,
    /// The branch is made, and somebody takes it away before the user gets there.
    Gone,
}

/// What is unsaved in [`new_branch_tried`].
#[derive(Debug, Clone, Copy, PartialEq)]
enum Unsaved {
    Nothing,
    Edit,
    /// An edit that was written and then undone: the model is as it was saved, but the project is not.
    Undo,
}

/// A user on `main` whose project something else has changed, after **New branch…** ended as `tried` says and
/// without the branch being reached. There is also the branch `side`.
fn new_branch_tried(tried: Tried, unsaved: Unsaved) -> (H, Sandbox, std::path::PathBuf) {
    use archforge_ui_egui::chat::{ChatEvent, TurnEnd};
    use archforge_ui_egui::{ProjectHost, chat_fixture, close_ask::Ask};
    let (mut h, sandbox) = start(&format!("tried-{tried:?}-{unsaved:?}"));
    let host = sandbox.host.clone();
    new_project(&mut h, "Shop");
    saved_schema(&mut h, "sales");
    let path = h.state().project.as_ref().unwrap().path.clone();
    ProjectHost::create_branch(&*host, &path, "side", None).recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
    saved_schema(&mut h, "more");
    let chat = chat_fixture::rig(h.state_mut(), true);
    click_on(&mut h, "workspace.explorers.source-control");
    settle(&mut h, "the versions and branches read");
    if unsaved != Unsaved::Nothing {
        h.state_mut().session.as_mut().unwrap().execute("er.schema.add", &serde_json::json!({ "name": "mine" })).unwrap();
        h.run();
        assert_eq!(host.flush_for_test(&path), Ok(()));
    }
    host.run_outside(&path, "main", "UPDATE er_schema SET name = 'By hand' WHERE name = 'more'");
    if unsaved == Unsaved::Undo {
        key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
    }
    let dirty = |h: &H| h.state().session.as_ref().unwrap().is_dirty();
    assert_eq!(dirty(&h), unsaved == Unsaved::Edit);

    match tried {
        Tried::Taken => host.run_outside(&path, "main", "CALL DOLT_BRANCH('draft')"),
        Tried::KeepWorking => chat_fixture::ask(h.state_mut(), "A long question"),
        Tried::Gone => {}
    }
    click_on(&mut h, "workspace.versions.branches.new");
    type_text(&mut h, "draft");
    press(&mut h, "branch-ask.create");
    match tried {
        Tried::Taken => {
            wait(&mut h, "the refusal", |h| h.query_all_by_label("That name is already in use.").next().is_some());
            click_on(&mut h, "branch-ask.cancel");
        }
        Tried::KeepWorking => {
            wait(&mut h, "the question", |h| matches!(h.state().ask, Some(Ask::StopChat { .. })));
            h.step();
            press(&mut h, "close-ask.keep");
            chat_fixture::emit(&chat, h.state_mut(), ChatEvent::TurnEnded(TurnEnd::Completed));
        }
        Tried::Gone => {
            // The branch is there before the window hears of it.
            assert_eq!(host.flush_for_test(&path).is_ok(), unsaved == Unsaved::Nothing);
            host.run_outside(&path, "main", "CALL DOLT_BRANCH('-D', '--force', 'draft')");
            wait(&mut h, "the end of going there", |h| !h.state().is_held() && matches!(h.state().ask, Some(Ask::Switch { .. })));
            click_on(&mut h, "switch-ask.close");
        }
    }
    settle(&mut h, "the reads after that");
    assert!(h.state().ask.is_none(), "{:?}", h.state().ask);
    assert_eq!((host.current_branch(&path).as_deref(), dirty(&h)), (Some("main"), unsaved == Unsaved::Edit));
    (h, sandbox, path)
}

/// With nothing unsaved, **New branch…** beside a change from outside takes the model on screen to the new branch.
/// Where that is not reached, nothing of it stays behind: the user goes to another branch and closes the project
/// as if it had not been chosen.
fn leaves_nothing_behind(tried: Tried) {
    use archforge_ui_egui::{ProjectHost, WriteError, Writing};
    let (mut h, sandbox, path) = new_branch_tried(tried, Unsaved::Nothing);
    let host = &sandbox.host;
    assert_eq!(host.writing(&path), Writing { pending: false, error: Some(WriteError::ChangedOutside) });
    click_on(&mut h, "workspace.versions.branch.row.side");
    wait(&mut h, "the switch's end", |h| !h.state().is_held());
    settle(&mut h, "the switch's reads");
    assert!(h.state().ask.is_none(), "{:?}", h.state().ask);
    assert_eq!((host.current_branch(&path).as_deref(), host.writing(&path)), (Some("side"), Writing::default()));
    assert_eq!(schemas(&h), ["sales"]);

    let (mut h, _sandbox, _) = new_branch_tried(tried, Unsaved::Nothing);
    click_on(&mut h, "workspace.header.project.0.close");
    assert!(h.state().ask.is_none(), "{:?}", h.state().ask);
    wait(&mut h, "the closing", |h| h.state().tabs.is_empty());
}

#[test]
fn a_new_branch_whose_name_is_taken_leaves_nothing_behind() {
    leaves_nothing_behind(Tried::Taken);
}

#[test]
fn a_new_branch_not_gone_to_because_of_chat_leaves_nothing_behind() {
    leaves_nothing_behind(Tried::KeepWorking);
}

#[test]
fn a_new_branch_that_cannot_be_gone_to_leaves_nothing_behind() {
    leaves_nothing_behind(Tried::Gone);
}

/// A branch made while Chat replies is gone to once Chat's question is answered, however long that takes, also when the
/// reply has ended by itself meanwhile. What changes until then stays where it was made.
#[test]
fn a_new_branch_waits_for_the_answer_to_chats_question() {
    use archforge_ui_egui::chat::{ChatEvent, TurnEnd};
    use archforge_ui_egui::{ProjectHost, chat_fixture, close_ask::Ask};
    let (mut h, sandbox) = start("chat-asks-first");
    let host = sandbox.host.clone();
    new_project(&mut h, "Shop");
    saved_schema(&mut h, "sales");
    let path = h.state().project.as_ref().unwrap().path.clone();
    let chat = chat_fixture::rig(h.state_mut(), true);
    click_on(&mut h, "workspace.explorers.source-control");
    settle(&mut h, "the versions and branches read");
    chat_fixture::ask(h.state_mut(), "A long question");
    click_on(&mut h, "workspace.versions.branches.new");
    type_text(&mut h, "draft");
    press(&mut h, "branch-ask.create");
    let asked = |h: &H| matches!(h.state().ask, Some(Ask::StopChat { .. }));
    wait(&mut h, "the question", asked);
    chat_fixture::emit(&chat, h.state_mut(), ChatEvent::TurnEnded(TurnEnd::Completed));
    h.state_mut().session.as_mut().unwrap().execute("er.schema.add", &serde_json::json!({ "name": "mine" })).unwrap();
    h.run_steps(5);
    assert_eq!(host.flush_for_test(&path), Ok(()));
    assert!(asked(&h) && !h.state().is_held() && host.current_branch(&path).as_deref() == Some("main"));
    press(&mut h, "close-ask.stop-chat");
    wait(&mut h, "on the new branch", |h| !h.state().is_held() && host.current_branch(&path).as_deref() == Some("draft"));
    settle(&mut h, "the switch's reads");
    assert_eq!(schemas(&h), ["sales"]);
    click_on(&mut h, "workspace.versions.branch.row.main");
    wait(&mut h, "back on main", |h| !h.state().is_held() && host.current_branch(&path).as_deref() == Some("main"));
    settle(&mut h, "main's reads");
    assert_eq!((schemas(&h), h.state().session.as_ref().unwrap().is_dirty()), (vec!["mine".to_string(), "sales".into()], true));
}

/// Work that is not in the project stops the switch and the closing after the same steps.
fn stays_protected(unsaved: Unsaved) {
    use archforge_ui_egui::{ProjectHost, WriteError, Writing, close_ask::Ask};
    for tried in [Tried::Taken, Tried::KeepWorking, Tried::Gone] {
        let (mut h, sandbox, path) = new_branch_tried(tried, unsaved);
        let (host, before) = (&sandbox.host, rows(&h));
        let waits = Writing { pending: true, error: Some(WriteError::ChangedOutside) };
        assert_eq!(host.writing(&path), waits, "{tried:?}");
        click_on(&mut h, "workspace.versions.branch.row.side");
        wait(&mut h, "the switch's end", |h| !h.state().is_held());
        settle(&mut h, "the refused switch's reads");
        assert!(matches!(h.state().ask, Some(Ask::Switch { .. })), "{tried:?}: {:?}", h.state().ask);
        assert!(h.query_by_label_contains("You are still on main and your work is unchanged.").is_some(), "{tried:?}");
        click_on(&mut h, "switch-ask.close");
        assert_eq!((host.current_branch(&path).as_deref(), host.writing(&path)), (Some("main"), waits), "{tried:?}");
        click_on(&mut h, "workspace.header.project.0.close");
        assert!(matches!(h.state().ask, Some(Ask::CannotWrite { .. })) && h.state().tabs.len() == 1, "{tried:?}: {:?}", h.state().ask);
        assert_eq!(sorted(rows(&h)), sorted(before), "{tried:?}");
    }
}

#[test]
fn an_edit_stays_protected_after_a_new_branch_not_reached() {
    stays_protected(Unsaved::Edit);
}

/// The model is as it was saved then, but the project still has the edit.
#[test]
fn an_undo_stays_protected_after_a_new_branch_not_reached() {
    stays_protected(Unsaved::Undo);
}

/// With nothing unsaved, the branch made beside a change from outside has what is on screen, and `main` the change.
#[test]
fn a_new_branch_beside_a_change_from_outside_has_what_was_saved() {
    use archforge_ui_egui::{ProjectHost, Writing};
    let (mut h, sandbox, path) = new_branch_tried(Tried::Taken, Unsaved::Nothing);
    let (host, before) = (&sandbox.host, rows(&h));
    click_on(&mut h, "workspace.versions.branches.new");
    type_text(&mut h, "kept");
    click_on(&mut h, "branch-ask.create");
    wait(&mut h, "on the new branch", |h| !h.state().is_held() && host.current_branch(&path).as_deref() == Some("kept"));
    settle(&mut h, "the switch's reads");
    assert!(h.state().ask.is_none() && !h.state().session.as_ref().unwrap().is_dirty(), "{:?}", h.state().ask);
    assert_eq!((sorted(rows(&h)), host.writing(&path)), (sorted(before), Writing::default()));
    click_on(&mut h, "workspace.versions.branch.row.main");
    wait(&mut h, "back on main", |h| !h.state().is_held() && host.current_branch(&path).as_deref() == Some("main"));
    settle(&mut h, "main's reads");
    assert_eq!(schemas(&h), ["By hand", "sales"]);
}

/// What a branch must hold: its versions, the newest last, and the work on it.
#[derive(Clone)]
struct Held {
    versions: Vec<archforge_mof::rows::Rows>,
    work: archforge_mof::rows::Rows,
}

/// A user's ordinary work in one project, at random, and what each branch must hold because of it. The project has one
/// version to begin with, as one without a version starts anew after Don't save.
struct Ordinary {
    h: H,
    sandbox: Sandbox,
    path: std::path::PathBuf,
    branch: String,
    held: std::collections::BTreeMap<String, Held>,
    dice: u64,
    names: usize,
    /// The ticket of the newest save seen.
    newest_save: u64,
    /// Where a run that is to be cut off notes what the project may hold; none for any other.
    notes: Option<std::sync::Arc<cut_off::Notes>>,
    /// Whether what goes on now is noted when it is done.
    noting: bool,
}

impl Ordinary {
    fn new(seed: u64) -> Ordinary {
        let (h, sandbox) = start("ordinary");
        Ordinary::in_window(h, sandbox, seed)
    }

    fn in_window(mut h: H, sandbox: Sandbox, seed: u64) -> Ordinary {
        new_project(&mut h, "Shop");
        let path = h.state().project.as_ref().unwrap().path.clone();
        let held = [("main".to_string(), Held { versions: vec![], work: sorted(rows(&h)) })].into();
        let dice = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut user = Ordinary { h, sandbox, path, branch: "main".into(), held, dice, names: 0, newest_save: 0, notes: None, noting: false };
        user.edit();
        user.save();
        user.press("workspace.explorers.source-control");
        user
    }

    /// One of `0..n`.
    fn roll(&mut self, n: usize) -> usize {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        (self.dice >> 20) as usize % n
    }

    fn one(&mut self, all: &[String]) -> String {
        all[self.roll(all.len())].clone()
    }

    fn name(&mut self, of: &str) -> String {
        self.names += 1;
        format!("{of}{}", self.names)
    }

    fn here(&mut self) -> &mut Held {
        self.held.get_mut(&self.branch).unwrap()
    }

    /// Does `act`, which changes what the branches must hold, and notes that where the run is to be cut off. The cut
    /// waits for the note.
    fn noted<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        self.noted_then(act, |_, _| ())
    }

    /// As [`Ordinary::noted`], and the cut waits for `then` too, which goes on with the notes.
    fn noted_then<T>(&mut self, act: impl FnOnce(&mut Self) -> T, then: impl FnOnce(&mut Self, &mut cut_off::Page)) -> T {
        let Some(notes) = self.notes.clone().filter(|_| !self.noting) else { return act(self) };
        let mut page = notes.page();
        self.noting = true;
        let done = act(self);
        self.noting = false;
        page.may_be(&self.branch, &self.held);
        then(self, &mut page);
        done
    }

    /// The work becomes a version, if it differs from the last one.
    fn saved(&mut self) {
        self.noted(|user| {
            let held = user.here();
            if held.versions.last() != Some(&held.work) {
                held.versions.push(held.work.clone());
            }
        });
    }

    /// The ticket of the newest save that has begun, whatever began it.
    fn newest_save(&mut self) -> u64 {
        while self.h.state().save_state(self.newest_save + 1) != archforge_ui_egui::SaveState::Forgotten {
            self.newest_save += 1;
        }
        self.newest_save
    }

    /// Does `act`, which asks for a save. The save that begins takes the work as it is now. With unsaved work one must
    /// begin, unless another one runs.
    fn ask_to_save(&mut self, act: impl FnOnce(&mut Self)) {
        self.noted(|user| {
            let before = user.newest_save();
            let state = user.h.state();
            let must = !state.is_saving() && state.session.as_ref().unwrap().is_dirty();
            act(user);
            let began = user.newest_save() > before;
            assert!(began || !must, "Save did nothing");
            if began {
                user.saved();
            }
        });
    }

    fn wait(&mut self, what: &str, done: impl Fn(&H) -> bool) {
        wait(&mut self.h, what, done);
    }

    /// Clicks the control `id` once it is there.
    fn press(&mut self, id: &str) {
        println!("  {id}");
        self.wait(id, |h| h.state().widgets().iter().any(|w| w.id == id));
        press(&mut self.h, id);
    }

    fn keys(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
        println!("  {modifiers:?} {key:?}");
        self.h.key_down_modifiers(modifiers, key);
        self.h.key_up_modifiers(modifiers, key);
        self.h.step();
    }

    /// Every edit leaves a name that was never there. So two edits never take each other back, and only undo and redo
    /// come to a model that was there before.
    fn edit(&mut self) {
        // All but the root package, which has the project's name.
        let of = |h: &H, class: archforge_mof::ClassId| -> Vec<String> {
            let st = h.state().session.as_ref().unwrap().doc();
            let all = st.alive().filter(|o| st.class_of(*o).ok() == Some(class) && archforge_core::name_of(st, *o) != "Shop");
            all.map(|o| st.uuid(o).unwrap().to_string()).collect()
        };
        let (packages, classes) = (of(&self.h, archforge_uml::PACKAGE), of(&self.h, archforge_uml::CLASS));
        let use_cases =
            |of: String, name: String| ("diagram.add", serde_json::json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": of, "name": name }));
        let kind = self.roll(12);
        if matches!(kind, 6 | 7) {
            let schema = serde_json::json!({ "name": self.name("schema") });
            self.h.state_mut().session.as_mut().unwrap().execute("er.schema.add", &schema).unwrap();
        }
        let (command, params) = match kind {
            1..4 if !packages.is_empty() => ("uml.class.add", serde_json::json!({ "package": self.one(&packages), "name": self.name("Class") })),
            4 if !classes.is_empty() => ("uml.class.rename", serde_json::json!({ "class": self.one(&classes), "name": self.name("Class") })),
            5 if !classes.is_empty() => ("uml.attribute.add", serde_json::json!({ "class": self.one(&classes), "name": self.name("attribute") })),
            6 if !classes.is_empty() => ("element.remove", serde_json::json!({ "ids": [self.one(&classes)] })),
            7 if !packages.is_empty() => ("element.remove", serde_json::json!({ "ids": [self.one(&packages)] })),
            8 if !packages.is_empty() => use_cases(self.one(&packages), self.name("Uses")),
            9 if !classes.is_empty() => use_cases(self.one(&classes), self.name("Uses")),
            // The first element of a kind needs a table of its own.
            10 | 11 if !packages.is_empty() => {
                let kinds = ["uml.interface.add", "uml.enumeration.add", "uml.data-type.add", "uml.primitive-type.add"];
                (kinds[self.roll(kinds.len())], serde_json::json!({ "package": self.one(&packages), "name": self.name("Kind") }))
            }
            _ => ("uml.package.add", serde_json::json!({ "name": self.name("package") })),
        };
        println!("  {command} {params}");
        self.works(|user| {
            user.h.state_mut().session.as_mut().unwrap().execute(command, &params).unwrap();
            user.h.step();
        });
    }

    /// Undo or redo. What it goes back to is up to the window.
    fn step_back(&mut self, modifiers: egui::Modifiers) {
        self.works(|user| user.keys(egui::Key::Z, egui::Modifiers::COMMAND | modifiers));
    }

    /// Does `act`, which changes nothing but the work.
    fn works(&mut self, act: impl FnOnce(&mut Self)) {
        let change = |user: &mut Self| {
            act(user);
            user.here().work = sorted(rows(&user.h));
        };
        self.noted_then(change, Self::rests_in);
    }

    fn save(&mut self) {
        self.ask_to_save(|user| user.keys(egui::Key::S, egui::Modifiers::COMMAND));
    }

    /// Goes to `branch`, which was just clicked or made. The question about unsaved work is also answered by staying.
    fn goes_to(&mut self, branch: &str) {
        use archforge_ui_egui::{ProjectHost, close_ask::Ask};
        let (host, path) = (self.sandbox.host.clone(), self.path.clone());
        let there = |h: &H| !h.state().is_held() && h.state().ask.is_none() && host.current_branch(&path).as_deref() == Some(branch);
        self.wait(branch, |h| matches!(h.state().ask, Some(Ask::Switch { .. })) || there(h));
        if self.h.state().ask.is_some() {
            let answer = ["switch-ask.switch", "switch-ask.save", "switch-ask.cancel"][self.roll(3)];
            if answer == "switch-ask.save" {
                self.saved();
            }
            self.press(answer);
            if answer == "switch-ask.cancel" {
                return;
            }
            self.wait(branch, there);
        }
        self.branch = branch.into();
    }

    fn new_branch(&mut self) {
        let name = self.name("branch");
        self.press("workspace.versions.branches.new");
        self.h.step();
        self.h.event(egui::Event::Text(name.clone()));
        self.h.step();
        let from = self.here().clone();
        self.noted(|user| user.held.insert(name.clone(), from));
        self.press("branch-ask.create");
        self.goes_to(&name);
    }

    fn others(&self) -> Vec<String> {
        self.held.keys().filter(|b| **b != self.branch).cloned().collect()
    }

    fn switch(&mut self, target: &str) {
        self.press(&format!("workspace.versions.branch.row.{target}"));
        self.goes_to(target);
    }

    /// Restores one of the last versions, where one of them differs from the work.
    fn restore(&mut self) {
        settle(&mut self.h, "the versions read");
        let (listed, held) = (version_rows(self.h.state()), self.here().clone());
        // The list shows as many as there is room for, the newest on top. One that reaches under the status bar, which
        // is 40 high, takes no click.
        let bar = self.h.ctx.content_rect().bottom() - 40.0;
        let shown = listed.into_iter().filter(|row| rect_of(&self.h, row).bottom() <= bar);
        let versions: Vec<_> = held.versions.iter().rev().zip(shown).take(4).filter(|(v, _)| **v != held.work).collect();
        if versions.is_empty() {
            return;
        }
        let (version, row) = &versions[self.roll(versions.len())];
        self.press(row);
        self.press("workspace.version-details.restore");
        // The work is kept as a version first. Then what the other version holds becomes the work, and a version too.
        self.saved();
        self.noted(|user| user.here().work = (*version).clone());
        self.saved();
        self.press("restore-ask.restore");
        self.wait("the restore", |h| !h.state().is_held());
    }

    /// Closes the project and opens it again. The question about unsaved work is also answered by staying, and then this
    /// is false. After Save it comes again when the save that ran has not taken all of the work. The work is there again
    /// as it was left, except after Don't save.
    fn close_and_open(&mut self) -> bool {
        self.press("workspace.header.project.0.close");
        loop {
            self.wait("the closing", |h| h.state().ask.is_some() || h.state().tabs.is_empty());
            if self.h.state().ask.is_none() {
                break;
            }
            let answer = ["close-ask.save", "close-ask.discard", "close-ask.cancel"][self.roll(3)];
            if answer == "close-ask.save" {
                self.ask_to_save(|user| user.press(answer));
                continue;
            }
            if answer == "close-ask.discard" {
                self.noted(|user| user.here().work = user.here().versions.last().unwrap().clone());
            }
            self.press(answer);
            if answer == "close-ask.cancel" {
                return false;
            }
        }
        self.press("home.recent.0");
        self.wait("the opening", |h| !h.state().is_opening() && h.state().session.is_some());
        true
    }

    /// What is on screen is the work of the branch, and nothing was refused.
    fn holds(&mut self) {
        use archforge_ui_egui::ProjectHost;
        let (state, host) = (self.h.state(), &self.sandbox.host);
        assert_eq!((host.writing(&self.path).error, &state.save_error, &state.session_error), (None, &None, &None));
        assert!(state.ask.is_none(), "{:?}", state.ask);
        assert_eq!(host.current_branch(&self.path).as_deref(), Some(&*self.branch));
        assert!(sorted(rows(&self.h)) == self.here().work, "{} holds something else than it must", self.branch);
    }

    /// One step. The next one comes at once now and then, before the project has answered.
    fn step(&mut self) {
        match self.roll(20) {
            0..8 => self.edit(),
            8 | 9 => self.step_back(egui::Modifiers::NONE),
            10 => self.step_back(egui::Modifiers::SHIFT),
            11..14 => self.save(),
            14 if self.held.len() < 5 => self.new_branch(),
            14..17 => {
                let others = self.others();
                if !others.is_empty() {
                    let target = self.one(&others);
                    self.switch(&target);
                }
            }
            17 | 18 => self.restore(),
            _ => _ = self.close_and_open(),
        }
        if self.roll(3) > 0 {
            settle(&mut self.h, "the project's answers");
        }
        self.holds();
        self.rests();
    }

    /// One step of any kind, each as likely as the others.
    fn any_step(&mut self) {
        match self.roll(7) {
            0 => self.edit(),
            1 => self.step_back(egui::Modifiers::NONE),
            2 => {
                self.edit();
                self.save();
            }
            // The list of branches has room for so many.
            3 if self.held.len() < 5 => self.new_branch(),
            4 => self.restore(),
            5 => _ = self.close_and_open(),
            _ => {
                let others = self.others();
                if !others.is_empty() {
                    let target = self.one(&others);
                    self.switch(&target);
                }
            }
        }
        self.rests();
    }

    /// Notes what is written by now, where the run is to be cut off.
    fn rests(&mut self) {
        if let Some(notes) = self.notes.clone() {
            self.rests_in(&mut notes.page());
        }
    }

    fn rests_in(&mut self, page: &mut cut_off::Page) {
        use archforge_ui_egui::{ProjectHost, Writing};
        // The window hands what changed over to the project with a frame.
        self.h.step();
        let state = self.h.state();
        if !state.is_held() && !state.is_saving() && state.ask.is_none() {
            page.handed_over();
            if self.sandbox.host.writing(&self.path) == Writing::default() {
                page.stands();
            }
        }
    }

    /// Closes the project for certain, opens it again and looks at every branch, each time as [`Ordinary::holds`] does.
    /// It closes when work could be lost most easily: while a save runs that began before the last edit or undo.
    fn look_at_all(&mut self) {
        self.edit();
        self.save();
        if self.roll(2) == 0 {
            self.edit();
        } else {
            self.step_back(egui::Modifiers::NONE);
        }
        while !self.close_and_open() {}
        self.holds();
        for branch in self.others() {
            while self.branch != branch {
                self.switch(&branch);
            }
            self.holds();
        }
    }
}

/// Ordinary work of one user, who has nothing but the window: edits, undo and redo, saves, new branches, switches,
/// restores, and the project closed and opened again. Nothing of it may look like a change from outside or fail, and
/// each branch holds its work, also after the project was opened again.
#[test]
#[ignore = "a long run"]
fn long_run_ordinary_work_in_the_window() {
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let first = given("LONG_SEED").unwrap_or(1028);
    for seed in first..first + given("LONG_ROUNDS").unwrap_or(10) {
        println!("seed {seed}");
        let mut user = Ordinary::new(seed);
        (0..60).for_each(|_| user.step());
        user.look_at_all();
        println!("  {} branches", user.held.len());
    }
}

/// The place of a built-in type in the type menu of a project with no types of its own: None
/// first, then the built-in types in their order.
fn archforge_ui_egui_type_index(_h: &H, label: &str) -> usize {
    ["None", "Integer", "String", "Boolean", "Real", "UnlimitedNatural"].iter().position(|l| *l == label).expect("a built-in type")
}

/// A secure store the test can look into after the host has used it, counting its reads.
struct Shared(std::sync::Arc<archforge_secrets::MemoryStore>, std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl archforge_secrets::SecretStore for Shared {
    fn get(&self, name: &archforge_secrets::SecretName) -> Result<archforge_secrets::Secret, archforge_secrets::SecretError> {
        self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.0.get(name)
    }
    fn set(&self, name: &archforge_secrets::SecretName, secret: &archforge_secrets::Secret) -> Result<(), archforge_secrets::SecretError> {
        self.0.set(name, secret)
    }
    fn delete(&self, name: &archforge_secrets::SecretName) -> Result<archforge_secrets::Deleted, archforge_secrets::SecretError> {
        self.0.delete(name)
    }
}

/// Draws frames until `done` holds, as the window does while its host works; fails past a budget.
fn until(h: &mut H, what: &str, done: impl Fn(&Shell) -> bool) {
    let start = Instant::now();
    while !done(h.state()) {
        assert!(start.elapsed() < Duration::from_secs(20), "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(10));
        h.run();
    }
}

/// Settings → AI Agents over the real agents host, its secure store an in-memory one and no program
/// on its PATH: a key typed into the page reaches the store whole, the page shows its last four,
/// it is replaced and removed there, and the preferences file never holds it.
#[test]
fn an_api_key_goes_to_the_secure_store_and_never_into_the_preferences() {
    use archforge_secrets::SecretStore;
    const CANARY: &str = "sk-ant-api03-CANARY-7a1e9f-do-not-store-4F2a";
    archforge_ui_egui::i18n::set_language("en");
    let base = std::env::temp_dir().join(format!("archforge-agents-acceptance-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let store = std::sync::Arc::new(archforge_secrets::MemoryStore::new());
    let reads = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let host = crate::agents::Agents::with(&base, Box::new(Shared(store.clone(), reads.clone())), archforge_agents::HostEnv::default());
    let services = Services { agents: Some(std::sync::Arc::new(host)), ..Services::default() };
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1400.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        Shell::new(services, &archforge_notations::NOTATIONS, &crate::SCREENS),
    );
    h.run();
    until(&mut h, "the look at start", |s| !s.agents.looking() && s.agents.look.claude != archforge_ui_egui::ai_agents::Program::NotLooked);
    assert_eq!(h.state().agents.look.claude, archforge_ui_egui::ai_agents::Program::Missing, "no program on an empty PATH");
    // Launching and Settings' Profile read no key: the store is first read by AI Agents.
    click_on(&mut h, "home.header.account");
    assert_eq!(reads.load(std::sync::atomic::Ordering::Relaxed), 0, "no key is read at launch");
    click_on(&mut h, "settings.nav.agents");
    until(&mut h, "the keys read", |s| s.agents.keys_known());
    assert_eq!(reads.load(std::sync::atomic::Ordering::Relaxed), 2, "both keys read once, when the page needed them");
    // Claude's program is missing here, so its card offers the install steps; Codex on an API key
    // offers the key field.
    h.state_mut().state.agents.codex_sign_in = archforge_ui_egui::ai_agents::CodexSignIn::ApiKey;
    h.state_mut().agents.look.codex = archforge_ui_egui::ai_agents::Program::Found { version: "0.166.0".into(), tested: true };
    h.run();
    click_on(&mut h, "settings.agents.codex.key");
    h.event(egui::Event::Text(CANARY.into()));
    h.run();
    click_on(&mut h, "settings.agents.codex.save");
    until(&mut h, "the key saved", |s| !s.agents.saving(archforge_ui_egui::ai_agents::Provider::Codex));
    assert_eq!(store.get(&archforge_secrets::SecretName::OPENAI_API_KEY).unwrap().expose(), CANARY, "the store holds the key whole");
    assert_eq!(h.state().agents.look.codex_key, archforge_ui_egui::ai_agents::Key::Saved { last4: "4F2a".into() });
    // The preferences, captured and written as the app writes them, hold no part of the key.
    crate::prefs::save(&base, &crate::prefs::capture(h.state())).unwrap();
    let written = std::fs::read_to_string(base.join(crate::prefs::FILE)).unwrap();
    assert!(written.contains("codex_sign_in"), "the agents' choices are in the file");
    for part in [CANARY, "CANARY", "7a1e9f", "4F2a"] {
        assert!(!written.contains(part), "the preferences hold {part:?}");
    }
    // Replace, then Remove.
    click_on(&mut h, "settings.agents.codex.replace");
    h.event(egui::Event::Text("sk-proj-second-key-0000-9c1E".into()));
    h.run();
    click_on(&mut h, "settings.agents.codex.save");
    until(&mut h, "the key replaced", |s| !s.agents.saving(archforge_ui_egui::ai_agents::Provider::Codex));
    assert_eq!(store.get(&archforge_secrets::SecretName::OPENAI_API_KEY).unwrap().expose(), "sk-proj-second-key-0000-9c1E");
    click_on(&mut h, "settings.agents.codex.remove");
    until(&mut h, "the key removed", |s| !s.agents.saving(archforge_ui_egui::ai_agents::Provider::Codex));
    assert!(matches!(store.get(&archforge_secrets::SecretName::OPENAI_API_KEY), Err(archforge_secrets::SecretError::NotFound { .. })));
    assert_eq!(h.state().agents.look.codex_key, archforge_ui_egui::ai_agents::Key::Absent);
    let _ = std::fs::remove_dir_all(&base);
}

/// On a system without a secure store the host says so, and a key handed to it anyway is refused,
/// never kept elsewhere.
#[test]
fn without_a_secure_store_the_host_keeps_no_key() {
    use archforge_ui_egui::ai_agents::{AgentHost, KeyText, Provider};
    let base = std::env::temp_dir().join(format!("archforge-agents-nostore-{}", std::process::id()));
    let host = crate::agents::Agents::with(&base, Box::new(archforge_secrets::MemoryStore::unavailable()), archforge_agents::HostEnv::default());
    let keys = host.read_keys().recv().unwrap();
    assert!(keys.store.missing(), "{keys:?}");
    let refused = host.save_key(Provider::Claude, KeyText::new("sk-ant-api03-canary-0000-4F2a".into()).unwrap()).recv().unwrap();
    assert!(refused.unwrap_err().contains("no secure credential store"));
    let _ = std::fs::remove_dir_all(&base);
}
