use super::actor_figures::{Window, node_id, place, structure, with_japanese_and_chinese};
use super::effective::cut_short;
use super::new_actor::{Made, as_before, diagram_of, free_spot, undo_label};
use super::new_system::{FORMS, TOOL};
use super::toolbars::press;
use super::use_case_contexts::{SIZE, library, run, select, tap};
use super::*;
use archforge_mof::Uuid;
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::i18n::tr_ctx;
use archforge_ui_egui::actions::{available, label};
use archforge_ui_egui::testing::{menu_row, said, unnamed};
use archforge_ui_egui::ux::palette;
use archforge_uml::STRUCTURE_DIAGRAM;
use egui::{Color32, Key, Pos2, vec2};
use serde_json::json;
use uml_system::System;

const CHEVRON: &str = "workspace.tools.system-boundary-kinds";
const ROWS: &str = "workspace.system-boundary.";
const PICKER: &str = "workspace.choose-system.search";

fn use_cases_in(theme: ThemeKind, size: egui::Vec2) -> (Window, Made, String) {
    let (mut h, made) = library(theme, size);
    let d = diagram_of(&mut h, &made["Services"], "Goals");
    select(&mut h, &[]);
    (h, made, d)
}

fn use_cases(theme: ThemeKind) -> (Window, Made, String) {
    use_cases_in(theme, SIZE)
}

fn listed(h: &Window) -> Vec<String> {
    ids(h).iter().filter_map(|id| id.strip_prefix(ROWS)).map(str::to_string).collect()
}

fn row(system: System) -> String {
    format!("{ROWS}{}", system.key())
}

fn opens(system: System) -> String {
    match system {
        System::Existing => PICKER.to_string(),
        made => format!("{}.name", FORMS.iter().find(|form| form.system == made).unwrap().key),
    }
}

fn ticked(h: &Window) -> Vec<System> {
    let p = palette(h.state().state.theme == ThemeKind::Dark);
    let (tint, ticks) = (Color32::from(p.accent_tint), icon_boxes(h, p.accent));
    let on = |system: &System| {
        let at = rect_of(h, &row(*system));
        let tinted = rect_shapes(h).iter().any(|(r, fill, _)| *fill == tint && r.expand(0.1).contains_rect(at) && at.expand(2.0).contains_rect(*r));
        let tick = ticks.iter().any(|b| at.contains(b.center()) && b.center().x > at.right() - 28.0);
        assert_eq!(tinted, tick, "{system:?}: the row with the tint has the tick");
        tick
    };
    System::ALL.into_iter().filter(on).collect()
}

fn icon_at(h: &Window, at: egui::Rect) -> Vec<egui::TextureId> {
    fn walk(s: &egui::Shape, at: egui::Rect, out: &mut Vec<egui::TextureId>) {
        match s {
            egui::Shape::Mesh(m) if m.vertices.iter().all(|v| at.contains(v.pos)) => out.push(m.texture_id),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, at, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, at, &mut out));
    out
}

fn reached(h: &Window) -> Option<System> {
    h.state().canvas.menu_focus.and_then(|i| System::ALL.get(i)).copied()
}

#[test]
fn the_chevron_opens_the_three_choices_and_arms_the_tool() {
    in_both_appearances(|theme| {
        let (mut h, _, _) = use_cases(theme);
        let (rows, step) = (rows_now(&h), undo_label(&h));
        assert!(rect_of(&h, TOOL).left() > rect_of(&h, "workspace.tools.use-case").right(), "{theme:?}: after Use case");
        assert!(rect_of(&h, CHEVRON).left() > rect_of(&h, TOOL).right() - 1.0, "{theme:?}");
        assert_eq!(said(&h, TOOL).unwrap().0, "System boundary: Existing system", "{theme:?}");
        press(&mut h, CHEVRON);
        assert_eq!((h.state().canvas.popover, h.state().canvas.tool), (Some("system-boundary-kinds"), Tool::Place("system-boundary")), "{theme:?}");
        assert_eq!(listed(&h), ["existing", "new-class", "new-component"], "{theme:?}");
        for (system, word) in System::ALL.into_iter().zip(["Existing system", "New class", "New component"]) {
            let at = rect_of(&h, &row(system));
            assert!(texts_in(&h, at).iter().any(|(text, _)| text == word), "{theme:?}: {word} in {:?}", texts_in(&h, at));
            assert_eq!(said(&h, &row(system)).unwrap().0, word, "{theme:?}");
            assert!(!icon_at(&h, at.with_max_x(at.left() + 36.0)).is_empty(), "{theme:?}: {word} has an icon");
            assert!((at.width(), at.height()) == (254.0, 32.0), "{theme:?}: {at:?}");
            assert!(rect_of(&h, "workspace.canvas").contains_rect(at), "{theme:?}: {at:?}");
        }
        assert_eq!((ticked(&h), unnamed(&h), cut_short(&h)), (vec![System::Existing], Vec::<String>::new(), Vec::<String>::new()), "{theme:?}");
        press(&mut h, CHEVRON);
        assert_eq!((listed(&h).len(), h.state().canvas.popover), (0, None), "{theme:?}: a second press closes it");
        as_before(&h, &rows, &step, &format!("{theme:?}"));
    });
}

fn choose(h: &mut Window, way: &str, system: System) {
    match way {
        "the mouse" => {
            press(h, CHEVRON);
            press(h, &row(system));
        }
        "the keys" => {
            press(h, CHEVRON);
            let was = uml_of(h.state()).system;
            let at = |system| System::ALL.iter().position(|one| *one == system).unwrap();
            for _ in 0..at(system).abs_diff(at(was)) {
                tap(h, if at(system) > at(was) { Key::ArrowDown } else { Key::ArrowUp });
            }
            assert_eq!(reached(h).unwrap_or(was), system);
            tap(h, Key::Enter);
        }
        _ => {
            click_menu(h, "strip.menu.model");
            click_menu(h, &format!("strip.menu.row.model.system-boundary.{}", system.key()));
        }
    }
}

#[test]
fn each_choice_does_its_own_at_the_next_click_and_stays_chosen() {
    in_both_appearances(|theme| {
        for way in ["the mouse", "the keys", "the Model menu"] {
            let (mut h, _, _) = use_cases(theme);
            h.state_mut().in_window_menu = way == "the Model menu";
            h.run();
            let (rows, step) = (rows_now(&h), undo_label(&h));
            let mut faces = Vec::new();
            for system in [System::NewComponent, System::NewClass, System::Existing] {
                let at = format!("{theme:?}, {way}, {system:?}");
                choose(&mut h, way, system);
                assert_eq!((h.state().canvas.tool, h.state().canvas.popover), (Tool::Place("system-boundary"), None), "{at}");
                assert_eq!(said(&h, TOOL).unwrap().0, format!("System boundary: {}", system.word()), "{at}");
                let face = icon_at(&h, rect_of(&h, TOOL));
                for again in [false, true] {
                    if again {
                        press(&mut h, TOOL);
                    }
                    let spot = free_spot(&h);
                    click(&mut h, spot);
                    let open: Vec<System> = System::ALL.into_iter().filter(|one| ids(&h).contains(&opens(*one))).collect();
                    assert_eq!(open, [system], "{at}, again {again}");
                    tap(&mut h, Key::Escape);
                    assert_eq!(h.state().canvas.tool, Tool::Select, "{at}, again {again}");
                }
                press(&mut h, CHEVRON);
                assert_eq!(ticked(&h), [system], "{at}: the menu ticks it");
                assert!(face.len() == 1 && !faces.contains(&face), "{at}: the button shows an icon of its own for it");
                faces.push(face);
                tap(&mut h, Key::Escape);
            }
            as_before(&h, &rows, &step, &format!("{theme:?}, {way}"));
        }
    });
}

#[test]
fn the_keys_walk_the_menu_and_nothing_under_it_moves() {
    let (mut h, made, d) = use_cases(ThemeKind::Light);
    let desk = place(&mut h, &d, &made["Desk"], 20, 20);
    select(&mut h, &[&made["Desk"]]);
    let was = rect_of(&h, &node_id(&desk));
    press(&mut h, CHEVRON);
    for (key, at) in [
        (Key::ArrowUp, System::Existing),
        (Key::ArrowDown, System::NewClass),
        (Key::ArrowDown, System::NewComponent),
        (Key::ArrowDown, System::NewComponent),
        (Key::ArrowUp, System::NewClass),
    ] {
        tap(&mut h, key);
        assert_eq!(reached(&h), Some(at), "{key:?}");
    }
    assert_eq!(rect_of(&h, &node_id(&desk)), was, "the boundary under it stays where it is");
    tap(&mut h, Key::Escape);
    assert_eq!((listed(&h).len(), h.state().canvas.menu_focus), (0, None));
    assert_eq!(uml_of(h.state()).system, System::Existing, "Escape chooses nothing");
    assert_eq!(h.state().canvas.tool, Tool::Place("system-boundary"), "and keeps the tool, as in the classifier menu");
    tap(&mut h, Key::Escape);
    assert_eq!(h.state().canvas.tool, Tool::Select);

    press(&mut h, CHEVRON);
    let spot = free_spot(&h);
    click(&mut h, spot);
    assert_eq!(listed(&h).len(), 0, "a press beside it closes the menu");
    assert!(!ids(&h).iter().any(|id| id == PICKER), "and opens nothing");
    click(&mut h, spot);
    assert!(ids(&h).iter().any(|id| id == PICKER), "the next press does");
}

#[test]
fn another_tool_or_another_diagram_leaves_nothing_behind() {
    for system in System::ALL {
        for way in ["another tool", "a structure diagram", "Escape"] {
            let at = format!("{system:?}, {way}");
            let (mut h, made, d) = use_cases(ThemeKind::Light);
            let classes = structure(&mut h, &made["Shop"], "Classes");
            let (rows, step) = (rows_now(&h), undo_label(&h));
            choose(&mut h, "the mouse", system);
            match way {
                "another tool" => press(&mut h, "workspace.tools.select"),
                "Escape" => tap(&mut h, Key::Escape),
                _ => {
                    super::actor_figures::open(&mut h, &classes);
                    assert!(!ids(&h).iter().any(|id| id == TOOL || id == CHEVRON), "{at}: a structure diagram has no such tool");
                    super::actor_figures::open(&mut h, &d);
                }
            }
            let spot = free_spot(&h);
            click(&mut h, spot);
            assert!(!ids(&h).iter().any(|id| id == &opens(system)), "{at}");
            as_before(&h, &rows, &step, &at);
            assert_eq!(uml_of(h.state()).system, system, "{at}: the choice made last stays");
        }
    }
}

#[test]
fn the_tool_goes_along_to_another_use_case_diagram() {
    for system in System::ALL {
        let (mut h, made, _) = use_cases(ThemeKind::Light);
        press(&mut h, TOOL);
        choose(&mut h, "the mouse", system);
        diagram_of(&mut h, &made["Shop"], "Shop goals");
        assert_eq!(h.state().canvas.tool, Tool::Place("system-boundary"), "{system:?}");
        let spot = free_spot(&h);
        click(&mut h, spot);
        assert!(ids(&h).iter().any(|id| id == &opens(system)), "{system:?}");
    }
}

#[test]
fn the_model_menu_has_the_same_three_and_is_off_where_the_tool_is() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = use_cases(theme);
        h.state_mut().in_window_menu = true;
        h.run();
        let keys = System::ALL.map(|system| format!("model.system-boundary.{}", system.key()));
        click_menu(&mut h, "strip.menu.model");
        for (key, system) in keys.iter().zip(System::ALL) {
            while menu_row(h.state()) != Some(key) {
                tap(&mut h, Key::ArrowDown);
            }
            assert_eq!(label(h.state(), key), system.word(), "{theme:?}");
            assert!(painted_has(&h, &system.word()), "{theme:?}: {:?}", painted(&h));
        }
        tap(&mut h, Key::Enter);
        assert_eq!((h.state().canvas.tool, uml_of(h.state()).system), (Tool::Place("system-boundary"), System::NewComponent), "{theme:?}");
        let on = |h: &Window| keys.iter().filter(|key| available(h.state(), key)).count();
        let spot = free_spot(&h);
        click(&mut h, spot);
        assert_eq!(on(&h), 0, "{theme:?}: while a form is open");
        tap(&mut h, Key::Escape);
        assert_eq!(on(&h), 3, "{theme:?}");
        press(&mut h, TOOL);
        h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
        assert_eq!(on(&h), 0, "{theme:?}: while the project is busy");
        h.state_mut().session.as_mut().unwrap().set_read_only(false).unwrap();
        let classes = run(&mut h, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": made["Shop"], "name": "Classes" }));
        archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&classes).unwrap());
        h.run();
        assert_eq!(on(&h), 0, "{theme:?}: on a structure diagram");
    });
}

#[test]
fn the_rows_of_a_use_case_diagrams_menu_have_a_letter_each_in_every_language() {
    let (mut h, _, _) = use_cases(ThemeKind::Light);
    with_japanese_and_chinese(&mut h);
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        h.state_mut().state.language = lang.code.into();
        h.run();
        let rows = archforge_ui_egui::model_menu::sections(h.state()).concat();
        let letters: Vec<String> = rows.iter().map(|key| tr_ctx("access", key)).collect();
        let alone = |letter: &String| letter.len() == 1 && letters.iter().filter(|other| *other == letter).count() == 1;
        assert!(letters.iter().all(alone), "{}: {:?}", lang.code, rows.iter().zip(&letters).collect::<Vec<_>>());
    }
}

#[test]
fn the_menu_is_whole_in_every_language_and_a_small_window() {
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        for size in [SIZE, vec2(900.0, 420.0)] {
            let at = format!("{}, {size:?}", lang.code);
            let (mut h, _, _) = use_cases_in(ThemeKind::Light, size);
            with_japanese_and_chinese(&mut h);
            h.state_mut().state.language = lang.code.into();
            h.run_steps(3);
            let before = cut_short(&h);
            press(&mut h, CHEVRON);
            assert_eq!((cut_short(&h), unnamed(&h)), (before, Vec::<String>::new()), "{at}");
            let window = egui::Rect::from_min_size(Pos2::ZERO, size);
            for (system, english) in System::ALL.into_iter().zip(["Existing system", "New class", "New component"]) {
                assert!(window.contains_rect(rect_of(&h, &row(system))), "{at}: {system:?}");
                assert_eq!(lang.code == "en", painted_has(&h, english), "{at}: {english}");
            }
            assert_eq!(lang.code == "en", said(&h, TOOL).unwrap().0 == "System boundary: Existing system", "{at}");
        }
    }
}
