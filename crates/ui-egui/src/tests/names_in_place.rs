//! A name typed in place, in Models and on a card, and a note's text: what is written of it when an agent
//! changes the model meanwhile, and what becomes of it when its field goes (AR-994).

use super::*;
use archforge_mof::Uuid;
use egui::{Key, Modifiers};

const EMPTY: &str = "A name can't be empty.";

fn run_in(h: &mut Harness<'static, Shell>, cmd: &str, params: serde_json::Value) {
    h.state_mut().session.as_mut().unwrap().execute(cmd, &params).unwrap();
    h.run();
}

/// The name the model has for `id`; none once it is gone.
fn name_now(h: &Harness<'static, Shell>, id: Uuid) -> Option<String> {
    let store = h.state().session.as_ref().unwrap().doc();
    store.by_uuid(id).filter(|o| store.is_alive(*o)).map(|o| archforge_core::name_of(store, o))
}

/// A workspace with the packages Desk and Till and more than Models has room for, the name of Desk open in
/// Models as F2 opens it; gives both.
fn desk_open() -> (Harness<'static, Shell>, Uuid, Uuid) {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    for name in ["Desk".to_string(), "Till".to_string()].into_iter().chain((0..60).map(|n| format!("Filler {n:02}"))) {
        h.state_mut().session.as_mut().unwrap().execute("sketch.package.add", &serde_json::json!({ "name": name })).unwrap();
    }
    h.run();
    let store = h.state().session.as_ref().unwrap().doc();
    let packages = sketch_packages(store);
    let (desk, till) = (store.uuid(packages[0]).unwrap(), store.uuid(packages[1]).unwrap());
    h.state_mut().explorer.scroll.offset = 0.0;
    h.run();
    click_id(&mut h, &row(desk));
    key(&mut h, Key::F2, Modifiers::NONE);
    assert_eq!(h.state().explorer.rename.as_ref().map(|r| (r.target, r.text.as_str())), Some((desk, "Desk")));
    (h, desk, till)
}

/// The id of the row of `id` in Models.
fn row(id: Uuid) -> String {
    format!("workspace.explorer.row.{id}")
}

/// Turns the wheel over Models by `dy` points.
fn scroll_models(h: &mut Harness<'static, Shell>, dy: f32) {
    let over = rect_of(h, "workspace.explorer.filter").center() + egui::vec2(0.0, 300.0);
    wheel(h, over, dy);
}

/// Why something was refused, at the foot of Models or over the canvas.
fn said(h: &Harness<'static, Shell>) -> Option<String> {
    let s = h.state();
    s.explorer.notice.clone().or_else(|| s.canvas.notice.clone())
}

/// Selects what the open name holds and types `text` over it.
fn type_over(h: &mut Harness<'static, Shell>, text: &str) {
    key(h, Key::A, Modifiers::COMMAND);
    if text.is_empty() {
        key(h, Key::Backspace, Modifiers::NONE);
    } else {
        h.event(egui::Event::Text(text.into()));
        h.run();
    }
}

type Leave = fn(&mut Harness<'static, Shell>, Uuid);

/// Every way the field of a name open in Models goes.
const LEFT_BY: [(&str, Leave); 9] = [
    ("the rail", |h, _| click_id(h, "workspace.explorers.diagrams")),
    ("folding Models away", |h, _| h.state_mut().state.explorer_collapsed = true),
    ("another element shown", |h, till| crate::explorer::show(h.state_mut(), till)),
    ("another element shown from Diagrams", |h, till| {
        click_id(h, "workspace.explorers.diagrams");
        crate::explorer::show(h.state_mut(), till);
    }),
    ("a filter without its row", |h, _| h.state_mut().explorer.filter = "till".into()),
    ("a filter typed", |h, _| {
        click_id(h, "workspace.explorer.filter");
        h.event(egui::Event::Text("till".into()));
    }),
    ("the wheel", |h, _| scroll_models(h, -600.0)),
    ("Home and back", |h, _| {
        h.state_mut().go_home();
        h.run();
        h.state_mut().activate(0);
    }),
    ("Home by its tab, and back", |h, _| {
        click_id(h, "workspace.header.home");
        h.state_mut().activate(0);
    }),
];

/// However its field goes, a name open in Models ends: what the person typed is written, once, whatever an
/// agent called the element meanwhile; a name left as it was writes nothing over that; one refused is given
/// up, and why is said. Nothing stays open out of sight, so the arrow keys and a switch of branches are free.
#[test]
fn a_name_open_in_models_ends_as_its_field_goes() {
    #[derive(Debug, Clone, Copy)]
    enum Meanwhile {
        Nothing,
        Renamed,
        Removed,
    }
    for (way, leave) in LEFT_BY {
        for typed in [None, Some("Shop"), Some("")] {
            for meanwhile in [Meanwhile::Nothing, Meanwhile::Renamed, Meanwhile::Removed] {
                let at = format!("{way}, typed {typed:?}, meanwhile {meanwhile:?}");
                let (mut h, desk, till) = desk_open();
                if let Some(text) = typed {
                    type_over(&mut h, text);
                }
                match meanwhile {
                    Meanwhile::Nothing => {}
                    Meanwhile::Renamed => {
                        run_in(&mut h, "sketch.package.rename", serde_json::json!({ "package": desk.to_string(), "name": "Counter" }))
                    }
                    Meanwhile::Removed => run_in(&mut h, "element.remove", serde_json::json!({ "ids": [desk.to_string()] })),
                }
                let (before, revision) = (name_now(&h, desk), h.state().session.as_ref().unwrap().revision());
                assert!(h.state().explorer.rename.is_some() || matches!(meanwhile, Meanwhile::Removed), "{at}");
                leave(&mut h, till);
                h.run();
                let written = typed == Some("Shop") && before.is_some();
                assert_eq!(name_now(&h, desk), if written { Some("Shop".into()) } else { before.clone() }, "{at}");
                assert_eq!(h.state().session.as_ref().unwrap().revision(), revision + u64::from(written), "{at}");
                assert!(h.state().explorer.rename.is_none() && !h.state().editing(), "{at}");
                assert_eq!(said(&h).as_deref(), (typed == Some("") && before.is_some()).then_some(EMPTY), "{at}");
            }
        }
    }
}

/// So does a name in sight: Enter, a click on another row or on the canvas writes one that the person changed,
/// and leaves an agent's name where they did not, blanks aside. One refused stays, to be corrected.
#[test]
fn a_name_left_as_it_was_takes_back_nothing() {
    let ways: [(&str, Leave); 3] = [
        ("Enter", |h, _| key(h, Key::Enter, Modifiers::NONE)),
        ("another row", |h, till| click_id(h, &row(till))),
        ("elsewhere", |h, _| click(h, egui::pos2(800.0, 500.0))),
    ];
    for (way, leave) in ways {
        for (typed, then) in
            [(None, "Counter"), (Some("Desk "), "Counter"), (Some("Desk"), "Counter"), (Some("Counter"), "Counter"), (Some("Shop"), "Shop")]
        {
            let (mut h, desk, till) = desk_open();
            if let Some(text) = typed {
                type_over(&mut h, text);
            }
            run_in(&mut h, "sketch.package.rename", serde_json::json!({ "package": desk.to_string(), "name": "Counter" }));
            let revision = h.state().session.as_ref().unwrap().revision();
            leave(&mut h, till);
            assert_eq!(name_now(&h, desk).as_deref(), Some(then), "{way}: {typed:?}");
            assert_eq!(h.state().session.as_ref().unwrap().revision(), revision + u64::from(then == "Shop"), "{way}: {typed:?}");
            assert!(h.state().explorer.rename.is_none(), "{way}: {typed:?}");
        }
        let (mut h, desk, till) = desk_open();
        type_over(&mut h, "");
        leave(&mut h, till);
        assert_eq!(name_now(&h, desk).as_deref(), Some("Desk"), "{way}");
        assert_eq!(h.state().explorer.rename.as_ref().and_then(|r| r.refused.as_deref()), Some(EMPTY), "{way}");
    }
}

/// On the canvas too: a card's name and a note's text left as they were opened write nothing over what an
/// agent wrote meanwhile, and what the person typed is written.
#[test]
fn a_text_on_the_canvas_left_as_it_was_takes_back_nothing() {
    for typed in [None, Some("Typed")] {
        let (mut h, customer, diagram) = diagram_harness();
        let customer = Uuid::parse(&customer).unwrap();
        let card = node_ids(&h).into_iter().min_by(|a, b| rect_of(&h, a).left().total_cmp(&rect_of(&h, b).left())).unwrap();
        let empty = egui::pos2(rect_of(&h, &card).left(), 900.0);
        let at = rect_of(&h, &card).left_top() + egui::vec2(60.0, 30.0);
        double_click(&mut h, at);
        assert_eq!(h.state().canvas.rename.as_ref().map(|r| r.element), Some(customer));
        if let Some(text) = typed {
            type_over(&mut h, text);
        }
        run_in(&mut h, "sketch.class.rename", serde_json::json!({ "class": customer.to_string(), "name": "Buyer" }));
        click(&mut h, empty);
        assert_eq!((name_now(&h, customer).as_deref(), h.state().canvas.rename.is_none()), (Some(typed.unwrap_or("Buyer")), true));

        let note = serde_json::json!({ "diagram": diagram, "text": "Why", "x": 100, "y": 320 });
        let note = h.state_mut().session.as_mut().unwrap().execute("diagram.note", &note).unwrap().value["id"].as_str().unwrap().to_string();
        h.run();
        let at = rect_of(&h, &format!("workspace.canvas.node.{note}")).center();
        (0..2).for_each(|_| click(&mut h, at));
        assert!(h.state().canvas.note_edit.is_some());
        if let Some(text) = typed {
            type_over(&mut h, text);
        }
        run_in(&mut h, "diagram.set-text", serde_json::json!({ "node": note, "text": "Because" }));
        click(&mut h, empty);
        let store = h.state().session.as_ref().unwrap().doc();
        let text = store.get(store.by_uuid(Uuid::parse(&note).unwrap()).unwrap(), archforge_diagram::node::TEXT).unwrap();
        assert_eq!((text.as_str(), h.state().canvas.note_edit.is_none()), (Some(typed.unwrap_or("Because")), true));
    }
}

/// The arrows pressed in the tree are the tree's: a card of the element selected stays where it is, though the
/// canvas had the keys before the click on the row.
#[test]
fn the_trees_arrows_move_no_card() {
    let (mut h, customer, _) = diagram_harness();
    let store = h.state().session.as_ref().unwrap().doc();
    let packages: Vec<Uuid> = sketch_packages(store).into_iter().map(|p| store.uuid(p).unwrap()).collect();
    h.state_mut().explorer.expanded.extend(packages);
    h.run();
    click(&mut h, egui::pos2(700.0, 900.0));
    click_id(&mut h, &format!("workspace.explorer.row.{customer}"));
    assert!(h.state().canvas.focused && h.state().explorer.focused);
    let revision = h.state().session.as_ref().unwrap().revision();
    for pressed in [Key::ArrowDown, Key::ArrowUp, Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight] {
        key(&mut h, pressed, Modifiers::NONE);
        assert_eq!(h.state().session.as_ref().unwrap().revision(), revision, "{pressed:?}");
    }
}

/// A name scrolled out of sight is done: Escape gives nothing up, the arrows move the selection, and what an
/// agent calls the element after that stays.
#[test]
fn a_name_scrolled_away_leaves_the_tree_its_keys() {
    let (mut h, desk, till) = desk_open();
    type_over(&mut h, "Shop");
    scroll_models(&mut h, -600.0);
    assert_eq!(name_now(&h, desk).as_deref(), Some("Shop"));
    key(&mut h, Key::Escape, Modifiers::NONE);
    run_in(&mut h, "sketch.package.rename", serde_json::json!({ "package": desk.to_string(), "name": "Counter" }));
    key(&mut h, Key::ArrowDown, Modifiers::NONE);
    let s = h.state().session.as_ref().unwrap();
    assert_eq!(s.view().selection.first().and_then(|o| s.doc().uuid(*o).ok()), Some(till));
    click_id(&mut h, "workspace.explorers.diagrams");
    assert_eq!(name_now(&h, desk).as_deref(), Some("Counter"));
}

/// It is open while any of its field shows, and no longer: a row just past the edge is laid out for Tab, and
/// nobody sees it.
#[test]
fn a_name_is_open_while_any_of_its_field_shows() {
    for (offset, open) in [(30.0, true), (45.0, false)] {
        let (mut h, desk, _) = desk_open();
        type_over(&mut h, "Shop");
        h.state_mut().explorer.scroll.offset = offset;
        h.run();
        assert_eq!(has_id(&h, "workspace.explorer.rename"), open, "{offset}");
        assert_eq!((h.state().explorer.rename.is_some(), name_now(&h, desk).as_deref() == Some("Shop")), (open, !open), "{offset}");
    }
}

/// F2 and Enter on a selected row that the wheel took away bring it back, its name open.
#[test]
fn a_name_opens_in_sight() {
    for opens in [Key::F2, Key::Enter] {
        let (mut h, desk, _) = desk_open();
        key(&mut h, Key::Escape, Modifiers::NONE);
        scroll_models(&mut h, -600.0);
        assert!(!has_id(&h, &row(desk)), "{opens:?}");
        key(&mut h, opens, Modifiers::NONE);
        h.run();
        assert!(has_id(&h, "workspace.explorer.rename"), "{opens:?}");
        type_over(&mut h, "Shop");
        key(&mut h, Key::Enter, Modifiers::NONE);
        assert_eq!(name_now(&h, desk).as_deref(), Some("Shop"), "{opens:?}");
    }
}

/// An agent at work takes no field from the person who types in it: neither the rows it adds above nor what it
/// selects elsewhere scroll it away. What it selected shows once the name is done.
#[test]
fn a_name_being_typed_stays_in_sight() {
    let (mut h, desk, till) = desk_open();
    key(&mut h, Key::Escape, Modifiers::NONE);
    h.state_mut().explorer.expanded.insert(desk);
    click_id(&mut h, &row(till));
    key(&mut h, Key::F2, Modifiers::NONE);
    type_over(&mut h, "Sh");
    let store = h.state().session.as_ref().unwrap().doc();
    let last = store.uuid(*sketch_packages(store).last().unwrap()).unwrap();
    for n in 0..40 {
        let class = serde_json::json!({ "package": desk.to_string(), "name": format!("Drawer {n}") });
        h.state_mut().session.as_mut().unwrap().execute("sketch.class.add", &class).unwrap();
    }
    run_in(&mut h, "view.select", serde_json::json!({ "ids": [last.to_string()] }));
    assert!(has_id(&h, "workspace.explorer.rename") && !has_id(&h, &row(last)));
    h.event(egui::Event::Text("op".into()));
    h.run();
    key(&mut h, Key::Enter, Modifiers::NONE);
    h.run();
    assert_eq!(name_now(&h, till).as_deref(), Some("Shop"));
    assert!(has_id(&h, &row(last)));
}

/// A name that opens as a notation asks for it, once it has made the element, ends the one before it: what the
/// person typed there is written.
#[test]
fn a_name_that_opens_writes_the_one_before() {
    let (mut h, desk, till) = desk_open();
    type_over(&mut h, "Shop");
    h.state_mut().cx(|cx| cx.requests.push(archforge_shell_api::cx::Request::NameInModels(till, "Till".into())));
    h.run();
    assert_eq!(name_now(&h, desk).as_deref(), Some("Shop"));
    assert_eq!(h.state().explorer.rename.as_ref().map(|r| r.target), Some(till));
}

/// A refused name that nobody types in holds no tree back: it is given up as the row selected next shows.
#[test]
fn a_refused_name_left_alone_gives_way() {
    let (mut h, desk, _) = desk_open();
    type_over(&mut h, "");
    click(&mut h, egui::pos2(800.0, 500.0));
    assert!(h.state().explorer.rename.is_some());
    let store = h.state().session.as_ref().unwrap().doc();
    let last = store.uuid(*sketch_packages(store).last().unwrap()).unwrap();
    run_in(&mut h, "view.select", serde_json::json!({ "ids": [last.to_string()] }));
    h.run();
    assert!(has_id(&h, &row(last)) && h.state().explorer.rename.is_none());
    assert_eq!((name_now(&h, desk).as_deref(), said(&h).as_deref()), (Some("Desk"), Some(EMPTY)));
}

/// Why a name was refused is said, in Models or over the canvas, until the element has another name, wherever
/// that is given, or is gone, or until the next name opens; nothing else takes it back.
#[test]
fn why_a_name_was_refused_goes_with_the_next_name() {
    let opens = |h: &mut Harness<'static, Shell>, id: Uuid| {
        if !h.state().explorer.drawn {
            click_id(h, "workspace.explorers.models");
        }
        click_id(h, &row(id));
        key(h, Key::F2, Modifiers::NONE);
    };
    let rename = |h: &mut Harness<'static, Shell>, id: Uuid, to: &str| {
        run_in(h, "sketch.package.rename", serde_json::json!({ "package": id.to_string(), "name": to }))
    };
    let next: [(&str, &dyn Fn(&mut Harness<'static, Shell>, Uuid, Uuid)); 4] = [
        ("Models", &|h, desk, _| opens(h, desk)),
        ("another name", &|h, _, till| opens(h, till)),
        ("an agent", &|h, desk, _| rename(h, desk, "Shop")),
        ("its removal", &|h, desk, _| run_in(h, "element.remove", serde_json::json!({ "ids": [desk.to_string()] }))),
    ];
    for (way, next) in next {
        for (away, leave) in LEFT_BY.into_iter().filter(|(away, _)| ["the rail", "the wheel"].contains(away)) {
            let (mut h, desk, till) = desk_open();
            type_over(&mut h, "");
            leave(&mut h, till);
            assert_eq!((said(&h).as_deref(), h.state().explorer.notice.is_some()), (Some(EMPTY), away == "the wheel"), "{way}, {away}");
            h.state_mut().explorer.scroll.offset = 0.0;
            rename(&mut h, till, "Drawer");
            h.state_mut().go_home();
            h.run();
            h.state_mut().activate(0);
            h.run();
            assert_eq!(said(&h).as_deref(), Some(EMPTY), "{way}, {away}: too early");
            next(&mut h, desk, till);
            h.run();
            assert_eq!(said(&h), None, "{way}, {away}");
        }
    }
}

/// A host that keeps the order in which it is told to write and to close.
#[derive(Default)]
struct Told(std::sync::Mutex<Vec<&'static str>>);

impl crate::ProjectHost for Told {
    fn create(&self, _: &std::path::Path, _: &str) -> std::sync::mpsc::Receiver<Result<crate::Opened, crate::CreateError>> {
        std::sync::mpsc::channel().1
    }

    fn write_model(&self, _: &std::path::Path, _: archforge_mof::Frozen, _: &'static archforge_notations::Notations) {
        self.0.lock().unwrap().push("write");
    }

    fn close(&self, _: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        self.0.lock().unwrap().push("close");
        std::sync::mpsc::channel().1
    }
}

/// Whatever closes a project or quits takes in a name open in Models before it looks for unsaved work: it asks
/// about one the person changed, and about nothing where they changed nothing or it is refused. Closing it
/// without a question hands the name over first, and nothing after.
#[test]
fn a_close_and_a_quit_take_in_a_name_open_in_models() {
    type Ends = fn(&mut Harness<'static, Shell>);
    let ways: [(&str, Ends); 4] = [
        ("a close", |h| h.state_mut().close_tab(0)),
        ("a close after a save", |h| {
            let path = h.state().tabs[0].path.clone();
            h.state_mut().close_after_save.push((path, 7));
            h.state_mut().finished_save(7, crate::SaveState::Saved(1));
        }),
        ("a quit", |h| {
            let ctx = h.ctx.clone();
            h.state_mut().start_quit(&ctx);
            h.state_mut().continue_quit(&ctx);
        }),
        ("a quit that waited for another project", |h| {
            let ctx = h.ctx.clone();
            h.state_mut().quitting = true;
            h.state_mut().continue_quit(&ctx);
        }),
    ];
    let open = |typed: Option<&str>| {
        let (mut h, desk, _) = desk_open();
        if let Some(text) = typed {
            type_over(&mut h, text);
        }
        let host = std::sync::Arc::new(Told::default());
        h.state_mut().services.projects = Some(host.clone());
        h.state_mut().session.as_mut().unwrap().mark_saved().unwrap();
        assert!(!h.state().tab_unsaved(0) && h.state().explorer.rename.is_some());
        (h, host, desk)
    };
    for (way, ends) in ways {
        for typed in [None, Some("Shop"), Some("")] {
            let (mut h, host, desk) = open(typed);
            ends(&mut h);
            let told = host.0.lock().unwrap().clone();
            let asked = matches!(h.state().ask, Some(crate::close_ask::Ask::Unsaved { .. }));
            assert_eq!(asked, typed == Some("Shop"), "{way}, typed {typed:?}");
            if asked {
                assert_eq!((name_now(&h, desk).as_deref(), told.contains(&"close")), (Some("Shop"), false), "{way}");
                assert!(!h.state().quit_confirmed(), "{way}");
            } else {
                assert!(told.last() == Some(&"close") || h.state().quit_confirmed(), "{way}, typed {typed:?}: {told:?}");
            }
        }
    }
    let (mut h, host, desk) = open(Some("Shop"));
    h.state_mut().close_tab_now(0);
    assert_eq!(*host.0.lock().unwrap(), ["write", "close"]);
    let parked = h.state().tabs[0].parked.as_ref().unwrap().session.as_ref().unwrap().doc();
    assert_eq!(archforge_core::name_of(parked, parked.by_uuid(desk).unwrap()), "Shop");
}
