//! A UML use case diagram in the window (AR-991): its card and its details in New diagram, its one
//! undo step, its group in Diagrams, its canvas, which holds notes and actors alone (these in `actor_figures`), and its words in every
//! language.

use super::effective::cut_short;
use super::toolbars::press;
use super::*;
use archforge_mof::Uuid;
use archforge_ui_egui::diagrams::Step;
use archforge_uml::defaults::{DefaultDiagram, resolve};
use archforge_uml::{STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM};

/// The window the tests draw.
const SIZE: egui::Vec2 = egui::vec2(1600.0, 1000.0);

/// The use case diagram's card in New diagram.
fn card() -> String {
    format!("workspace.new-diagram.type.{USE_CASE_DIAGRAM}")
}

/// Runs `cmd` on the open model; the id it answers, if any.
fn run(h: &mut Harness<'static, Shell>, cmd: &str, params: serde_json::Value) -> String {
    let made = archforge_ui_egui::testing::run(h.state_mut(), cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run();
    made["id"].as_str().unwrap_or_default().to_string()
}

/// A workspace with `packages` under the root, nothing selected.
fn with_packages(theme: ThemeKind, packages: &[&str]) -> Harness<'static, Shell> {
    let mut h = workspace_harness(theme, SIZE);
    for name in packages {
        run(&mut h, "uml.package.add", serde_json::json!({ "name": name }));
    }
    run(&mut h, "view.select", serde_json::json!({ "ids": [] }));
    h
}

/// The id of the package named `name`.
fn package(h: &Harness<'static, Shell>, name: &str) -> Uuid {
    let st = h.state().session.as_ref().unwrap().doc();
    let found = archforge_uml::commands::all_packages(st).into_iter().find(|p| archforge_core::name_of(st, *p) == name);
    st.uuid(found.unwrap_or_else(|| panic!("no package {name}"))).unwrap()
}

/// The model's packages by name, and its diagrams by kind and name, each in order.
fn held(h: &Harness<'static, Shell>) -> (Vec<String>, Vec<(String, String)>) {
    let st = h.state().session.as_ref().unwrap().doc();
    let mut packages: Vec<String> = archforge_uml::commands::all_packages(st).into_iter().map(|p| archforge_core::name_of(st, p)).collect();
    let text = |d, p| st.get(d, p).unwrap().as_str().unwrap_or_default().to_string();
    let mut diagrams: Vec<(String, String)> = st
        .alive()
        .filter(|o| st.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM))
        .map(|d| (text(d, archforge_diagram::diagram::KIND), text(d, archforge_diagram::diagram::NAME)))
        .collect();
    packages.sort();
    diagrams.sort();
    (packages, diagrams)
}

/// What [`held`] gives for `packages` and use case diagrams named `diagrams`.
fn holds(packages: &[&str], diagrams: &[&str]) -> (Vec<String>, Vec<(String, String)>) {
    (packages.iter().map(|p| p.to_string()).collect(), diagrams.iter().map(|d| (USE_CASE_DIAGRAM.to_string(), d.to_string())).collect())
}

/// The name and the context the open dialog holds.
fn edit(h: &Harness<'static, Shell>) -> (String, Option<Uuid>) {
    h.state().diagrams.new.as_ref().map(|n| (n.name.clone(), n.of.element())).expect("the dialog is open")
}

/// The step the dialog is at; none when it is closed.
fn step(h: &Harness<'static, Shell>) -> Option<Step> {
    h.state().diagrams.new.as_ref().map(|n| n.step)
}

/// Opens New diagram, picks the use case card and goes on to its details.
fn to_details(h: &mut Harness<'static, Shell>) {
    press(h, "workspace.tabs.add");
    press(h, &card());
    press(h, "workspace.new-diagram.continue");
    assert_eq!(step(h), Some(Step::Details));
}

/// Picks the row `n` of Context.
fn pick_context(h: &mut Harness<'static, Shell>, n: usize) {
    press(h, "workspace.new-diagram.schema");
    press(h, &format!("workspace.new-diagram.schema.{n}"));
}

/// Types `text` over the whole name.
fn type_name(h: &mut Harness<'static, Shell>, text: &str) {
    press(h, "workspace.new-diagram.name");
    key(h, egui::Key::A, egui::Modifiers::COMMAND);
    h.event(egui::Event::Text(text.into()));
    h.run();
}

/// One Undo, or one Redo.
fn history(h: &mut Harness<'static, Shell>, redo: bool) {
    let s = h.state_mut().session.as_mut().unwrap();
    if redo {
        s.redo().unwrap()
    } else {
        s.undo().unwrap()
    };
    h.run();
}

/// The first step offers the use case diagram on a third card beside the others, wide enough to
/// read, its name read out as a choice; it leads to a second step of two with the name and the
/// Context. In an empty project the context is the project's root, whose name the diagram is given;
/// Create, by the button or by Enter, makes both in one undo step and opens the diagram. In light and
/// dark.
#[test]
fn an_empty_project_makes_a_use_case_diagram_of_its_root_in_one_undo_step() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for (theme, by_enter) in [(ThemeKind::Light, false), (ThemeKind::Dark, true)] {
        let mut h = workspace_harness(theme, SIZE);
        let before = h.state().session.as_ref().unwrap().undo_label().map(str::to_string);
        press(&mut h, "workspace.tabs.add");
        let cards =
            [archforge_er::DIAGRAM_KIND, STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM].map(|k| rect_of(&h, &format!("workspace.new-diagram.type.{k}")));
        assert!(cards.windows(2).all(|w| w[0].right() < w[1].left() && w[0].top() == w[1].top()), "{theme:?}: side by side, {cards:?}");
        assert!(cards.iter().all(|c| c.width() >= 240.0), "{theme:?}: {cards:?}");
        assert_eq!(h.get_by_label("UML use case diagram").accesskit_node().role(), egui::accesskit::Role::RadioButton, "{theme:?}");
        press(&mut h, &card());
        for text in ["Step 1 of 2 · Choose what the diagram shows", "UML use case diagram", "Actors, goals and system boundaries."] {
            assert!(painted(&h).iter().any(|t| t == text), "{theme:?}: {text} in {:?}", painted(&h));
        }
        press(&mut h, "workspace.new-diagram.continue");
        for text in ["New UML use case diagram", "Step 2 of 2 · Name it and say what it is of", "Name", "Context"] {
            assert!(painted(&h).iter().any(|t| t == text), "{theme:?}: {text} in {:?}", painted(&h));
        }
        assert_eq!(edit(&h), ("Commerce platform".into(), None), "{theme:?}: the project's root, still to be made");
        assert_eq!(h.get_by_label("Context: Commerce platform").accesskit_node().role(), egui::accesskit::Role::Button, "{theme:?}");
        if by_enter {
            key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        } else {
            press(&mut h, "workspace.new-diagram.create");
        }
        assert_eq!(step(&h), None, "{theme:?}: {:?}", h.state().diagrams.new);
        let made = holds(&["Commerce platform"], &["Commerce platform"]);
        assert_eq!(held(&h), made, "{theme:?}");
        let st = h.state().session.as_ref().unwrap().doc();
        let open = st.by_uuid(h.state().canvas.active.expect("it opens at once")).unwrap();
        assert_eq!(st.get(open, archforge_diagram::diagram::ELEMENT).unwrap().as_ref(), archforge_uml::commands::root_package(st), "{theme:?}");
        history(&mut h, false);
        assert_eq!(held(&h), holds(&[], &[]), "{theme:?}: one undo takes both back");
        assert_eq!(h.state().session.as_ref().unwrap().undo_label().map(str::to_string), before, "{theme:?}: and nothing else");
        history(&mut h, true);
        assert_eq!(held(&h), made, "{theme:?}: one redo brings both back");
    }
}

/// The use case diagram's card shows an actor joined to a goal inside a system's boundary, all of it
/// inside the card: the actor's head, body, arms and legs, the line from it to the goal, and the
/// goal, filled and ringed. In light and dark.
#[test]
fn the_use_case_cards_sketch_joins_an_actor_to_a_goal() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, SIZE);
        press(&mut h, "workspace.tabs.add");
        let card = rect_of(&h, &card());
        let (mut goal, mut heads, mut lines, mut boxes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for shape in drawn(&h) {
            match shape {
                egui::Shape::Ellipse(e) => goal.push(egui::Rect::from_center_size(e.center, e.radius * 2.0)),
                egui::Shape::Circle(c) if card.contains(c.center) => {
                    heads.push(egui::Rect::from_center_size(c.center, egui::Vec2::splat(c.radius * 2.0)))
                }
                egui::Shape::LineSegment { points, .. } if card.contains(points[0]) => lines.push(points),
                egui::Shape::Rect(r) if card.contains_rect(r.rect) => boxes.push(r.rect),
                _ => {}
            }
        }
        let at = format!("{theme:?}: goal {goal:?}, head {heads:?}, lines {lines:?}");
        assert!(goal.len() == 2 && goal[0] == goal[1] && card.contains_rect(goal[0]), "{at}, the card {card:?}");
        assert!(boxes.iter().any(|b| b.contains_rect(goal[0]) && b.width() < card.width() / 2.0), "{at}: inside a boundary, {boxes:?}");
        let [head] = heads[..] else { panic!("{at}: one head") };
        assert!(head.right() < goal[0].left() && lines.iter().flatten().all(|p| card.contains(*p)), "{at}");
        // Of the lines, one stands under the head and one lies across it; two legs part from its foot,
        // to the left and to the right; the last leads from the arm to the goal's edge.
        let middle = head.center().x;
        let upright = |l: &[egui::Pos2; 2]| l[0].x == middle && l[1].x == middle;
        let level = |l: &[egui::Pos2; 2]| l[0].y == l[1].y && l[0].x < middle && l[1].x > middle;
        let (body, arms) = (lines.iter().find(|l| upright(l)).expect(&at), lines.iter().find(|l| level(l)).expect(&at));
        assert!(body[0].y > head.center().y && (body[0].y..body[1].y).contains(&arms[0].y), "{at}");
        let leg = |to: fn(f32, f32) -> bool| lines.iter().any(|l| l.contains(&body[1]) && l.iter().any(|p| p.y > body[1].y && to(p.x, middle)));
        assert!(leg(|x, mid| x < mid) && leg(|x, mid| x > mid), "{at}: two legs");
        let edge = goal[0].left();
        assert!(lines.iter().any(|l| l[0] == arms[1] && (l[1].x - edge).abs() < 2.0 && goal[0].y_range().contains(l[1].y)), "{at}: joined");
        assert_eq!(lines.len(), 5, "{at}");
    }
}

/// The shapes the last frame painted, those another holds one by one.
fn drawn(h: &Harness<'static, Shell>) -> Vec<egui::Shape> {
    /// Collects `s`, or the shapes it holds, into `out`.
    fn walk(s: &egui::Shape, out: &mut Vec<egui::Shape>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => out.push(s.clone()),
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

/// A diagram of each kind is of the package or the schema chosen, not of the first one, and of the
/// new one where a new one is asked for. A use case diagram and its new package are one undo step; a
/// structure diagram's package and an ER diagram's schema stay a step of their own, as they were.
#[test]
fn a_diagram_is_of_what_was_chosen_and_undone_as_it_was_made() {
    for (kind, one_step) in [(USE_CASE_DIAGRAM, true), (STRUCTURE_DIAGRAM, false), (archforge_er::DIAGRAM_KIND, false)] {
        for new in [false, true] {
            let at = format!("{kind}, of a new one: {new}");
            let mut h = with_packages(ThemeKind::Light, &["Billing", "Sales"]);
            for schema in ["billing", "Sales"] {
                run(&mut h, "er.schema.add", serde_json::json!({ "name": schema }));
            }
            run(&mut h, "view.select", serde_json::json!({ "ids": [] }));
            let before = h.state().session.as_ref().unwrap().undo_label().map(str::to_string);
            press(&mut h, "workspace.tabs.add");
            press(&mut h, &format!("workspace.new-diagram.type.{kind}"));
            while step(&h) != Some(Step::Details) {
                press(&mut h, "workspace.new-diagram.continue");
            }
            press(&mut h, "workspace.new-diagram.schema");
            let rows = owner_rows(&h);
            press(&mut h, &rows[rows.len() - if new { 1 } else { 2 }].0);
            type_name(&mut h, if new { "Support" } else { "Goals" });
            press(&mut h, "workspace.new-diagram.create");
            assert_eq!(step(&h), None, "{at}: {:?}", h.state().diagrams.new);
            // What each diagram is of, by name, and whether something named Support is there.
            let made = |h: &Harness<'static, Shell>| {
                let st = h.state().session.as_ref().unwrap().doc();
                let is = |o: &archforge_mof::Obj, class| st.class_of(*o).ok() == Some(class);
                let of = |d| st.get(d, archforge_diagram::diagram::ELEMENT).unwrap().as_ref().map(|o| archforge_core::name_of(st, o));
                let diagrams: Vec<_> = st.alive().filter(|o| is(o, archforge_diagram::DIAGRAM)).filter_map(of).collect();
                (diagrams, st.alive().any(|o| !is(&o, archforge_diagram::DIAGRAM) && archforge_core::name_of(st, o) == "Support"))
            };
            assert_eq!(made(&h), (vec![if new { "Support" } else { "Sales" }.to_string()], new), "{at}");
            history(&mut h, false);
            assert_eq!(made(&h), (Vec::new(), new && !one_step), "{at}: one undo");
            if new && !one_step {
                history(&mut h, false);
                assert_eq!(made(&h), (Vec::new(), false), "{at}: a second undo");
            }
            assert_eq!(h.state().session.as_ref().unwrap().undo_label().map(str::to_string), before, "{at}: and nothing before");
        }
    }
}

/// In a project with packages Context lists them, New package last. A new package is made with its
/// diagram in one undo step; one whose name is taken is refused in the dialog with nothing made.
#[test]
fn a_new_package_is_made_with_its_use_case_diagram_in_one_undo_step() {
    let mut h = with_packages(ThemeKind::Light, &["Sales", "Billing"]);
    let root = archforge_core::name_of(h.state().session.as_ref().unwrap().doc(), {
        archforge_uml::commands::root_package(h.state().session.as_ref().unwrap().doc()).unwrap()
    });
    to_details(&mut h);
    press(&mut h, "workspace.new-diagram.schema");
    let rows: Vec<String> = owner_rows(&h).into_iter().map(|(_, said)| said).collect();
    let under = |name: &str| format!("{root} › {name} · Package");
    assert_eq!(rows, [format!("{root} · Package"), under("Sales"), under("Billing"), "New package".into()]);
    press(&mut h, "workspace.new-diagram.schema.3");
    type_name(&mut h, "Sales");
    let before = (held(&h), h.state().session.as_ref().unwrap().revision());
    press(&mut h, "workspace.new-diagram.create");
    assert!(h.state().diagrams.new.as_ref().is_some_and(|n| n.refusal().is_some()), "a package named Sales is there already");
    assert_eq!((held(&h), h.state().session.as_ref().unwrap().revision()), before, "nothing left behind");
    type_name(&mut h, "Support");
    press(&mut h, "workspace.new-diagram.create");
    assert_eq!(held(&h), holds(&["Billing", &root, "Sales", "Support"], &["Support"]));
    history(&mut h, false);
    assert_eq!(held(&h), before.0, "one undo takes both back");
    history(&mut h, true);
    assert_eq!(held(&h), holds(&["Billing", &root, "Sales", "Support"], &["Support"]), "one redo brings both back");
}

/// What a screen reader says of the control `id`.
fn label_of(h: &Harness<'static, Shell>, id: &str) -> String {
    use egui_kittest::kittest::NodeT;
    let node = archforge_ui_egui::widgets::egui_id(id).accesskit_id();
    let found = h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == node);
    found.and_then(|n| n.accesskit_node().label()).unwrap_or_else(|| panic!("{id} says nothing"))
}

/// The name follows the context until one is typed, and a typed name stays; Back keeps both. The
/// dialog starts with the package selected, or with the class. Escape and Cancel make nothing.
#[test]
fn the_suggested_name_follows_the_context_until_one_is_typed() {
    let mut h = with_packages(ThemeKind::Light, &["Sales", "Billing"]);
    let (sales, billing) = (package(&h, "Sales"), package(&h, "Billing"));
    let before = held(&h);
    to_details(&mut h);
    pick_context(&mut h, 1);
    assert_eq!(edit(&h), ("Sales".into(), Some(sales)));
    pick_context(&mut h, 2);
    assert_eq!(edit(&h), ("Billing".into(), Some(billing)));
    type_name(&mut h, "Goals");
    pick_context(&mut h, 1);
    assert_eq!(edit(&h), ("Goals".into(), Some(sales)), "a typed name stays");
    press(&mut h, "workspace.new-diagram.back");
    assert_eq!(step(&h), Some(Step::Kind));
    press(&mut h, "workspace.new-diagram.continue");
    assert_eq!(edit(&h), ("Goals".into(), Some(sales)), "Back keeps both");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!((step(&h), held(&h)), (None, before.clone()), "Escape makes nothing");
    // From the package Billing selected: Billing, and so does the structure diagram's card.
    run(&mut h, "view.select", serde_json::json!({ "ids": [billing.to_string()] }));
    to_details(&mut h);
    assert_eq!(edit(&h), ("Billing".into(), Some(billing)));
    press(&mut h, "workspace.new-diagram.cancel");
    assert_eq!((step(&h), held(&h)), (None, before.clone()), "Cancel makes nothing");
    // From a class of Billing: the class.
    let invoice = run(&mut h, "uml.class.add", serde_json::json!({ "package": billing.to_string(), "name": "Invoice" }));
    run(&mut h, "view.select", serde_json::json!({ "ids": [invoice] }));
    to_details(&mut h);
    assert_eq!(edit(&h), ("Invoice".into(), Uuid::parse(&invoice)));
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!((step(&h), held(&h)), (None, before), "nor does Escape");
}

/// A name typed is kept over every change of kind, also one that is a package's or what another
/// kind would give: from the use case diagram over the structure diagram and the ER diagram and
/// back, and the other way round, whatever Context is picked then. Emptied, it is the dialog's to
/// give again.
#[test]
fn a_typed_name_is_kept_over_every_change_of_kind() {
    let mut h = with_packages(ThemeKind::Light, &["Sales"]);
    run(&mut h, "er.schema.add", serde_json::json!({ "name": "billing" }));
    run(&mut h, "view.select", serde_json::json!({ "ids": [] }));
    to_details(&mut h);
    let root = edit(&h).0;
    let kinds = [STRUCTURE_DIAGRAM, archforge_er::DIAGRAM_KIND, USE_CASE_DIAGRAM];
    let over = |h: &mut Harness<'static, Shell>, order: &[&str], name: &str| {
        press(h, "workspace.new-diagram.back");
        for kind in order {
            press(h, &format!("workspace.new-diagram.type.{kind}"));
            assert_eq!(edit(h).0, name, "{name:?} typed, then {kind}");
        }
        press(h, "workspace.new-diagram.continue");
        pick_context(h, 1);
        assert_eq!(edit(h).0, name, "and another context");
    };
    for typed in [root.as_str(), "billing", "Sales", "Goals"] {
        type_name(&mut h, typed);
        over(&mut h, &kinds, typed);
        over(&mut h, &[kinds[1], kinds[0], kinds[2]], typed);
    }
    key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
    press(&mut h, "workspace.new-diagram.name");
    key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
    key(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
    press(&mut h, "workspace.new-diagram.back");
    for (kind, given) in [(kinds[1], "billing"), (kinds[0], root.as_str()), (kinds[2], root.as_str())] {
        press(&mut h, &format!("workspace.new-diagram.type.{kind}"));
        assert_eq!(edit(&h).0, given, "emptied, {kind} gives its own");
    }
}

/// In a small window, in English and the languages with the longest names, no card of New diagram
/// cuts its name or its sentence short, Continue and Cancel stay in the window, and the use case
/// diagram's card is reached by the keys and by the mouse wheel.
#[test]
fn the_cards_keep_their_names_and_the_buttons_in_a_small_window() {
    for (w, high) in [(640.0, 400.0), (760.0, 600.0), (823.0, 600.0), (583.0, 600.0), (583.0, 750.0)] {
        for lang in ["en", "de", "fr", "es", "pt-PT"] {
            archforge_ui_egui::i18n::set_language(lang);
            let mut h = workspace_harness(ThemeKind::Light, egui::vec2(w, high));
            h.state_mut().state.language = lang.into();
            archforge_ui_egui::diagrams::open_new(h.state_mut());
            h.run();
            let at = format!("{w}x{high} {lang}");
            let words: Vec<String> = SCREENS.kinds().iter().map(|k| k.word()).collect();
            let sentences: Vec<String> = SCREENS.kinds().iter().map(|k| k.description()).collect();
            let whole = |h: &Harness<'static, Shell>| {
                let cut = cut_short(h);
                assert!(!words.iter().chain(&sentences).any(|text| cut.contains(text)), "{at}: {cut:?} cut short");
                for id in ["workspace.new-diagram.continue", "workspace.new-diagram.cancel"] {
                    let b = rect_of(h, id);
                    assert!(b.left() >= 0.0 && b.right() <= w && b.top() >= 0.0 && b.bottom() <= high, "{at}: {id} at {b:?}");
                }
            };
            whole(&h);
            let foot = rect_of(&h, "workspace.new-diagram.continue").top();
            for _ in 0..2 {
                key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
                whole(&h);
            }
            assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.kind), Some(USE_CASE_DIAGRAM), "{at}");
            let third = rect_of(&h, &card());
            assert!(third.top() >= 0.0 && third.bottom() <= foot, "{at}: {third:?} over the buttons at {foot}");
            assert!(painted(&h).contains(&words[2]), "{at}: {:?}", painted(&h));
            // The same by the mouse, opened anew: the wheel, then a click.
            h.state_mut().diagrams.new = None;
            h.run();
            archforge_ui_egui::diagrams::open_new(h.state_mut());
            h.run();
            h.event(egui::Event::PointerMoved(egui::pos2(w / 2.0, high / 2.0)));
            for _ in 0..12 {
                h.event(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -80.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                    source: egui::MouseWheelSource::Wheel,
                });
                h.run();
            }
            assert!(ids(&h).contains(&card()), "{at}: the wheel brings it into view, {:?}", ids(&h));
            press(&mut h, &card());
            assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.kind), Some(USE_CASE_DIAGRAM), "{at}: picked by the mouse");
            whole(&h);
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

/// Every card of New diagram holds its name and the whole sentence of what its diagrams show, with
/// room under it: the cards of the kinds and those of the UML structure diagram's types, in all seven
/// languages, side by side and one above the other. Cards beside each other are equally high.
#[test]
fn every_card_holds_its_sentence_in_every_language_and_size() {
    let structure = SCREENS.kinds().iter().find(|k| k.kind() == STRUCTURE_DIAGRAM).unwrap();
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        for (w, high) in [(1600.0, 1000.0), (1024.0, 700.0), (823.0, 600.0), (760.0, 600.0), (640.0, 400.0), (583.0, 750.0), (480.0, 420.0)] {
            archforge_ui_egui::i18n::set_language(lang.code);
            let mut h = workspace_harness(ThemeKind::Light, egui::vec2(w, high));
            // The test fonts hold no Japanese or Chinese glyph: a box stands for each.
            h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            h.state_mut().state.language = lang.code.into();
            archforge_ui_egui::diagrams::open_new(h.state_mut());
            h.run();
            let hold = |h: &Harness<'static, Shell>, cards: Vec<(String, String)>| {
                let (texts, boxes) = (text_boxes(h), rect_shapes(h));
                let mut heights = Vec::new();
                for (word, sentence) in &cards {
                    let at = format!("{} {w}x{high}: {word}", lang.code);
                    let of =
                        |text: &String| texts.iter().find(|(t, _)| t == text).map(|(_, r)| *r).unwrap_or_else(|| panic!("{at}: {text} in {texts:?}"));
                    assert!(!cut_short(h).contains(sentence), "{at}: {sentence} is cut short");
                    let (word, sentence) = (of(word), of(sentence));
                    let inside = |r: &egui::Rect| r.contains(sentence.left_top()) && r.contains_rect(word);
                    let card = boxes.iter().map(|b| b.0).filter(inside).min_by(|a, b| a.area().total_cmp(&b.area())).expect(&at);
                    let left = [
                        sentence.left() - card.left(),
                        card.right() - sentence.right(),
                        sentence.top() - word.bottom(),
                        card.bottom() - sentence.bottom(),
                    ];
                    assert!(left.iter().zip([15.0, 15.0, 0.0, 15.9]).all(|(have, need)| *have >= need), "{at}: {sentence:?} in {card:?}, {left:?}");
                    heights.push(card.height());
                }
                assert!(heights.iter().all(|h| *h == heights[0]), "{} {w}x{high}: {heights:?}", lang.code);
            };
            hold(&h, SCREENS.kinds().iter().map(|k| (k.word(), k.description())).collect());
            h.state_mut().diagrams.new.as_mut().unwrap().kind = STRUCTURE_DIAGRAM;
            h.run();
            press(&mut h, "workspace.new-diagram.continue");
            assert_eq!(step(&h), Some(Step::Type));
            hold(&h, structure.types().iter().map(|t| ((t.word)(), (t.description)())).collect());
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

/// A screen reader says each diagram of Diagrams by its name, then its type or, without one, its
/// kind, never by the package it is of, and each `+` by its group too.
#[test]
fn diagrams_reads_out_each_diagram_by_its_name() {
    let mut h = with_packages(ThemeKind::Light, &["Sales"]);
    let sales = package(&h, "Sales").to_string();
    let schema = run(&mut h, "er.schema.add", serde_json::json!({ "name": "billing" }));
    let add = |h: &mut Harness<'static, Shell>, kind: &str, of: &str, name: &str| {
        run(h, "diagram.add", serde_json::json!({ "kind": kind, "element": of, "name": name }))
    };
    let made = [
        (add(&mut h, USE_CASE_DIAGRAM, &sales, "Buying"), "Buying · UML use case diagram"),
        (add(&mut h, USE_CASE_DIAGRAM, &sales, "Selling"), "Selling · UML use case diagram"),
        (add(&mut h, STRUCTURE_DIAGRAM, &sales, "Orders"), "Orders · Class diagram"),
        (add(&mut h, archforge_er::DIAGRAM_KIND, &schema, "Tables"), "Tables · ER diagram"),
    ];
    press(&mut h, "workspace.explorers.diagrams");
    for (id, said) in &made {
        assert_eq!(label_of(&h, &format!("workspace.diagrams.row.{id}")), *said);
    }
    let plus = |kind: &str| label_of(&h, &format!("workspace.diagrams.group.{kind}.add"));
    assert_eq!(
        [archforge_er::DIAGRAM_KIND, STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM].map(plus),
        ["New diagram · ER diagrams", "New diagram · UML structure diagrams", "New diagram · UML use case diagrams"]
    );
}

/// New diagram from the keyboard alone: the arrows reach the third card, Enter goes on, Tab reaches
/// Context, whose rows open and are picked by the keys, and Enter in the name makes the diagram.
#[test]
fn a_use_case_diagram_is_made_from_the_keyboard() {
    let mut h = with_packages(ThemeKind::Dark, &["Sales"]);
    let tab_to = |h: &mut Harness<'static, Shell>, id: &str| {
        let want = archforge_ui_egui::widgets::egui_id(id);
        for _ in 0..60 {
            if h.ctx.memory(|m| m.focused()) == Some(want) {
                return;
            }
            key(h, egui::Key::Tab, egui::Modifiers::NONE);
        }
        panic!("Tab does not reach {id}");
    };
    press(&mut h, "workspace.tabs.add");
    for _ in 0..3 {
        key(&mut h, egui::Key::ArrowRight, egui::Modifiers::NONE);
    }
    assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.kind), Some(USE_CASE_DIAGRAM), "the last card");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(step(&h), Some(Step::Details));
    tab_to(&mut h, "workspace.new-diagram.schema");
    key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(edit(&h), ("Sales".into(), Some(package(&h, "Sales"))));
    tab_to(&mut h, "workspace.new-diagram.name");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(step(&h), None);
    assert_eq!(held(&h).1, [(USE_CASE_DIAGRAM.to_string(), "Sales".to_string())]);
}

/// For each kind of diagram, Enter on an empty name is refused and the next letters typed go into
/// the name, so a second Enter makes the diagram, one of it.
#[test]
fn a_name_refused_by_enter_is_typed_and_created_without_the_mouse() {
    for kind in [archforge_er::DIAGRAM_KIND, STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM] {
        let mut h = with_packages(ThemeKind::Light, &["Sales"]);
        press(&mut h, "workspace.tabs.add");
        press(&mut h, &format!("workspace.new-diagram.type.{kind}"));
        while step(&h).is_some_and(|s| s != Step::Details) {
            press(&mut h, "workspace.new-diagram.continue");
        }
        key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
        key(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(h.state().diagrams.new.as_ref().and_then(|n| n.refusal()), Some("Name the diagram"), "{kind}");
        h.event(egui::Event::Text("Goals".into()));
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(step(&h), None, "{kind}: {:?}", h.state().diagrams.new);
        assert_eq!(held(&h).1, [(kind.to_string(), "Goals".to_string())]);
    }
}

/// Use case diagrams stand in a group of their own in Diagrams, after the structure diagrams, whose
/// `+` opens New diagram on their details; one whose tab was closed opens again from its row.
#[test]
fn a_use_case_diagram_stands_in_its_own_group_and_opens_again_from_it() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = with_packages(theme, &["Sales"]);
        press(&mut h, "workspace.explorers.diagrams");
        press(&mut h, &format!("workspace.diagrams.group.{USE_CASE_DIAGRAM}.add"));
        assert_eq!(h.state().diagrams.new.as_ref().map(|n| (n.step, n.kind)), Some((Step::Details, USE_CASE_DIAGRAM)), "{theme:?}");
        pick_context(&mut h, 1);
        press(&mut h, "workspace.new-diagram.create");
        let rows = archforge_ui_egui::testing::diagram_rows(h.state(), archforge_ui_egui::testing::kinds(h.state()), None).0;
        let row = |depth: u8, label: &str, count: usize| (depth, label.to_string(), count);
        let want = [row(0, "ER diagrams", 0), row(0, "UML structure diagrams", 0), row(0, "UML use case diagrams", 1), row(1, "Sales", 0)];
        assert_eq!(rows, want, "{theme:?}");
        assert_eq!(label_of(&h, &format!("workspace.diagrams.group.{USE_CASE_DIAGRAM}")), "UML use case diagrams · 1", "{theme:?}");
        let d = h.state().canvas.active.expect("it opens at once");
        press(&mut h, &format!("workspace.tabs.{d}.close"));
        assert_eq!(h.state().canvas.active, None, "{theme:?}: closed");
        press(&mut h, &format!("workspace.diagrams.row.{d}"));
        assert_eq!(h.state().canvas.active, Some(d), "{theme:?}: open again");
    }
}

/// The canvas of a use case diagram offers what works there: Select, Pan, Note, Link note and the view
/// tools, and none of UML's own; Appearance routes its lines. A note is added, moved, undone and
/// redone. A class, a package and an object dragged in from Models are each refused in a short sentence on
/// the canvas, and so is `diagram.place`, nothing being added. An object without a name is called what its
/// row in Models says, and by its id to the command alone (`case:place-other-element-on-use-case-diagram`).
#[test]
fn a_use_case_diagrams_canvas_takes_notes_and_refuses_what_is_dragged_in() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = with_packages(theme, &["Sales"]);
        let sales = package(&h, "Sales").to_string();
        let order = run(&mut h, "uml.class.add", serde_json::json!({ "package": sales, "name": "Order" }));
        let first = run(&mut h, "uml.object.add", serde_json::json!({ "package": sales, "name": "first", "classifiers": [order] }));
        let unnamed = run(&mut h, "uml.object.add", serde_json::json!({ "package": sales, "classifiers": [order] }));
        let d = run(&mut h, "diagram.add", serde_json::json!({ "kind": USE_CASE_DIAGRAM, "element": sales, "name": "Goals" }));
        archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d).unwrap());
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Models);
        let root = archforge_uml::commands::root_package(h.state().session.as_ref().unwrap().doc()).unwrap();
        let root = h.state().session.as_ref().unwrap().doc().uuid(root).unwrap();
        h.state_mut().explorer.expanded.extend([root, Uuid::parse(&sales).unwrap()]);
        h.run();
        // The tools of a use case diagram are those a structure diagram has without its kind's own.
        let tools = |h: &Harness<'static, Shell>| -> Vec<String> {
            h.state().widgets().iter().filter_map(|w| w.id.strip_prefix("workspace.tools.").map(str::to_string)).collect()
        };
        let (offered, own) = (tools(&h), uml_tools());
        assert_eq!(offered.iter().filter(|t| own.contains(t)).count(), 0, "{theme:?}: {offered:?}");
        assert_eq!(offered, ["select", "pan", "note", "link", "grid", "arrange"], "{theme:?}");
        assert_eq!(archforge_ui_egui::model_menu::sections(h.state()), [["model.note", "model.link"]], "{theme:?}");
        // Appearance routes its lines, as on every diagram that shows elements, and says what can be selected.
        let texts = |h: &mut Harness<'static, Shell>, panel| {
            h.state_mut().state.show_panel(panel);
            h.run();
            painted(h)
        };
        let shown = texts(&mut h, archforge_shell_api::state::Panel::Appearance);
        for (text, there) in
            [("Select a note on the diagram", false), ("Select an element or a line on the diagram", true), ("Route around elements", true)]
        {
            assert_eq!(shown.iter().any(|t| t == text), there, "{theme:?}: {text} in {shown:?}");
        }
        texts(&mut h, archforge_shell_api::state::Panel::Properties);
        let nodes = |h: &Harness<'static, Shell>| node_ids(h).len();
        // A note, by its tool.
        press(&mut h, "workspace.tools.note");
        let canvas = rect_of(&h, "workspace.canvas");
        click(&mut h, canvas.left_top() + egui::vec2(300.0, 200.0));
        h.event(egui::Event::Text("Ask sales first".into()));
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::COMMAND);
        assert_eq!(nodes(&h), 1, "{theme:?}: {:?}", h.state().canvas.notice);
        // The note is one step, as on every diagram, and its text another.
        for redo in [false, true] {
            history(&mut h, redo);
            history(&mut h, redo);
            assert_eq!(nodes(&h), usize::from(redo), "{theme:?}: the note undone and redone");
        }
        let note = node_ids(&h)[0].trim_start_matches("workspace.canvas.node.").to_string();
        run(&mut h, "view.select", serde_json::json!({ "ids": [note] }));
        assert!(ids(&h).contains(&"workspace.canvas.adorn.link".to_string()), "{theme:?}: the handle that links it");
        let at = node_bounds(&h, &note);
        let grip = rect_of(&h, &format!("workspace.canvas.node.{note}")).center();
        drag(&mut h, grip, grip + egui::vec2(80.0, 40.0));
        let moved = node_bounds(&h, &note);
        assert!(moved.x > at.x && moved.y > at.y, "{theme:?}: {at:?} to {moved:?}");
        history(&mut h, false);
        assert_eq!(node_bounds(&h, &note), at, "{theme:?}: the move undone");
        history(&mut h, true);
        assert_eq!(node_bounds(&h, &note), moved, "{theme:?}: and redone");
        // No class, no package and no object goes on it.
        for (id, name) in [(&order, "Order"), (&sales, "Sales"), (&first, "first"), (&unnamed, ": Order")] {
            let revision = h.state().session.as_ref().unwrap().revision();
            let empty = canvas.left_top() + egui::vec2(700.0, 500.0);
            h.state_mut().canvas.notice = None;
            let row = rect_of(&h, &format!("workspace.explorer.row.{id}")).center();
            drag(&mut h, row, empty);
            let why = format!("A diagram of this kind does not show {name}.");
            assert_eq!(h.state().canvas.notice.as_deref(), Some(why.as_str()), "{theme:?}: {name}");
            assert!(painted(&h).contains(&why), "{theme:?}: said on the canvas");
            assert_eq!((nodes(&h), h.state().session.as_ref().unwrap().revision()), (1, revision), "{theme:?}: {name} added nothing");
            let params = serde_json::json!({ "diagram": d, "element": id, "x": 0, "y": 0 });
            let refused = archforge_ui_egui::testing::run(h.state_mut(), "diagram.place", params);
            let said = if *id == unnamed { why.replace(name, id) } else { why };
            assert_eq!(refused, Err(said), "{theme:?}: the command refuses too");
        }
    }
}

/// The keys of the tools the UML structure diagram brings to the toolbar.
fn uml_tools() -> Vec<String> {
    let kind = SCREENS.kinds().iter().find(|k| k.kind() == STRUCTURE_DIAGRAM).unwrap();
    let own: Vec<String> = kind.tools().iter().map(|t| t.key.to_string()).collect();
    assert!(own.len() > 3, "{own:?}");
    own
}

/// A use case diagram made first leaves its package without a default, which the first structure
/// diagram then becomes and stays; the package renamed takes the structure diagram named like it
/// along, and the use case diagram keeps its name.
#[test]
fn a_use_case_diagram_is_no_default_and_keeps_its_name() {
    let mut h = with_packages(ThemeKind::Light, &["Sales"]);
    let sales = package(&h, "Sales");
    let default = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        match resolve(st, st.by_uuid(sales).unwrap()) {
            Ok(DefaultDiagram::Bound(d)) => Some(st.uuid(d).unwrap()),
            other => {
                assert_eq!(other, Ok(DefaultDiagram::NoDiagramYet));
                None
            }
        }
    };
    let make = |h: &mut Harness<'static, Shell>, use_case: bool| {
        press(h, "workspace.tabs.add");
        press(h, &if use_case { card() } else { format!("workspace.new-diagram.type.{STRUCTURE_DIAGRAM}") });
        press(h, "workspace.new-diagram.continue");
        if !use_case {
            press(h, "workspace.new-diagram.continue");
        }
        pick_context(h, 1);
        type_name(h, "Sales");
        press(h, "workspace.new-diagram.create");
        h.state().canvas.active.expect("it opens at once")
    };
    make(&mut h, true);
    assert_eq!(default(&h), None, "a use case diagram is none");
    let structure = make(&mut h, false);
    assert_eq!(default(&h), Some(structure), "the first structure diagram is");
    make(&mut h, true);
    assert_eq!(default(&h), Some(structure), "and stays");
    run(&mut h, "uml.package.rename", serde_json::json!({ "package": sales.to_string(), "name": "Orders" }));
    let named = |kind: &str, name: &str| (kind.to_string(), name.to_string());
    assert_eq!(held(&h).1, [named(STRUCTURE_DIAGRAM, "Orders"), named(USE_CASE_DIAGRAM, "Sales"), named(USE_CASE_DIAGRAM, "Sales")]);
}

/// A package with a use case diagram alone has no UML structure diagram yet, and each place its
/// default would show says so, not that it has no diagram: its card, Properties, and the refusal to
/// delete a package inside it whose diagrams would move up to it. That refusal says what helps: a
/// second use case diagram does not, a UML structure diagram does. The words stand whole on the card
/// and in Properties in every language the window's test fonts can draw.
#[test]
fn a_package_with_a_use_case_diagram_alone_says_it_has_no_structure_diagram() {
    use egui_kittest::kittest::Queryable;
    let mut h = with_packages(ThemeKind::Light, &["Sales"]);
    let sales = package(&h, "Sales").to_string();
    let st = h.state().session.as_ref().unwrap().doc();
    let root = st.uuid(archforge_uml::commands::root_package(st).unwrap()).unwrap().to_string();
    let add = |h: &mut Harness<'static, Shell>, kind: &str, of: &str, name: &str| {
        run(h, "diagram.add", serde_json::json!({ "kind": kind, "element": of, "name": name }))
    };
    add(&mut h, USE_CASE_DIAGRAM, &sales, "Goals");
    let orders = run(&mut h, "uml.package.add", serde_json::json!({ "name": "Orders", "parent": sales }));
    add(&mut h, STRUCTURE_DIAGRAM, &orders, "Orders");
    let top = add(&mut h, STRUCTURE_DIAGRAM, &root, "Top");
    // Narrower than a card is made, so the words take two lines there.
    let at = serde_json::json!({ "diagram": top, "element": sales, "x": 60, "y": 60, "width": 188, "height": 148 });
    let card = run(&mut h, "diagram.place", at);
    archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&top).unwrap());
    run(&mut h, "view.select", serde_json::json!({ "ids": [sales] }));
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    for lang in archforge_ui_egui::i18n::LANGUAGES.iter().filter(|l| !["ja", "zh-Hans"].contains(&l.code)) {
        h.state_mut().state.language = lang.code.into();
        h.run();
        h.run();
        let none = archforge_ui_egui::i18n::tr("No UML structure diagram yet");
        if lang.code == "en" {
            assert_eq!(none, "No UML structure diagram yet");
        }
        let (cut, texts) = (cut_short(&h), text_boxes(&h));
        assert!(!cut.contains(&none), "{}: cut short", lang.code);
        for place in [format!("workspace.canvas.node.{card}.preview"), "workspace.properties.package.defaultDiagram".into()] {
            let area = rect_of(&h, &place);
            assert!(texts.iter().any(|(t, r)| *t == none && area.contains_rect(*r)), "{}: whole in {place}, {area:?} {texts:?}", lang.code);
        }
    }
    h.state_mut().state.language = "en".into();
    h.run();
    let said = "Diagram preview, owned by Commerce platform › Sales: No UML structure diagram yet";
    assert_eq!(h.query_all_by_label(said).count(), 1, "the card is read out so");
    // The advice of the refusal, tried.
    h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Models);
    h.run();
    let gone = |h: &Harness<'static, Shell>| !held(h).0.contains(&"Orders".to_string());
    let why =
        "Sales has no UML structure diagram yet to take this package's diagrams. Create a UML structure diagram for it first. Nothing was changed.";
    for (kind, name) in [(USE_CASE_DIAGRAM, "More goals"), (STRUCTURE_DIAGRAM, "Sales")] {
        delete_in_models(&mut h, Uuid::parse(&orders).unwrap());
        h.run();
        assert_eq!(h.state().explorer.notice.as_deref(), Some(why), "before the {kind}");
        assert!(!gone(&h), "before the {kind}: kept");
        add(&mut h, kind, &sales, name);
    }
    delete_in_models(&mut h, Uuid::parse(&orders).unwrap());
    if ids(&h).iter().any(|i| i == "workspace.explorer.delete.confirm") {
        press(&mut h, "workspace.explorer.delete.confirm");
    }
    assert_eq!(h.state().explorer.notice, None, "what it said helped");
    assert!(gone(&h), "Orders is deleted");
}

/// The use case diagram's words are each language's own. In every language the window's test fonts
/// can draw, the cards of New diagram show their names whole, and the words are painted and read
/// out.
#[test]
fn new_diagram_says_the_use_case_diagram_in_every_language() {
    let english = ["UML use case diagram", "UML use case diagrams", "New UML use case diagram", "Actors, goals and system boundaries.", "Context"];
    let kinds = SCREENS.kinds();
    let kind = *kinds.iter().find(|k| k.kind() == USE_CASE_DIAGRAM).unwrap();
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        archforge_ui_egui::i18n::set_language(lang.code);
        let said = [kind.word(), kind.group_word(), kind.new_word(), kind.description(), kind.owner_word()];
        if lang.code == "en" {
            assert_eq!(said, english);
        } else {
            assert!(said.iter().zip(english).all(|(s, e)| s != e), "{}: {said:?}", lang.code);
        }
        // The test fonts hold no Japanese or Chinese glyph, and the toolkit draws no text without.
        if ["ja", "zh-Hans"].contains(&lang.code) {
            continue;
        }
        let mut h = with_packages(ThemeKind::Light, &["Sales"]);
        h.state_mut().state.language = lang.code.into();
        h.run();
        press(&mut h, "workspace.explorers.diagrams");
        assert_eq!(label_of(&h, &format!("workspace.diagrams.group.{USE_CASE_DIAGRAM}")), format!("{} · 0", said[1]), "{}", lang.code);
        press(&mut h, "workspace.tabs.add");
        press(&mut h, &card());
        assert_eq!(label_of(&h, &card()), said[0], "{}", lang.code);
        let (cut, shown) = (cut_short(&h), painted(&h));
        for word in kinds.iter().map(|k| k.word()).chain([said[3].clone()]) {
            assert!(shown.contains(&word) && !cut.contains(&word), "{}: {word} is not shown whole, cut {cut:?}", lang.code);
        }
        press(&mut h, "workspace.new-diagram.continue");
        for word in [&said[2], &said[4]] {
            assert!(painted(&h).contains(word), "{}: {word} in {:?}", lang.code, painted(&h));
        }
        assert!(label_of(&h, "workspace.new-diagram.schema").starts_with(&said[4]), "{}", lang.code);
        for id in ["workspace.new-diagram.create", "workspace.new-diagram.cancel", "workspace.new-diagram.back"] {
            assert!(!label_of(&h, id).is_empty(), "{}: {id}", lang.code);
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}
