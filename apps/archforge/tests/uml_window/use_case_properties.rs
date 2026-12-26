//! What Properties say of a UML use case diagram (AR-994): its kind, its name and its context, the element
//! it is of, by path and kind as New diagram lists it; and Show in Models, which goes there.

use super::effective::cut_short;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, at, doc, drawn_library, library, prepared, reopened, run, select, spot, undo};
use super::*;
use archforge_uml::USE_CASE_DIAGRAM;
use egui::{Key, Modifiers};
use serde_json::json;

const CONTEXT: &str = "workspace.properties.context";
const SHOW: &str = "workspace.properties.context.show";
const NAME: &str = "workspace.properties.name";

/// Makes a use case diagram of `of` and selects it.
fn diagram_of(h: &mut Harness<'static, Shell>, of: &str, name: &str) -> String {
    let d = run(h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": of, "name": name }));
    select(h, &[&d]);
    d
}

/// What a screen reader says of the context in Properties, after its label.
fn context(h: &Harness<'static, Shell>) -> String {
    let (said, ..) = archforge_ui_egui::testing::said(h, CONTEXT).unwrap_or_else(|| panic!("no context in {:?}", ids(h)));
    said.strip_prefix("Context: ").unwrap_or_else(|| panic!("{said:?}")).to_string()
}

/// The name in Properties.
fn name_of_diagram(h: &Harness<'static, Shell>) -> String {
    use egui_kittest::kittest::NodeT as _;
    let id = archforge_shell_api::widgets::egui_id(NAME).accesskit_id();
    let node = h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == id).unwrap();
    node.accesskit_node().value().unwrap_or_default()
}

fn redo(h: &mut Harness<'static, Shell>) {
    h.state_mut().session.as_mut().unwrap().redo().unwrap();
    h.run();
}

/// The element selected, the row of it drawn in Models, and whether Models has the keys.
fn shown_in_models(h: &Harness<'static, Shell>, id: &str) -> bool {
    let selected = h.state().session.as_ref().unwrap().view().selection == [at(doc(h), id)];
    selected && ids(h).contains(&format!("workspace.explorer.row.{id}")) && h.state().explorer.focused
}

/// A diagram made in New diagram of a package, a class, a nested class, an association class or an interface
/// says at once what it is of, and so when the project is opened again and the diagram from Diagrams.
/// Show in Models goes there.
#[test]
fn properties_say_what_a_use_case_diagram_is_of() {
    for (picked, row, path, word) in [
        ("Services", 1, "Commerce platform › Services", "Package"),
        ("Desk", 4, "Commerce platform › Services › Desk", "Class"),
        ("Drawer", 5, "Commerce platform › Services › Desk › Drawer", "Class"),
        ("Booking", 7, "Commerce platform › Services › Booking", "Association class"),
        ("Catalogue", 8, "Commerce platform › Services › Catalogue", "Interface"),
    ] {
        let (mut h, made) = library(ThemeKind::Light, SIZE);
        press(&mut h, "workspace.explorers.diagrams");
        press(&mut h, &format!("workspace.diagrams.group.{USE_CASE_DIAGRAM}.add"));
        press(&mut h, "workspace.new-diagram.schema");
        press(&mut h, &format!("workspace.new-diagram.schema.{row}"));
        press(&mut h, "workspace.new-diagram.create");
        let d = h.state().canvas.active.expect("it opens");
        let mut again = reopened(&h);
        press(&mut again, "workspace.explorers.diagrams");
        press(&mut again, &format!("workspace.diagrams.row.{d}"));
        for h in [&mut h, &mut again] {
            assert_eq!((name_of_diagram(h).as_str(), context(h)), (picked, format!("{path} · {word}")));
            let shown = painted(h);
            for text in ["UML use case diagram", "Context", word, "Show in Models"] {
                assert!(shown.iter().any(|t| t == text), "{picked}: {text} in {shown:?}");
            }
            // A long one is cut from its front.
            let field = texts_in(h, rect_of(h, CONTEXT));
            assert!(matches!(&field[..], [(t, _)] if path.ends_with(t.trim_start_matches("… › ")) && t.ends_with(picked)), "{picked}: {field:?}");
            assert!(!ids(h).contains(&"workspace.properties.schema".to_string()), "{picked}: said once");
            press(h, SHOW);
            assert!(shown_in_models(h, &made[picked]), "{picked}: {:?}", ids(h));
        }
    }
}

/// Two classes of one name are told apart by their paths, and what is of the project's own package says so.
#[test]
fn contexts_of_one_name_are_told_apart() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    let root = {
        let st = doc(&h);
        let services = at(st, &made["Services"]);
        st.uuid(st.container(services).unwrap().unwrap().0).unwrap().to_string()
    };
    let mut said = Vec::new();
    for of in [&made["Desk"], &made["Shop.Desk"], &made["Services"], &made["Rooms.Services"], &root] {
        diagram_of(&mut h, of, "Goals");
        said.push(context(&h));
    }
    assert_eq!(
        said,
        [
            "Commerce platform › Services › Desk · Class",
            "Commerce platform › Shop › Desk · Class",
            "Commerce platform › Services · Package",
            "Commerce platform › Services › Rooms › Services · Class",
            "Commerce platform · Package",
        ]
    );
}

/// The context follows every change made elsewhere: its own name, its package's
/// name, a move to another package, and each undone and redone. The diagram's name stays.
#[test]
fn the_context_follows_the_model_and_the_diagrams_name_stays() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    let d = diagram_of(&mut h, &made["Drawer"], "Goals");
    let mut was = context(&h);
    assert_eq!(was, "Commerce platform › Services › Desk › Drawer · Class");
    for (cmd, params, now) in [
        ("uml.class.rename", json!({ "class": made["Drawer"], "name": "Tray" }), "Commerce platform › Services › Desk › Tray · Class"),
        ("uml.package.rename", json!({ "package": made["Services"], "name": "Library" }), "Commerce platform › Library › Desk › Tray · Class"),
        ("uml.class.rename", json!({ "class": made["Desk"], "name": "Counter" }), "Commerce platform › Library › Counter › Tray · Class"),
        (
            "uml.class.move",
            json!({ "class": made["Desk"], "package": made["Rooms"] }),
            "Commerce platform › Library › Rooms › Counter › Tray · Class",
        ),
        ("uml.package.move", json!({ "package": made["Rooms"], "to": made["Shop"] }), "Commerce platform › Shop › Rooms › Counter › Tray · Class"),
    ] {
        run(&mut h, cmd, params);
        // A move selects what it moved.
        select(&mut h, &[&d]);
        assert_eq!((context(&h).as_str(), name_of_diagram(&h).as_str()), (now, "Goals"), "{cmd}");
        undo(&mut h);
        select(&mut h, &[&d]);
        assert_eq!((&context(&h), name_of_diagram(&h).as_str()), (&was, "Goals"), "{cmd}: undone");
        redo(&mut h);
        select(&mut h, &[&d]);
        assert_eq!(context(&h), now, "{cmd}: redone");
        was = now.to_string();
    }
}

/// The name typed in Properties is the diagram's alone, undone and redone in one step. The context takes no
/// press and no key: the keyboard goes from the name to Show in Models, past it.
#[test]
fn the_diagram_is_renamed_and_its_context_is_not() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    diagram_of(&mut h, &made["Desk"], "Desk");
    let before = context(&h);
    let at = rect_of(&h, NAME).center();
    click(&mut h, at);
    key(&mut h, Key::A, Modifiers::COMMAND);
    h.event(egui::Event::Text("Goals".into()));
    h.run();
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!((name_of_diagram(&h).as_str(), context(&h)), ("Goals", before.clone()));
    undo(&mut h);
    assert_eq!((name_of_diagram(&h).as_str(), context(&h)), ("Desk", before.clone()));
    redo(&mut h);
    assert_eq!((name_of_diagram(&h).as_str(), context(&h)), ("Goals", before.clone()));
    let was = rows_now(&h);
    press(&mut h, CONTEXT);
    h.event(egui::Event::Text("x".into()));
    h.run();
    assert_eq!((rows_now(&h) == was, context(&h)), (true, before), "nothing to change there");
    let at = rect_of(&h, NAME).center();
    click(&mut h, at);
    key(&mut h, Key::Tab, Modifiers::NONE);
    assert!(h.ctx.memory(|m| m.has_focus(archforge_shell_api::widgets::egui_id(SHOW))));
}

/// The context removed takes its diagram along, and a package removed hands its diagram up: Properties
/// say what is there then, and what was there once it is undone.
#[test]
fn a_context_removed_leaves_nothing_of_it_in_properties() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    let d = diagram_of(&mut h, &made["Shop.Desk"], "Selling");
    run(&mut h, "element.remove", json!({ "ids": [made["Shop.Desk"]] }));
    assert!(!ids(&h).contains(&CONTEXT.to_string()));
    undo(&mut h);
    select(&mut h, &[&d]);
    assert_eq!(context(&h), "Commerce platform › Shop › Desk · Class");
    diagram_of(&mut h, &made["Rooms"], "Rooms");
    run(&mut h, "element.remove", json!({ "ids": [made["Rooms"]] }));
    assert_eq!(context(&h), "Commerce platform › Services · Package");
    undo(&mut h);
    assert_eq!(context(&h), "Commerce platform › Services › Rooms · Package");
}

/// What Archforge cannot create yet has its path and kind too. Show in Models is there only where Models
/// has a row to go to, and goes there.
#[test]
fn only_a_context_with_a_row_in_models_is_shown_there() {
    let (mut h, made) = prepared(ThemeKind::Light, SIZE);
    for (of, said) in [
        ("Kiosk", "Services › Kiosk · Component"),
        ("Lend a book", "Services › Kiosk › Lend a book · Use case"),
        ("Sort returns", "Services › Sort returns · Activity"),
        ("Shift", "Services › Desk › Shift · State machine"),
        ("Desk", "Services › Desk · Class"),
    ] {
        diagram_of(&mut h, &made[of], "Goals");
        assert_eq!(context(&h), format!("Commerce platform › {said}"));
        assert_eq!(ids(&h).contains(&SHOW.to_string()), of == "Desk", "{of}");
        // As the tree itself has it, with every row open.
        if h.state().explorer.expanded.is_empty() {
            press(&mut h, "workspace.explorer.fold-all");
        }
        let row = format!("workspace.explorer.row.{}", made[of]);
        assert_eq!(ids(&h).contains(&row), of == "Desk", "{of}");
    }
}

/// A path too long for Properties is cut from its front, so that the element's own name shows, and is
/// whole on hover and for a screen reader; the kind's word and the button read whole, in both
/// appearances, in every language the test fonts have the letters of.
#[test]
fn a_long_path_is_cut_from_its_front_and_whole_on_hover() {
    for (theme, lang) in ["en", "de", "es", "fr", "pt-PT"].into_iter().flat_map(|lang| [(ThemeKind::Light, lang), (ThemeKind::Dark, lang)]) {
        let (mut h, made) = library(theme, SIZE);
        h.state_mut().state.language = lang.to_string();
        run(&mut h, "uml.package.rename", json!({ "package": made["Services"], "name": "Services for everyone who borrows and returns" }));
        diagram_of(&mut h, &made["Booking"], "Goals");
        let (said, off, _) = archforge_ui_egui::testing::said(&h, CONTEXT).unwrap();
        let whole = "Commerce platform › Services for everyone who borrows and returns › Booking";
        assert!(said.contains(whole) && !off, "{lang}: {said}");
        let field = rect_of(&h, CONTEXT);
        let shown = texts_in(&h, field);
        assert!(matches!(&shown[..], [(t, _)] if t.ends_with("› Booking") && t != whole), "{lang}: {shown:?}");
        assert!(!painted(&h).iter().any(|t| t.contains(whole)), "{lang}");
        let (cut, button) = (cut_short(&h), archforge_ui_egui::testing::said(&h, SHOW).unwrap().0);
        assert!(painted(&h).contains(&button) && !cut.contains(&button), "{lang}: {button}");
        assert!(rect_of(&h, SHOW).right() <= field.right(), "{lang}: {button} keeps to the panel");
        assert_eq!(archforge_ui_egui::testing::unnamed(&h), Vec::<String>::new(), "{lang}");
        h.event(egui::Event::PointerMoved(field.center()));
        rest(&mut h);
        assert!(painted(&h).iter().any(|t| t.starts_with(whole)), "{lang}: {:?}", painted(&h));
    }
}

/// A card's Open in Models brings the row into sight in the same way, though it is the one Models showed
/// last and its package was folded since.
#[test]
fn open_in_models_opens_the_rows_folded_since() {
    let (mut h, made, cards) = drawn_library();
    let row = format!("workspace.explorer.row.{}", made["Till"]);
    select(&mut h, &[&made["Till"]]);
    h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Models);
    h.run();
    assert!(ids(&h).contains(&row));
    h.state_mut().explorer.expanded.clear();
    h.run();
    assert!(!ids(&h).contains(&row), "folded");
    let card = spot(&h, &cards, "Till");
    right_click(&mut h, card);
    press(&mut h, "workspace.canvas.menu.open");
    assert!(ids(&h).contains(&row));
}

/// What the context `o` of a diagram reads as, worked out here from who holds whom: its path and its kind's
/// word. Two that would read the same are told apart by words in brackets, which this leaves out.
fn reads(st: &archforge_mof::Store, o: archforge_mof::Obj) -> (Vec<String>, &'static str) {
    let mut path: Vec<String> = std::iter::successors(Some(o), |o| st.container(*o).ok().flatten().map(|(c, _)| c))
        .filter(|o| st.class_of(*o) != Ok(archforge_core::MODEL))
        .map(|o| archforge_core::name_of(st, o))
        .collect();
    path.reverse();
    let word = match st.class_of(o).unwrap() {
        c if c == archforge_uml::PACKAGE => "Package",
        c if c == archforge_uml::INTERFACE => "Interface",
        _ => "Class",
    };
    (path, word)
}

/// `rounds` models, a seed for each from `first` on: with a use case diagram each, packages, classes and an
/// interface are renamed, moved, removed, undone and redone, and Models is folded, filtered, left and
/// scrolled, in any order. Each diagram looked at says what it is of as the model has it then, Show in Models
/// goes to that, and in the end no two say the same.
fn contexts_at_random(first: u64, rounds: u64) {
    const NAMES: [&str; 5] = ["Desk", "Services", "Rooms", "Till", "Shop"];
    for seed in first..first + rounds {
        let mut next = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut under = |n: usize| {
            next ^= next >> 12;
            next ^= next << 25;
            next ^= next >> 27;
            usize::try_from(next.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33).unwrap() % n
        };
        let (mut h, made) = library(ThemeKind::Light, SIZE);
        let packages = ["Services", "Shop", "Rooms"];
        let elements = [("Desk", "class"), ("Shop.Desk", "class"), ("Drawer", "class"), ("Rooms.Services", "class"), ("Catalogue", "interface")];
        let of: Vec<&str> = packages.into_iter().chain(elements.map(|(name, _)| name)).collect();
        let diagrams: Vec<String> = of.iter().map(|of| diagram_of(&mut h, &made[of], &format!("Goals of {of}"))).collect();
        let mut did = Vec::new();
        for _ in 0..30 {
            let (package, to, name) = (packages[under(3)], packages[under(3)], NAMES[under(5)]);
            let (element, kind) = elements[under(5)];
            let step = under(12);
            did.push((step, package, to, element, name));
            let (package, to, element) = (&made[package], &made[to], &made[element]);
            // Refused or not, there is a model to say something of.
            let mut may = |cmd: &str, params| drop(archforge_ui_egui::testing::run(h.state_mut(), cmd, params));
            match step {
                0 | 1 => may("uml.package.rename", json!({ "package": package, "name": name })),
                2 | 3 => may(&format!("uml.{kind}.rename"), json!({ kind: element, "name": name })),
                4 => may("uml.package.move", json!({ "package": package, "to": to })),
                5 => may(&format!("uml.{kind}.move"), json!({ kind: element, "package": to })),
                6 => may("element.remove", json!({ "ids": [if under(2) == 0 { package } else { element }] })),
                7 | 8 => drop(h.state_mut().session.as_mut().unwrap().undo()),
                9 => drop(h.state_mut().session.as_mut().unwrap().redo()),
                10 => h.state_mut().explorer.expanded.clear(),
                _ => {
                    h.state_mut().explorer.filter = name.to_lowercase();
                    h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
                }
            }
            h.run();
            let n = under(diagrams.len());
            let again = format!("{}, {did:?}, again with LONG_SEED={seed} LONG_ROUNDS=1", of[n]);
            let Some(d) = doc(&h).by_uuid(archforge_mof::Uuid::parse(&diagrams[n]).unwrap()) else { continue };
            select(&mut h, &[&diagrams[n]]);
            let st = doc(&h);
            let context_of = st.get(d, archforge_diagram::diagram::ELEMENT).unwrap().as_ref().unwrap();
            let (id, (path, word)) = (st.uuid(context_of).unwrap().to_string(), reads(st, context_of));
            let said = context(&h);
            let (said_path, said_word) = said.rsplit_once(" · ").unwrap();
            let bare: Vec<&str> = said_path.split(" › ").map(|part| part.split(" (").next().unwrap()).collect();
            assert_eq!((bare, said_word), (path.iter().map(String::as_str).collect(), word), "{again}");
            assert_eq!(name_of_diagram(&h), format!("Goals of {}", of[n]), "{again}");
            if under(2) == 0 {
                press(&mut h, SHOW);
                assert!(shown_in_models(&h, &id), "{again}");
            }
        }
        // Each context says something else, whatever the names have become.
        let mut said = std::collections::BTreeMap::new();
        for d in &diagrams {
            let Some(o) = doc(&h).by_uuid(archforge_mof::Uuid::parse(d).unwrap()) else { continue };
            let of = doc(&h).get(o, archforge_diagram::diagram::ELEMENT).unwrap().as_ref().unwrap();
            select(&mut h, &[d]);
            let other = said.insert(context(&h), of);
            assert!(other.is_none_or(|other| other == of), "{said:?}, {did:?}, again with LONG_SEED={seed} LONG_ROUNDS=1");
        }
    }
}

/// Whatever is done to the model and to Models, in any order, the context is right and found.
#[test]
fn the_context_is_right_after_any_changes() {
    contexts_at_random(994, 6);
}

/// The changes of [`the_context_is_right_after_any_changes`], many more of them and others every day.
#[test]
#[ignore = "a long run"]
fn long_run_the_context_after_any_changes() {
    let given = |name: &str, or: u64| std::env::var(name).map_or(or, |s| s.parse().unwrap());
    contexts_at_random(given("LONG_SEED", 994), given("LONG_ROUNDS", 400));
}

/// `rounds` models, a seed for each from `first` on, of packages, classes, nested classes and association
/// classes with names that read like others, that are what others are told apart by, or none. The context of a
/// diagram of each is word for word its row in New diagram, which is read among all of them.
fn lookalikes_at_random(first: u64, rounds: u64) {
    const NAMES: [&str; 12] = [
        "Rooms",
        "rooms (1)",
        "Rooms (Class)",
        "Rooms (Package)",
        "Services › Rooms",
        "Chair",
        "Chair (1)",
        "chair (2)",
        "Desk → Loan",
        "Desk → Loan (1)",
        "Services::Desk → Services::Loan",
        "",
    ];
    for seed in first..first + rounds {
        let mut next = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut under = |n: usize| {
            next ^= next >> 12;
            next ^= next << 25;
            next ^= next >> 27;
            usize::try_from(next.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33).unwrap() % n
        };
        // Tall enough for the list to show every row.
        let mut h = workspace_harness(ThemeKind::Light, egui::vec2(SIZE.x, 2400.0));
        let services = run(&mut h, "uml.package.add", json!({ "name": "Services" }));
        let shop = run(&mut h, "uml.package.add", json!({ "name": "Shop" }));
        let mut ends = Vec::new();
        for package in [&services, &shop] {
            ends.push(["Desk", "Loan"].map(|name| run(&mut h, "uml.class.add", json!({ "package": package, "name": name }))));
        }
        let (mut packages, mut classes) = (vec![services, shop], ends.concat());
        for _ in 0..16 {
            let (package, class, name) = (&packages[under(packages.len())], &classes[under(classes.len())], NAMES[under(NAMES.len())]);
            let [from, _] = &ends[under(2)];
            let [_, to] = &ends[under(2)];
            // A name taken there, or none where one is needed, is refused.
            let mut may = |cmd: &str, params| archforge_ui_egui::testing::run(h.state_mut(), cmd, params).ok()?["id"].as_str().map(str::to_string);
            match under(6) {
                0 => packages.extend(may("uml.package.add", json!({ "parent": package, "name": name }))),
                1 | 2 => classes.extend(may("uml.class.add", json!({ "package": package, "name": name }))),
                3 => classes.extend(may("uml.nested.add", json!({ "owner": class, "kind": "class", "name": name }))),
                _ => classes.extend(may("uml.association-class.add", json!({ "from": from, "to": to, "name": name }))),
            }
        }
        select(&mut h, &[]);
        press(&mut h, "workspace.tabs.add");
        press(&mut h, &format!("workspace.new-diagram.type.{USE_CASE_DIAGRAM}"));
        press(&mut h, "workspace.new-diagram.continue");
        press(&mut h, "workspace.new-diagram.schema");
        let rows: Vec<String> = owner_rows(&h).into_iter().map(|(_, said)| said).collect();
        key(&mut h, Key::Escape, Modifiers::NONE);
        key(&mut h, Key::Escape, Modifiers::NONE);
        let of: Vec<String> = archforge_uml::contexts::all(doc(&h)).into_iter().map(|o| doc(&h).uuid(o).unwrap().to_string()).collect();
        let again = format!("again with LONG_SEED={seed} LONG_ROUNDS=1");
        assert_eq!(rows.len(), of.len() + 1, "{rows:?}, {again}");
        for (of, row) in of.iter().zip(&rows) {
            diagram_of(&mut h, of, "Goals");
            assert_eq!(context(&h), *row, "among {rows:?}, {again}");
        }
    }
}

/// A context reads as its row in New diagram does, whatever else reads almost the same.
#[test]
fn a_context_reads_as_its_row_among_lookalikes() {
    lookalikes_at_random(994, 6);
}

/// [`a_context_reads_as_its_row_among_lookalikes`] for many more models, and others every day.
#[test]
#[ignore = "a long run"]
fn long_run_a_context_reads_as_its_row_among_lookalikes() {
    let given = |name: &str, or: u64| std::env::var(name).map_or(or, |s| s.parse().unwrap());
    lookalikes_at_random(given("LONG_SEED", 994), given("LONG_ROUNDS", 300));
}

/// A probe in release: how much longer the window takes for a change to the model with a use case diagram
/// selected, whose Properties are read anew for it, than with nothing selected. The model has 10,000 elements
/// that can all have one, 100 packages of 99 classes each; the diagram's own class is renamed. Whole frames
/// are timed, drawn without a screen, so without the graphics card's part, the slowest of the three after
/// each change, 60 of each in turn, so that whatever else the machine does weighs on both. The bar is a
/// quarter of one screen refresh, 4 ms, for the difference of the medians. Run with `cargo test --release
/// -p archforge --test uml_window -- --ignored --nocapture a_change_with_a_use_case_diagram_selected`.
#[test]
#[ignore = "a measurement, in release"]
fn a_change_with_a_use_case_diagram_selected_takes_little_longer() {
    let mut h = workspace_harness(ThemeKind::Light, SIZE);
    let mut class = String::new();
    for p in 0..100 {
        let s = h.state_mut().session.as_mut().unwrap();
        let mut add = |cmd: &str, params| s.execute(cmd, &params).unwrap().value["id"].as_str().unwrap().to_string();
        let package = add("uml.package.add", json!({ "name": format!("Area {p:02}") }));
        for c in 0..99 {
            class = add("uml.class.add", json!({ "package": package, "name": format!("Entity {p:02}{c:02}") }));
        }
    }
    let d = diagram_of(&mut h, &class, "Goals");
    let mut times = [Vec::new(), Vec::new()];
    for n in 0..120 {
        let with = n % 2;
        select(&mut h, if with == 1 { std::slice::from_ref(&d) } else { &[] }.iter().map(String::as_str).collect::<Vec<_>>().as_slice());
        let rename = json!({ "class": class, "name": format!("Renamed {n}") });
        h.state_mut().session.as_mut().unwrap().execute("uml.class.rename", &rename).unwrap();
        let frame = |()| {
            let started = std::time::Instant::now();
            h.step();
            started.elapsed().as_secs_f64() * 1000.0
        };
        times[with].push([(); 3].map(frame).into_iter().fold(0.0, f64::max));
        assert!(with == 0 || context(&h).ends_with(&format!("Renamed {n} · Class")));
    }
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    println!("A CHANGE TO THE MODEL ({build}), 10,000 elements:");
    let [without, with] = times.map(|mut t| {
        t.sort_by(f64::total_cmp);
        println!("median {:.3} ms, 95th percentile {:.3} ms, range {:.3} to {:.3} ms", t[t.len() / 2], t[t.len() * 95 / 100], t[0], t[t.len() - 1]);
        t[t.len() / 2]
    });
    println!("with a use case diagram selected, the second, {:.3} ms more; the bar is 4 ms", with - without);
    assert!(with - without <= 4.0, "{with:.3} ms beside {without:.3} ms");
}
