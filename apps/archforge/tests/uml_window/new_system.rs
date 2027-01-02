use super::actor_figures::{Window, place, read, redo, selected, structure};
use super::actor_properties::{ENDS_AS_IT_WAS, begin_hold, end_hold};
use super::actors::agent;
use super::effective::cut_short;
use super::new_actor::{
    Made, ROOMS, SERVICES, SHOP, SWITCHES, a_project_with_goals, as_before, closed, diagram_of, figures, free_spot, goes_to, has_keyboard,
    rows_under, switched_with, undo_label, value, wheel,
};
use super::toolbars::press;
use super::use_case_contexts::{SIZE, doc, library, prepared, reopened, run, select, tap, typed, undo};
use super::*;
use archforge_mof::{ClassId, Uuid};
use archforge_shell_api::canvas::Tool;
use archforge_ui_egui::actions::available;
use archforge_ui_egui::i18n::tr;
use archforge_ui_egui::testing::{said, unnamed};
use archforge_uml::{BOUNDARY_SIZE, STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM};
use egui::{Event, ImeEvent, Key, Modifiers, Pos2, vec2};
use serde_json::{Value as Json, json};
use uml_system::System;

pub(super) const TOOL: &str = "workspace.tools.system-boundary";

#[derive(Debug, Clone, Copy)]
pub(super) struct Form {
    pub system: System,
    pub class: ClassId,
    pub word: &'static str,
    pub add: &'static str,
    pub rename: &'static str,
    pub key: &'static str,
    pub title: &'static str,
    pub first: &'static str,
    pub step: &'static str,
    pub no_diagram: &'static str,
}

const CLASS: Form = Form {
    system: System::NewClass,
    class: archforge_uml::CLASS,
    word: "class",
    add: "uml.class.add",
    rename: "uml.class.rename",
    key: "workspace.new-class",
    title: "New class",
    first: "Class 1",
    step: "Add class",
    no_diagram: "The diagram was removed, so no class was made.",
};

const COMPONENT: Form = Form {
    system: System::NewComponent,
    class: archforge_uml::COMPONENT,
    word: "component",
    add: "uml.component.add",
    rename: "uml.component.rename",
    key: "workspace.new-component",
    title: "New component",
    first: "Component 1",
    step: "Add component",
    no_diagram: "The diagram was removed, so no component was made.",
};

pub(super) const FORMS: [Form; 2] = [CLASS, COMPONENT];

const LINE: &str = "Create a system and place its boundary.";

impl Form {
    fn id(&self, part: &str) -> String {
        format!("{}.{part}", self.key)
    }

    fn numbered(&self, n: usize) -> String {
        self.first.replace('1', &n.to_string())
    }

    fn taken(&self, name: &str) -> String {
        format!("There is a {} named {name} already. Choose Existing system to place it.", self.word)
    }

    fn named(&self, h: &Window, name: &str) -> String {
        super::named(h, self.class, name).to_string()
    }

    fn add(&self, h: &mut Window, package: &str, name: &str) -> String {
        run(h, self.add, json!({ "package": package, "name": name }))
    }

    fn choose(&self, h: &mut Window) {
        uml_of_mut(h.state_mut()).system = self.system;
        h.run();
    }

    pub(super) fn open(&self, h: &mut Window) -> Pos2 {
        self.choose(h);
        let spot = free_spot(h);
        press(h, TOOL);
        assert_eq!(h.state().canvas.tool, Tool::Place("system-boundary"));
        click(h, spot);
        assert!(self.is_open(h), "{}: the form opens: {:?}", self.word, h.state().canvas.notice);
        spot
    }

    fn is_open(&self, h: &Window) -> bool {
        ids(h).contains(&self.id("name"))
    }

    fn on(&self, h: &Window, part: &str) -> bool {
        has_keyboard(h, &self.id(part))
    }

    fn press(&self, h: &mut Window, part: &str) {
        press(h, &self.id(part));
    }

    fn name(&self, h: &Window) -> String {
        value(h, &self.id("name"))
    }

    fn package(&self, h: &Window) -> String {
        let (said, ..) = said(h, &self.id("package")).unwrap();
        said.strip_prefix("Package: ").unwrap_or_else(|| panic!("{said:?}")).to_string()
    }

    fn selected_text(&self, h: &Window) -> String {
        let state = egui::TextEdit::load_state(&h.ctx, archforge_ui_egui::widgets::egui_id(&self.id("name"))).unwrap();
        let range = state.cursor.char_range().unwrap().as_sorted_char_range();
        self.name(h).chars().skip(range.start.0).take(range.end.0 - range.start.0).collect()
    }

    fn rows(&self, h: &Window) -> Vec<(String, String)> {
        rows_under(h, &self.id("package"))
    }

    fn offered(&self, h: &Window) -> Vec<String> {
        self.rows(h).into_iter().map(|(_, said)| said).collect()
    }

    fn pick(&self, h: &mut Window, path: &str) {
        self.press(h, "package");
        let rows = self.rows(h);
        let (id, _) = rows.iter().find(|(_, said)| said == path).unwrap_or_else(|| panic!("no {path}: {rows:?}"));
        press(h, &id.clone());
    }

    fn all(&self, h: &Window) -> Vec<(String, String)> {
        let st = doc(h);
        let name = |o| archforge_core::name_of(st, o);
        let own = |o: &archforge_mof::Obj| st.class_of(*o).is_ok_and(|class| class == self.class);
        let path = |o| {
            let names = archforge_shell_api::notation_ui::path_names(st, o);
            names[..names.len() - 1].join(" › ")
        };
        archforge_uml::contexts::all(st).into_iter().filter(own).map(|o| (path(o), name(o))).collect()
    }

    fn made(&self, h: &Window, was: &[(String, String)]) -> Vec<(String, String)> {
        self.all(h).into_iter().filter(|one| !was.contains(one)).collect()
    }

    fn refused(&self, h: &Window, part: &str) -> bool {
        ids(h).contains(&self.id(part))
    }

    fn back_on_the_canvas(&self, h: &Window, at: &str) {
        closed(h, &self.id("name"), at);
    }
}

fn use_cases_in(theme: ThemeKind, size: egui::Vec2) -> (Window, Made, String) {
    let (mut h, made) = library(theme, size);
    let d = diagram_of(&mut h, &made["Services"], "Goals");
    select(&mut h, &[]);
    (h, made, d)
}

fn use_cases(theme: ThemeKind) -> (Window, Made, String) {
    use_cases_in(theme, SIZE)
}

fn each(check: impl Fn(ThemeKind, Form) + Copy) {
    in_both_appearances(|theme| FORMS.into_iter().for_each(|form| check(theme, form)));
}

fn one(package: &str, name: &str) -> Vec<(String, String)> {
    vec![(package.to_string(), name.to_string())]
}

#[test]
fn a_click_a_name_and_create_make_one_system_with_its_boundary() {
    each(|theme, form| {
        for by_enter in [true, false] {
            let at = format!("{theme:?}, {}, by Enter {by_enter}", form.word);
            let (mut h, _, d) = use_cases(theme);
            let (rows, label, was) = (rows_now(&h), undo_label(&h), form.all(&h));
            let spot = form.open(&mut h);
            for text in [form.title, LINE, "Name", "Package", "Create", "Cancel"] {
                assert!(painted_has(&h, text), "{at}: {text} in {:?}", painted(&h));
            }
            assert_eq!((form.name(&h), form.selected_text(&h)), (form.first.into(), form.first.into()), "{at}");
            assert_eq!((form.package(&h).as_str(), form.on(&h, "name")), (SERVICES, true), "{at}");
            as_before(&h, &rows, &label, &at);
            typed(&mut h, "Kiosk");
            assert_eq!(form.name(&h), "Kiosk", "{at}: typing replaces the name suggested");
            if by_enter {
                tap(&mut h, Key::Enter);
            } else {
                form.press(&mut h, "create");
            }
            form.back_on_the_canvas(&h, &at);
            assert_eq!(form.made(&h, &was), one(SERVICES, "Kiosk"), "{at}");
            let all = figures(&mut h, &d);
            let [(title, _, _, width, height)] = &all[..] else { panic!("{at}: one figure, {all:?}") };
            assert_eq!((title.as_str(), (*width, *height)), ("Kiosk", BOUNDARY_SIZE), "{at}");
            let drawn = rect_of(&h, &node_ids(&h)[0]).center();
            assert!((drawn - spot).length() <= 1.5, "{at}: the boundary is where the click was, {drawn:?} for {spot:?}");
            let kiosk = form.named(&h, "Kiosk");
            assert_eq!(selected(&h), std::slice::from_ref(&kiosk), "{at}: it is selected");
            assert_eq!(undo_label(&h).as_deref(), Some(form.step), "{at}");
            let after = rows_now(&h);
            undo(&mut h);
            as_before(&h, &rows, &label, &format!("{at}: one undo takes both away"));
            redo(&mut h);
            assert!(*rows_now(&h) == *after, "{at}: and one redo brings both back with their ids");
            let again = reopened(&h);
            assert_eq!(form.named(&again, "Kiosk"), kiosk, "{at}: opened again");
        }
    });
}

#[test]
fn the_class_made_takes_attributes_and_stands_on_a_structure_diagram_at_once() {
    let (mut h, made, d) = use_cases(ThemeKind::Light);
    CLASS.open(&mut h);
    typed(&mut h, "Till");
    tap(&mut h, Key::Enter);
    let till = CLASS.named(&h, "Till");
    run(&mut h, "uml.attribute.add", json!({ "class": till, "name": "float" }));
    let boundary = read(&mut h, &d);
    assert_eq!((boundary[0]["width"].as_f64(), boundary[0]["height"].as_f64()), (Some(BOUNDARY_SIZE.0), Some(BOUNDARY_SIZE.1)));
    let classes = structure(&mut h, &made["Services"], "Classes");
    place(&mut h, &classes, &till, 20, 20);
    assert!(painted(&h).iter().any(|t| t.contains("float")), "its card shows the attribute: {:?}", painted(&h));
    assert_eq!(read(&mut h, &d), boundary, "and its boundary is as it was");
}

#[test]
fn the_boundary_is_where_the_click_was_on_a_canvas_zoomed_and_scrolled() {
    for form in FORMS {
        for zoom in [0.5, 1.7] {
            let (mut h, _, d) = use_cases(ThemeKind::Light);
            let canvas = &mut h.state_mut().canvas;
            (canvas.zoom, canvas.pan) = (zoom, canvas.pan + vec2(-333.0, 214.0));
            h.run();
            let spot = form.open(&mut h);
            typed(&mut h, "Kiosk");
            tap(&mut h, Key::Enter);
            let [(_, x, y, width, height)] = figures(&mut h, &d)[..] else { panic!("one figure") };
            let centre = vec2((x + width / 2.0) as f32, (y + height / 2.0) as f32);
            let canvas = &h.state().canvas;
            let drawn = rect_of(&h, "workspace.canvas").min + canvas.pan + centre * canvas.zoom;
            assert!((drawn - spot).length() <= 1.0 + zoom, "{} at {zoom}: {drawn:?} for {spot:?}", form.word);
        }
    }
}

#[test]
fn escape_and_cancel_make_nothing() {
    each(|theme, form| {
        for way in ["Escape", "Cancel", "Space on Cancel"] {
            let at = format!("{theme:?}, {}, {way}", form.word);
            let (mut h, _, _) = use_cases(theme);
            let (rows, label) = (rows_now(&h), undo_label(&h));
            form.open(&mut h);
            typed(&mut h, "Kiosk");
            match way {
                "Escape" => tap(&mut h, Key::Escape),
                "Cancel" => form.press(&mut h, "cancel"),
                _ => {
                    (0..3).for_each(|_| tap(&mut h, Key::Tab));
                    assert!(form.on(&h, "cancel"), "{at}");
                    tap(&mut h, Key::Space);
                }
            }
            form.back_on_the_canvas(&h, &at);
            as_before(&h, &rows, &label, &at);
            form.open(&mut h);
            assert_eq!((form.name(&h), form.selected_text(&h)), (form.first.into(), form.first.into()), "{at}: it starts afresh");
        }
    });
}

#[test]
fn an_empty_name_is_refused_under_the_name() {
    each(|theme, form| {
        for by_enter in [true, false] {
            let at = format!("{theme:?}, {}, by Enter {by_enter}", form.word);
            let (mut h, _, _) = use_cases(theme);
            let (rows, label, was) = (rows_now(&h), undo_label(&h), form.all(&h));
            form.open(&mut h);
            tap(&mut h, Key::Backspace);
            assert_eq!(form.name(&h), "", "{at}: the name suggested can be taken away and stays away");
            let create = |h: &mut Window| if by_enter { tap(h, Key::Enter) } else { form.press(h, "create") };
            create(&mut h);
            read_out(&h, "A name can't be empty.", &form.id("name.refused"));
            assert!(form.is_open(&h) && form.on(&h, "name"), "{at}");
            let [field, why, below] = ["name", "name.refused", "package"].map(|part| rect_of(&h, &form.id(part)));
            assert!(field.bottom() < why.top() && why.bottom() < below.top(), "{at}: {field:?} {why:?} {below:?}");
            as_before(&h, &rows, &label, &at);
            typed(&mut h, "Kiosk");
            assert!(!form.refused(&h, "name.refused"), "{at}: the refusal was of the empty name");
            create(&mut h);
            assert_eq!(form.made(&h, &was).len(), 1, "{at}");
        }
    });
}

#[test]
fn a_name_a_class_or_a_component_has_is_refused_with_the_way_to_place_it() {
    each(|theme, form| {
        for holder in FORMS {
            let at = format!("{theme:?}, {} beside a {}", form.word, holder.word);
            let (mut h, made, d) = use_cases(theme);
            let kiosk = holder.add(&mut h, &made["Services"], "Kiosk");
            select(&mut h, &[]);
            let (rows, label, was) = (rows_now(&h), undo_label(&h), form.all(&h));
            form.open(&mut h);
            typed(&mut h, "kiosk");
            tap(&mut h, Key::Enter);
            read_out(&h, &holder.taken("Kiosk"), &form.id("name.refused"));
            assert!(form.is_open(&h) && form.on(&h, "name"), "{at}");
            assert_eq!(cut_short(&h), Vec::<String>::new(), "{at}: the reason is whole");
            as_before(&h, &rows, &label, &at);
            assert_eq!(figures(&mut h, &d).len(), 0, "{at}");
            form.pick(&mut h, SHOP);
            assert_eq!((form.refused(&h, "name.refused"), form.name(&h).as_str()), (false, "kiosk"), "{at}: nothing of Shop has it");
            form.pick(&mut h, SERVICES);
            assert!(form.refused(&h, "name.refused"), "{at}: the same name in the same package is refused still");
            agent(&mut h, holder.rename, json!({ holder.word: kiosk, "name": "Stand" }));
            assert!(!form.refused(&h, "name.refused"), "{at}: the name is free now");
            form.press(&mut h, "create");
            assert!(form.made(&h, &was).contains(&(SERVICES.to_string(), "kiosk".to_string())), "{at}");
        }
    });
}

#[test]
fn a_name_another_classifier_has_is_refused_without_a_way_to_place_it() {
    each(|theme, form| {
        for (name, kind) in [("Catalogue", "an interface"), ("Booking", "an association class")] {
            let at = format!("{theme:?}, {} named as {kind}", form.word);
            let (mut h, _, _) = use_cases(theme);
            let (rows, label) = (rows_now(&h), undo_label(&h));
            form.open(&mut h);
            typed(&mut h, name);
            tap(&mut h, Key::Enter);
            read_out(&h, &format!("There is {kind} named {name} already."), &form.id("name.refused"));
            as_before(&h, &rows, &label, &at);
        }
    });
}

#[test]
fn a_typed_name_that_an_agent_takes_meanwhile_is_refused_the_same() {
    each(|theme, form| {
        let at = format!("{theme:?}, {}", form.word);
        let (mut h, made, d) = use_cases(theme);
        form.open(&mut h);
        typed(&mut h, "Kiosk");
        form.add(&mut h, &made["Services"], "Kiosk");
        assert_eq!((form.name(&h).as_str(), form.on(&h, "name")), ("Kiosk", true), "{at}: a typed name stays");
        let rows = rows_now(&h);
        tap(&mut h, Key::Enter);
        read_out(&h, &form.taken("Kiosk"), &form.id("name.refused"));
        assert!(*rows_now(&h) == *rows && figures(&mut h, &d).is_empty(), "{at}: no second one and no boundary");
        typed(&mut h, " of the club");
        tap(&mut h, Key::Enter);
        assert_eq!(figures(&mut h, &d).len(), 1, "{at}");
    });
}

#[test]
fn the_refusal_names_what_has_the_name_as_it_is_called_now() {
    each(|_, form| {
        let (mut h, made, _) = use_cases(ThemeKind::Light);
        let kiosk = form.add(&mut h, &made["Services"], "kiosk");
        form.open(&mut h);
        typed(&mut h, "KIOSK");
        tap(&mut h, Key::Enter);
        let why = form.id("name.refused");
        read_out(&h, &form.taken("kiosk"), &why);
        agent(&mut h, form.rename, json!({ form.word: kiosk, "name": "KIOSK" }));
        read_out(&h, &form.taken("KIOSK"), &why);
        agent(&mut h, "element.remove", json!({ "ids": [kiosk] }));
        form.add(&mut h, &made["Services"], "Kiosk");
        read_out(&h, &form.taken("Kiosk"), &why);
    });
}

#[test]
fn the_system_goes_into_the_package_picked() {
    each(|theme, form| {
        let at = format!("{theme:?}, {}", form.word);
        let (mut h, made, d) = use_cases(theme);
        run(&mut h, "uml.package.add", json!({ "name": "Rooms", "parent": made["Shop"] }));
        select(&mut h, &[]);
        let was = form.all(&h);
        form.open(&mut h);
        form.press(&mut h, "package");
        let rooms_of_shop = format!("{SHOP} › Rooms");
        assert_eq!(form.offered(&h), ["Commerce platform", SERVICES, ROOMS, SHOP, &rooms_of_shop], "{at}");
        tap(&mut h, Key::Escape);
        form.press(&mut h, "name");
        key(&mut h, Key::A, Modifiers::COMMAND);
        typed(&mut h, "Kiosk");
        form.pick(&mut h, &rooms_of_shop);
        assert_eq!((form.package(&h), form.name(&h)), (rooms_of_shop.clone(), "Kiosk".into()), "{at}");
        form.press(&mut h, "create");
        assert_eq!(form.made(&h, &was), one(&rooms_of_shop, "Kiosk"), "{at}");
        assert_eq!(figures(&mut h, &d).len(), 1, "{at}: on the diagram of Services");
    });
}

#[test]
fn on_a_diagram_of_a_class_the_nearest_package_is_chosen() {
    for form in FORMS {
        let (mut h, made) = prepared(ThemeKind::Light, SIZE);
        for (element, package_of_it) in [("Desk", SERVICES), ("Drawer", SERVICES), ("Rooms.Services", ROOMS), ("Shop.Desk", SHOP), ("Shop", SHOP)] {
            diagram_of(&mut h, &made[element], element);
            let was = form.all(&h);
            form.open(&mut h);
            assert_eq!(form.package(&h), package_of_it, "{element}");
            typed(&mut h, &format!("{} of {element}", form.title));
            tap(&mut h, Key::Enter);
            assert_eq!(form.made(&h, &was), one(package_of_it, &format!("{} of {element}", form.title)));
        }
        let root = run(&mut h, "uml.model.root", json!({}));
        diagram_of(&mut h, &root, "All");
        form.open(&mut h);
        assert_eq!(form.package(&h), "Commerce platform", "the project root");
    }
}

#[test]
fn the_suggested_name_is_free_among_all_classifiers_of_the_chosen_package() {
    each(|theme, form| {
        let at = format!("{theme:?}, {}", form.word);
        let (mut h, made, _) = use_cases(theme);
        form.add(&mut h, &made["Services"], form.first);
        run(&mut h, "uml.interface.add", json!({ "package": made["Shop"], "name": form.numbered(2) }));
        form.add(&mut h, &made["Shop"], &form.first.to_lowercase());
        select(&mut h, &[]);
        form.open(&mut h);
        assert_eq!((form.name(&h), form.selected_text(&h)), (form.numbered(2), form.numbered(2)), "{at}");
        run(&mut h, "uml.enumeration.add", json!({ "package": made["Services"], "name": form.numbered(2) }));
        assert_eq!((form.name(&h), form.selected_text(&h)), (form.numbered(3), form.numbered(3)), "{at}: an agent took it");
        form.pick(&mut h, ROOMS);
        assert_eq!(form.name(&h), form.first, "{at}");
        form.pick(&mut h, SHOP);
        assert_eq!(form.name(&h), form.numbered(3), "{at}");
        form.press(&mut h, "create");
        assert!(form.all(&h).contains(&(SHOP.to_string(), form.numbered(3))), "{at}");
    });
}

#[test]
fn a_typed_name_is_never_replaced() {
    let composing = |t: &str| Event::Ime(ImeEvent::Preedit { text: t.into(), active_range_chars: None });
    let end = Event::Key { key: Key::End, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    for form in FORMS {
        let (longer, same) = (format!("{}0", form.first), form.first.to_string());
        let ways: [(&str, Vec<Event>, &str); 5] = [
            ("typed", vec![Event::Text("Kiosk".into())], "Kiosk"),
            ("pasted over itself", vec![Event::Paste(same.clone())], &same),
            ("composed", vec![composing("カイ"), Event::Ime(ImeEvent::Commit("会員".into()))], "会員"),
            ("being composed", vec![composing("カイイン")], "カイイン"),
            ("one letter more", vec![end.clone(), Event::Text("0".into())], &longer),
        ];
        for (way, events, is) in ways {
            let (mut h, made, _) = use_cases(ThemeKind::Light);
            h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            form.open(&mut h);
            events.into_iter().for_each(|e| h.event(e));
            h.run();
            assert_eq!(form.name(&h), is, "{}, {way}", form.word);
            form.add(&mut h, &made["Services"], is);
            assert_eq!(form.name(&h), is, "{}, {way}: an agent took it", form.word);
            if way != "being composed" {
                form.pick(&mut h, SHOP);
                assert_eq!((form.package(&h).as_str(), form.name(&h).as_str()), (SHOP, is), "{way}: another package");
                form.press(&mut h, "create");
                assert!(form.all(&h).contains(&(SHOP.to_string(), is.to_string())), "{}, {way}", form.word);
            }
        }
    }
}

#[test]
fn a_package_removed_meanwhile_is_named_and_asks_for_another() {
    each(|theme, form| {
        let at = format!("{theme:?}, {}", form.word);
        let (mut h, made, d) = use_cases(theme);
        form.open(&mut h);
        typed(&mut h, "Kiosk");
        form.pick(&mut h, ROOMS);
        agent(&mut h, "element.remove", json!({ "ids": [made["Rooms"]] }));
        let was = form.all(&h);
        read_out(&h, &format!("{ROOMS} was removed. Choose another package."), &form.id("package.refused"));
        assert_eq!((form.name(&h).as_str(), form.package(&h).as_str()), ("Kiosk", "Choose a package"), "{at}");
        assert_eq!(cut_short(&h), Vec::<String>::new(), "{at}");
        for by_enter in [true, false] {
            if by_enter {
                form.press(&mut h, "name");
                tap(&mut h, Key::Enter);
            } else {
                form.press(&mut h, "create");
            }
            assert!(form.is_open(&h) && form.on(&h, "package"), "{at}: it asks for a package");
            assert_eq!(form.made(&h, &was), [], "{at}");
        }
        form.pick(&mut h, SHOP);
        assert_eq!((form.name(&h).as_str(), form.package(&h).as_str()), ("Kiosk", SHOP), "{at}");
        form.press(&mut h, "create");
        assert_eq!(form.made(&h, &was), one(SHOP, "Kiosk"), "{at}");
        assert_eq!(figures(&mut h, &d).len(), 1, "{at}");
    });
}

#[test]
fn a_diagram_removed_meanwhile_closes_the_form_and_says_so() {
    each(|theme, form| {
        let at = format!("{theme:?}, {}", form.word);
        let (mut h, _, d) = use_cases(theme);
        let was = form.all(&h);
        form.open(&mut h);
        typed(&mut h, "Kiosk");
        form.press(&mut h, "package");
        agent(&mut h, "diagram.remove", json!({ "diagram": d }));
        form.back_on_the_canvas(&h, &at);
        assert_eq!(h.state().canvas.notice.as_deref(), Some(form.no_diagram), "{at}");
        read_out(&h, form.no_diagram, "workspace.canvas.notice");
        tap(&mut h, Key::Enter);
        undo(&mut h);
        assert!(!form.is_open(&h) && form.made(&h, &was).is_empty(), "{at}: it stays closed");
    });
}

#[test]
fn a_diagram_an_agent_opens_meanwhile_changes_nothing_in_the_form() {
    for form in FORMS {
        for then in ["another diagram", "a structure diagram", "the tab closed"] {
            let at = format!("{}, {then}", form.word);
            let (mut h, made, d) = use_cases(ThemeKind::Light);
            let was = form.all(&h);
            let kind = if then == "another diagram" { USE_CASE_DIAGRAM } else { STRUCTURE_DIAGRAM };
            let other =
                (then != "the tab closed").then(|| run(&mut h, "diagram.add", json!({ "kind": kind, "element": made["Shop"], "name": "Other" })));
            form.open(&mut h);
            typed(&mut h, "Kio");
            match &other {
                Some(other) => archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(other).unwrap()),
                None => archforge_ui_egui::canvas::close_tab(h.state_mut(), Uuid::parse(&d).unwrap()),
            }
            h.run();
            assert!(form.is_open(&h) && form.on(&h, "name"), "{at}");
            typed(&mut h, "sk");
            tap(&mut h, Key::Enter);
            form.back_on_the_canvas(&h, &at);
            assert_eq!(form.made(&h, &was), one(SERVICES, "Kiosk"), "{at}");
            if let Some(other) = &other {
                assert_eq!(figures(&mut h, other).len(), 0, "{at}");
            }
            assert_eq!(figures(&mut h, &d).len(), 1, "{at}");
        }
    }
}

#[test]
fn while_the_project_is_busy_create_waits_and_says_why() {
    each(|theme, form| {
        for ending in ENDS_AS_IT_WAS {
            let at = format!("{theme:?}, {}, {ending}", form.word);
            let (mut h, _, _) = use_cases(theme);
            let host = std::sync::Arc::new(SavingHost::default());
            h.state_mut().services.projects = Some(host.clone());
            let was = form.all(&h);
            form.open(&mut h);
            typed(&mut h, "Kiosk");
            let rows = rows_now(&h);
            begin_hold(&mut h, ending);
            read_out(&h, "The project is busy", &form.id("held"));
            assert!(said(&h, &form.id("create")).unwrap().1, "{at}: Create is off");
            for part in ["package", "cancel", "name"] {
                tap(&mut h, Key::Tab);
                assert!(form.on(&h, part), "{at}: {part}");
            }
            tap(&mut h, Key::Enter);
            form.press(&mut h, "create");
            assert!(form.is_open(&h) && *rows_now(&h) == *rows, "{at}: it does nothing");
            end_hold(&mut h, &host, ending);
            assert_eq!((form.is_open(&h), form.name(&h).as_str()), (true, "Kiosk"), "{at}");
            assert!(!form.refused(&h, "held") && !said(&h, &form.id("create")).unwrap().1, "{at}");
            tap(&mut h, Key::Enter);
            assert_eq!(form.made(&h, &was), one(SERVICES, "Kiosk"), "{at}");
        }
    });
}

#[test]
fn an_older_version_sets_the_form_aside_until_current_work_is_back() {
    for form in FORMS {
        let (mut h, _, d) = use_cases(ThemeKind::Light);
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let there = rows_now(&h);
        form.choose(&mut h);
        press(&mut h, TOOL);
        begin_hold(&mut h, "a version read");
        let spot = free_spot(&h);
        click(&mut h, spot);
        typed(&mut h, "Kiosk");
        read_out(&h, "The project is busy", &form.id("held"));
        host.reads.lock().unwrap().remove(0).1.send(Ok(there.clone())).unwrap();
        h.steps(4);
        assert!(h.state().viewing().is_some() && !form.is_open(&h), "{}: the version is shown without it", form.word);
        assert!(!available(h.state(), "model.system-boundary.new-class"));
        assert!(h.state_mut().back_to_current_work());
        h.run();
        assert_eq!((form.name(&h).as_str(), form.on(&h, "name"), *rows_now(&h) == *there), ("Kiosk", true, true));
        tap(&mut h, Key::Enter);
        assert_eq!((figures(&mut h, &d).len(), form.is_open(&h)), (1, false));
    }
}

fn switched(form: Form, way: &str, there: impl Fn(&mut Window, &Made, &str), fill: impl Fn(&mut Window)) -> (Window, String) {
    let held = form.id("held");
    let start = || {
        let (mut h, made, d) = use_cases(ThemeKind::Light);
        form.choose(&mut h);
        (h, made, d)
    };
    switched_with([TOOL, &held], start, way, there, fill)
}

#[test]
fn a_switch_of_branch_and_a_restore_leave_the_form_with_what_was_typed() {
    for form in FORMS {
        for way in SWITCHES {
            let at = format!("{}, {way}", form.word);
            let more = |h: &mut Window, made: &Made, _: &str| _ = form.add(h, &made["Services"], form.first);
            let (mut h, d) = switched(form, way, more, |h| typed(h, "Kiosk"));
            assert_eq!((form.name(&h).as_str(), form.package(&h).as_str(), form.on(&h, "name")), ("Kiosk", SERVICES, true), "{at}");
            typed(&mut h, "s");
            let was = form.all(&h);
            tap(&mut h, Key::Enter);
            assert!(!form.is_open(&h) && was.contains(&(SERVICES.to_string(), form.first.to_string())), "{at}");
            assert_eq!((form.made(&h, &was), figures(&mut h, &d).len()), (one(SERVICES, "Kiosks"), 1), "{at}: made in the model there now");
            assert_eq!(uml_of(h.state()).system, form.system, "{at}: and the tool makes one again");

            let (h, _) = switched(form, way, more, |_| {});
            assert_eq!((form.name(&h), form.selected_text(&h)), (form.numbered(2), form.numbered(2)), "{at}: the name suggested is free there");
        }
    }
}

#[test]
fn what_is_not_there_after_a_switch_is_asked_for_or_closes_the_form() {
    for form in FORMS {
        for way in SWITCHES {
            let at = format!("{}, {way}", form.word);
            let without_shop = |h: &mut Window, made: &Made, _: &str| _ = agent(h, "element.remove", json!({ "ids": [made["Shop"]] }));
            let (mut h, d) = switched(form, way, without_shop, |h| {
                typed(h, "Kiosk");
                form.pick(h, SHOP);
            });
            read_out(&h, &format!("{SHOP} was removed. Choose another package."), &form.id("package.refused"));
            assert_eq!((form.name(&h).as_str(), form.package(&h).as_str()), ("Kiosk", "Choose a package"), "{at}");
            form.pick(&mut h, ROOMS);
            let was = form.all(&h);
            form.press(&mut h, "create");
            assert_eq!((form.made(&h, &was), figures(&mut h, &d).len()), (one(ROOMS, "Kiosk"), 1), "{at}");

            let without_the_diagram = |h: &mut Window, _: &Made, d: &str| _ = agent(h, "diagram.remove", json!({ "diagram": d }));
            let (mut h, _) = switched(form, way, without_the_diagram, |h| {
                typed(h, "Kiosk");
                form.press(h, "package");
            });
            assert!(!form.is_open(&h) && h.state().panels.menu.is_none(), "{at}");
            read_out(&h, form.no_diagram, "workspace.canvas.notice");
            let was = form.all(&h);
            tap(&mut h, Key::Enter);
            assert_eq!(form.made(&h, &was), [], "{at}");
        }
    }
}

#[test]
fn each_project_keeps_its_own_form_open() {
    let other = archforge_ui_egui::Opened { name: "Other".into(), path: "/tmp/Other.archforge".into(), ..Default::default() };
    let (mut h, _) = saving_harness(Some(commerce()), None);
    let ours = a_project_with_goals(&mut h);
    CLASS.open(&mut h);
    typed(&mut h, "Kiosk");
    goes_to(&mut h, &other);
    assert!(!CLASS.is_open(&h) && !painted_has(&h, "New class"), "nothing of it over the other project");
    let theirs = a_project_with_goals(&mut h);
    COMPONENT.open(&mut h);
    assert_eq!((COMPONENT.name(&h).as_str(), COMPONENT.selected_text(&h).as_str()), ("Component 1", "Component 1"));
    goes_to(&mut h, &commerce());
    assert_eq!((CLASS.name(&h).as_str(), CLASS.on(&h, "name"), COMPONENT.is_open(&h)), ("Kiosk", true, false));
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(CLASS.name(&h), "Kiosk", "nothing typed in the other project's form comes with it");
    tap(&mut h, Key::Enter);
    assert_eq!((CLASS.all(&h), figures(&mut h, &ours).len()), (one("Commerce platform", "Kiosk"), 1));
    goes_to(&mut h, &other);
    assert!(COMPONENT.is_open(&h) && COMPONENT.on(&h, "name"), "and back");
    typed(&mut h, "Stand");
    tap(&mut h, Key::Enter);
    assert_eq!((COMPONENT.all(&h), CLASS.all(&h).len(), figures(&mut h, &theirs).len()), (one("Other", "Stand"), 0, 1));
}

#[test]
fn a_long_name_makes_a_boundary_of_the_usual_size() {
    for form in FORMS {
        let (mut h, _, d) = use_cases(ThemeKind::Light);
        form.open(&mut h);
        typed(&mut h, &"Self-service kiosk of the northern branch ".repeat(6));
        tap(&mut h, Key::Enter);
        let (_, _, _, width, height) = figures(&mut h, &d)[0].clone();
        assert_eq!((width, height), BOUNDARY_SIZE, "{}", form.word);
    }
}

#[test]
fn an_older_notice_goes_as_the_form_opens() {
    for form in FORMS {
        let (mut h, _, _) = use_cases(ThemeKind::Light);
        h.state_mut().canvas.notice = Some("Already on this diagram".into());
        h.run();
        form.open(&mut h);
        assert!(!painted_has(&h, "Already on this diagram"), "{}", form.word);
    }
}

#[test]
fn a_click_beside_the_form_does_nothing() {
    each(|theme, form| {
        let at = format!("{theme:?}, {}", form.word);
        let (mut h, _, d) = use_cases(theme);
        form.open(&mut h);
        let rows = rows_now(&h);
        let card = rect_of(&h, &form.id("name")).union(rect_of(&h, &form.id("create"))).expand(24.0);
        let canvas = rect_of(&h, "workspace.canvas");
        typed(&mut h, "Kiosk");
        for beside in [canvas.left_top() + vec2(20.0, 80.0), rect_of(&h, TOOL).center(), card.center_top() - vec2(0.0, 40.0), Pos2::new(3.0, 3.0)] {
            assert!(!card.contains(beside));
            click(&mut h, beside);
            assert_eq!((form.is_open(&h), form.on(&h, "name")), (true, true), "{at}: {beside:?}");
        }
        typed(&mut h, "s");
        assert_eq!((form.name(&h).as_str(), *rows_now(&h) == *rows), ("Kiosks", true), "{at}: what was typed stays");
        form.press(&mut h, "package");
        click(&mut h, canvas.left_top() + vec2(20.0, 80.0));
        assert_eq!((form.is_open(&h), form.offered(&h).len(), form.on(&h, "package")), (true, 0, true), "{at}: only the list closes");
        form.press(&mut h, "create");
        assert_eq!(figures(&mut h, &d).len(), 1, "{at}");
    });
}

#[test]
fn the_package_list_works_by_its_keys() {
    each(|theme, form| {
        let at = format!("{theme:?}, {}", form.word);
        let (mut h, _, _) = use_cases(theme);
        let (rows, was) = (rows_now(&h), form.all(&h));
        form.open(&mut h);
        typed(&mut h, "Kiosk");
        tap(&mut h, Key::Tab);
        assert!(form.on(&h, "package"), "{at}");
        tap(&mut h, Key::Space);
        assert_eq!(form.offered(&h).len(), 4, "{at}: Space opens it");
        typed(&mut h, "platform sho");
        assert_eq!(form.offered(&h), [SHOP], "{at}");
        tap(&mut h, Key::Escape);
        assert_eq!((form.is_open(&h), form.offered(&h).len(), form.package(&h).as_str()), (true, 0, SERVICES), "{at}: Escape closes only the list");
        tap(&mut h, Key::Enter);
        typed(&mut h, "serv");
        tap(&mut h, Key::ArrowDown);
        tap(&mut h, Key::Enter);
        assert_eq!((form.is_open(&h), form.offered(&h).len(), form.package(&h).as_str()), (true, 0, ROOMS), "{at}");
        assert!(*rows_now(&h) == *rows, "{at}: Enter did not press Create too");
        tap(&mut h, Key::Tab);
        assert!(form.on(&h, "create"), "{at}");
        tap(&mut h, Key::Enter);
        assert_eq!(form.made(&h, &was), one(ROOMS, "Kiosk"), "{at}");
    });
}

#[test]
fn keys_pressed_in_one_frame_do_what_they_do_one_by_one() {
    let press = |key| [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
    for form in FORMS {
        let (mut h, _, _) = use_cases(ThemeKind::Light);
        let was = form.all(&h);
        form.open(&mut h);
        let text = |text: &str| vec![Event::Text(text.into())];
        let [tab, enter, escape] = [Key::Tab, Key::Enter, Key::Escape].map(|key| press(key).to_vec());
        let [down, up] = press(Key::Space);
        let space = vec![down, Event::Text(" ".into()), up];
        let events = [text("Kiosk"), tab.clone(), space, text("shop"), enter.clone(), tab, enter.clone(), escape, enter].concat();
        h.input_mut().events.extend(events);
        h.run();
        assert_eq!((form.is_open(&h), form.made(&h, &was)), (false, one(SHOP, "Kiosk")));
    }
}

#[test]
fn the_mouse_and_the_keys_take_turns_on_a_long_list_in_a_small_window() {
    for form in FORMS {
        let (mut h, made, _) = use_cases_in(ThemeKind::Light, vec2(800.0, 500.0));
        for n in 0..40 {
            run(&mut h, "uml.package.add", json!({ "name": format!("Room {n:02}"), "parent": made["Services"] }));
        }
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
        select(&mut h, &[]);
        let was = form.all(&h);
        form.open(&mut h);
        let window = egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 500.0));
        form.press(&mut h, "package");
        tap(&mut h, Key::ArrowDown);
        let first = form.offered(&h);
        let under = (h.state().canvas.pan, h.state().canvas.zoom, h.state().diagrams.scroll.clone());
        let list = form.rows(&h).iter().map(|(id, _)| rect_of(&h, id)).reduce(egui::Rect::union).unwrap();
        assert!(window.contains_rect(list), "{}: {list:?}", form.word);
        wheel(&mut h, list.center(), -240.0);
        rest(&mut h);
        assert_ne!(form.offered(&h), first, "{}: the wheel scrolls the list", form.word);
        assert_eq!((h.state().canvas.pan, h.state().canvas.zoom, h.state().diagrams.scroll.clone()), under, "{}", form.word);
        let (id, path) = form.rows(&h)[2].clone();
        press(&mut h, &id);
        assert_eq!((form.package(&h), form.on(&h, "package")), (path.clone(), true), "{}", form.word);
        tap(&mut h, Key::Tab);
        tap(&mut h, Key::Enter);
        assert_eq!(form.made(&h, &was), one(&path, form.first), "{}", form.word);
    }
}

#[test]
fn tab_walks_the_form_and_never_leaves_it() {
    for form in FORMS {
        let (mut h, _, _) = use_cases(ThemeKind::Light);
        form.open(&mut h);
        for part in ["package", "create", "cancel", "name", "package"] {
            tap(&mut h, Key::Tab);
            assert!(form.on(&h, part), "{part}");
        }
        for part in ["name", "cancel", "create"] {
            key(&mut h, Key::Tab, Modifiers::SHIFT);
            assert!(form.on(&h, part), "back to {part}");
        }
        for key in [Key::ArrowDown, Key::ArrowUp, Key::ArrowLeft, Key::ArrowRight] {
            tap(&mut h, key);
            assert!(["name", "package", "create", "cancel"].iter().any(|part| form.on(&h, part)), "{key:?}");
        }
    }
}

#[test]
fn a_question_over_the_form_takes_the_keys_until_it_is_answered() {
    for form in FORMS {
        let (mut h, _) = saving_harness(Some(commerce()), None);
        a_project_with_goals(&mut h);
        form.open(&mut h);
        typed(&mut h, "Kiosk");
        let rows = rows_now(&h);
        h.state_mut().request_quit();
        h.run();
        assert!(h.state().ask.is_some(), "unsaved changes are asked about");
        for key in [Key::Tab, Key::Tab, Key::Escape] {
            assert!(!form.on(&h, "name"), "{key:?}");
            tap(&mut h, key);
        }
        assert!(h.state().ask.is_none() && form.is_open(&h), "Escape closes the question alone");
        assert!(form.on(&h, "name") && *rows_now(&h) == *rows);
        tap(&mut h, Key::Enter);
        assert_eq!(form.all(&h), one("Commerce platform", "Kiosk"));
    }
}

#[test]
fn what_an_agent_does_leaves_the_form_and_its_list_as_they_are() {
    for form in FORMS {
        let (mut h, made, d) = use_cases(ThemeKind::Light);
        form.open(&mut h);
        typed(&mut h, "Kiosk");
        form.press(&mut h, "package");
        typed(&mut h, "serv");
        assert_eq!(form.offered(&h), [SERVICES, ROOMS]);
        let steps: [(&str, &str, Json); 5] = [
            ("a class", "uml.class.add", json!({ "package": made["Shop"], "name": "Till" })),
            ("a selection", "view.select", json!({ "ids": [made["Desk"]] })),
            ("a removal", "element.remove", json!({ "ids": [made["Loan"]] })),
            ("a note", "diagram.note", json!({ "diagram": d, "text": "Ask", "x": 0, "y": 0 })),
            ("a package renamed", "uml.package.rename", json!({ "package": made["Services"], "name": "Service desk" })),
        ];
        for (what, command, params) in steps {
            agent(&mut h, command, params);
            assert!(form.is_open(&h) && !form.rows(&h).is_empty(), "{what}: the form and its list stay");
        }
        undo(&mut h);
        redo(&mut h);
        tap(&mut h, Key::Escape);
        assert_eq!((form.name(&h).as_str(), form.package(&h).as_str()), ("Kiosk", "Commerce platform › Service desk"));
        form.press(&mut h, "create");
        assert_eq!(figures(&mut h, &d).iter().filter(|(title, ..)| title == "Kiosk").count(), 1);
    }
}

#[test]
fn the_forms_are_whole_in_every_language_and_a_small_window() {
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        for (form, size) in FORMS.into_iter().flat_map(|form| [(form, SIZE), (form, vec2(760.0, 420.0))]) {
            let (mut h, made, _) = use_cases_in(ThemeKind::Light, size);
            form.add(&mut h, &made["Services"], "Kiosk");
            select(&mut h, &[]);
            h.state_mut().state.explorer_collapsed = true;
            h.state_mut().state.panel_collapsed = true;
            h.run();
            form.open(&mut h);
            typed(&mut h, "Kiosk");
            tap(&mut h, Key::Enter);
            h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            h.state_mut().state.language = lang.code.into();
            h.run();
            let at = format!("{}, {}, {size:?}", lang.code, form.word);
            let why = said(&h, &form.id("name.refused")).unwrap().0;
            let words = [tr(form.title), tr(LINE), tr("Name"), tr("Package"), tr("Create"), why];
            let (shown, cut) = (painted(&h), cut_short(&h));
            for word in &words {
                assert!(shown.contains(word) && !cut.contains(word), "{at}: {word} in {shown:?}, cut: {cut:?}");
            }
            let english = words[0] == form.title || words[1] == LINE || words[5].contains("Existing system");
            assert_eq!(lang.code == "en", english, "{at}: {words:?}");
            assert_eq!(unnamed(&h), Vec::<String>::new(), "{at}");
            let window = egui::Rect::from_min_size(Pos2::ZERO, size);
            let controls = ["name", "name.refused", "package", "cancel", "create"].map(|part| rect_of(&h, &form.id(part)));
            assert!(controls.iter().all(|r| window.contains_rect(*r)), "{at}: {controls:?}");
            assert!(controls[3].right() < controls[4].left() && controls[2].bottom() < controls[4].top(), "{at}: {controls:?}");
        }
    }
}
