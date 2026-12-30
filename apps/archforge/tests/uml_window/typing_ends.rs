use super::actor_figures::{Actors, RENAME, Window, empty, figures, id, node_id, note, notice, open, place, read, retype, revision, undo_label};
use super::toolbars::press;
use super::use_case_contexts::{at as object, doc, run, tap, typed, undo};
use super::*;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::testing::clear_to_leave;
use egui::{Key, Modifiers};
use serde_json::json;

const NOTE: &str = "workspace.canvas.note";
const MEMBER: &str = "workspace.canvas.member.name";

struct Typing {
    h: Window,
    here: String,
    node: String,
    element: String,
    skill: String,
    result: String,
    package: String,
}

fn typing(what: &str) -> Typing {
    let (Actors { mut h, made, member, lending, .. }, [figure, _]) = figures(ThemeKind::Light);
    let structure = |h: &mut Window, name: &str| {
        let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Services"], "name": name });
        run(h, "diagram.add", p)
    };
    let result = structure(&mut h, "Result");
    let skill = run(&mut h, "skill.add", json!({ "name": "Lending rules", "body": "Be kind." }));
    open(&mut h, &result);
    press(&mut h, "workspace.canvas.effective.toggle");
    h.run_steps(3);
    assert!(h.state().canvas.effective.contains_key(&id(&result)));
    archforge_ui_egui::skill_tab::open(h.state_mut(), id(&skill));
    h.run_steps(3);
    let (here, node, element) = match what {
        "actor" => (lending, figure, member),
        "note" => {
            let node = note(&mut h, &lending, (560, 420));
            (lending, node.clone(), node)
        }
        _ => {
            let d = structure(&mut h, "Classes");
            let node = place(&mut h, &d, &made["Loan"], 300, 200);
            (d, node, made["Loan"].clone())
        }
    };
    open(&mut h, &here);
    if what == "member" {
        assert!(archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_inline::open(cx, id(&element), uml_panel::MemberKind::Attribute, None)));
        h.run_steps(2);
    } else {
        let at = rect_of(&h, &node_id(&node)).center();
        if what == "note" {
            double_click(&mut h, at);
        } else {
            click(&mut h, at);
            tap(&mut h, Key::F2);
        }
    }
    let t = Typing { h, here, node, element, skill, result, package: made["Services"].clone() };
    assert!(fields(&t.h), "{what}: open");
    t
}

fn fields(h: &Window) -> bool {
    let open = h.state().canvas.rename.is_some() || h.state().canvas.note_edit.is_some() || uml_of(h.state()).inline.is_some();
    assert!(open || ![RENAME, NOTE, MEMBER].iter().any(|field| has_id(h, field)));
    open
}

fn text(t: &mut Typing, what: &str) -> String {
    match what {
        "note" => {
            let nodes = read(&mut t.h, &t.here);
            nodes.iter().find(|n| n["id"] == json!(t.node)).unwrap()["text"].as_str().unwrap().to_string()
        }
        "member" => {
            let class = object(doc(&t.h), &t.element);
            let names = archforge_uml::members::attributes(doc(&t.h), class).into_iter().map(|a| archforge_core::name_of(doc(&t.h), a));
            names.collect::<Vec<_>>().join(", ")
        }
        _ => archforge_core::name_of(doc(&t.h), object(doc(&t.h), &t.element)),
    }
}

fn details(h: &mut Window) {
    h.state_mut().services.projects = Some(std::sync::Arc::new(SavingHost::default()));
    h.state_mut().state.show_explorer(Explorer::SourceControl);
    archforge_ui_egui::testing::open_version_details(h.state_mut(), version_row("c1", None, (None, false), "2026-11-06T15:05:00Z"));
    h.run_steps(3);
    assert!(has_id(h, "workspace.version-details.view"));
}

type Way = fn(&mut Typing);

const WAYS: [(&str, Way); 5] = [
    ("a skill's tab", |t| press(&mut t.h, &format!("workspace.tabs.{}", t.skill))),
    ("a tab with Effective contents", |t| press(&mut t.h, &format!("workspace.tabs.{}", t.result))),
    ("its tab closed", |t| press(&mut t.h, &format!("workspace.tabs.{}.close", t.here))),
    ("the last tab closed", |t| {
        for other in [t.skill.clone(), t.result.clone()] {
            archforge_ui_egui::canvas::close_tab(t.h.state_mut(), id(&other));
        }
        for left in t.h.state().canvas.tabs.clone() {
            if left != id(&t.here) {
                archforge_ui_egui::canvas::close_tab(t.h.state_mut(), left);
            }
        }
        t.h.step();
        press(&mut t.h, &format!("workspace.tabs.{}.close", t.here));
        assert_eq!(t.h.state().canvas.active, None);
    }),
    ("a version's details", |t| details(&mut t.h)),
];

#[test]
fn a_text_still_typed_ends_whatever_takes_the_place_of_its_diagram() {
    for (what, (way, go)) in ["actor", "class", "note", "member"].into_iter().flat_map(|what| WAYS.map(|way| (what, way))) {
        for refused in [false, true] {
            for entered in [false, true] {
                let mut t = typing(what);
                let case = format!("{what}, {way}, refused {refused}, entered {entered}");
                let was = text(&mut t, what);
                if what == "member" {
                    typed(&mut t.h, "rating");
                    if refused {
                        tap(&mut t.h, Key::Tab);
                        typed(&mut t.h, "Currency");
                    }
                } else {
                    retype(&mut t.h, if refused { " " } else { "rating" });
                }
                if entered {
                    key(&mut t.h, Key::Enter, if what == "note" { Modifiers::COMMAND } else { Modifiers::NONE });
                }
                go(&mut t);
                t.h.run_steps(3);
                assert!(!fields(&t.h), "{case}: ended");
                let now = text(&mut t, what);
                assert_eq!(now, if refused { was.as_str() } else { "rating" }, "{case}: {:?}", notice(&t.h));
                assert_eq!(notice(&t.h).is_some(), refused, "{case}: {:?}", notice(&t.h));
                if let Some(why) = notice(&t.h) {
                    assert!(has_id(&t.h, "workspace.canvas.notice") && painted(&t.h).contains(&why), "{case}: {why} can be read");
                }
                assert_eq!(clear_to_leave(t.h.state_mut(), None), Ok(()), "{case}: another version can be picked");
                t.h.state_mut().services.projects = None;
                let after = revision(&t.h);
                open(&mut t.h, &t.here.clone());
                t.h.state_mut().state.show_explorer(Explorer::Models);
                t.h.run_steps(3);
                assert!(!fields(&t.h) && revision(&t.h) == after, "{case}: nor opens again");
                if !refused {
                    let step = undo_label(&t.h);
                    undo(&mut t.h);
                    assert_eq!(text(&mut t, what), was, "{case}: one undo step, {step:?}");
                }
            }
        }
    }
}

#[test]
fn a_text_taken_as_a_skill_shows_is_unsaved_work() {
    for what in ["actor", "class", "note", "member"] {
        let mut t = typing(what);
        t.h.state_mut().session.as_mut().unwrap().mark_saved().unwrap();
        retype(&mut t.h, "rating");
        press(&mut t.h, &format!("workspace.tabs.{}", t.skill));
        let first = t.h.state().active.unwrap();
        assert!(t.h.state().tab_unsaved(first), "{what}");
        t.h.state_mut().close_project();
        t.h.run_steps(2);
        assert!(matches!(t.h.state().ask, Some(archforge_ui_egui::close_ask::Ask::Unsaved { .. })), "{what}: closing asks");
    }
}

#[test]
fn a_refused_name_ends_as_its_project_is_left() {
    let mut t = typing("actor");
    retype(&mut t.h, " ");
    tap(&mut t.h, Key::Enter);
    t.h.state_mut().go_home();
    t.h.run_steps(2);
    t.h.state_mut().activate(0);
    t.h.run_steps(3);
    assert!(!fields(&t.h), "ended");
    assert!(notice(&t.h).is_some_and(|why| painted(&t.h).contains(&why)), "{:?}", notice(&t.h));
    let at = empty(&t.h);
    click(&mut t.h, at);
}

fn refused(what: &str) -> Typing {
    let mut t = typing(what);
    t.h.state_mut().state.show_panel(Panel::Properties);
    refuse(&mut t.h, what);
    t
}

fn refuse(h: &mut Window, what: &str) {
    retype(h, if what == "member" { "rating" } else { " " });
    if what == "member" {
        tap(h, Key::Tab);
        typed(h, "Currency");
    }
    key(h, Key::Enter, if what == "note" { Modifiers::COMMAND } else { Modifiers::NONE });
    assert!(fields(h), "{what}: refused");
}

#[test]
fn a_refusal_to_leave_brings_the_open_field_into_sight() {
    let in_models = || {
        let (Actors { mut h, member, .. }, _) = figures(ThemeKind::Light);
        press(&mut h, &super::actors::row(&member));
        tap(&mut h, Key::F2);
        retype(&mut h, " ");
        tap(&mut h, Key::Enter);
        (h, member)
    };
    let in_properties = || {
        let (Actors { mut h, made, .. }, _) = figures(ThemeKind::Light);
        press(&mut h, &super::actors::row(&made["Loan"]));
        press(&mut h, "workspace.properties.attributes.add");
        h
    };
    let away = [egui::vec2(0.0, 5000.0), egui::vec2(-5000.0, 0.0)];
    let mut cases: Vec<(String, Window, &str)> = Vec::new();
    for (what, field) in [("actor", RENAME), ("class", RENAME), ("note", NOTE), ("member", MEMBER)] {
        for by in away {
            let mut h = refused(what).h;
            super::actor_figures::wheel(&mut h, by);
            cases.push((format!("{what}, {by:?}"), h, field));
        }
    }
    for hide in ["workspace.explorers.models", "workspace.explorers.diagrams", "workspace.explorers.source-control"] {
        let (mut h, _) = in_models();
        press(&mut h, hide);
        cases.push((format!("Models, {hide}"), h, "workspace.explorer.rename"));
    }
    let (mut h, member) = in_models();
    let package = doc(&h).uuid(archforge_uml::commands::package_of(doc(&h), object(doc(&h), &member)).unwrap()).unwrap();
    for n in 0..60 {
        run(&mut h, "uml.class.add", json!({ "package": package.to_string(), "name": format!("Filler {n:02}") }));
    }
    let over = rect_of(&h, "workspace.explorer.filter").center() + egui::vec2(0.0, 300.0);
    super::actor_figures::wheel_at(&mut h, over, egui::vec2(0.0, -900.0));
    cases.push(("Models, scrolled".into(), h, "workspace.explorer.rename"));
    for hide in ["workspace.panels.skills", "workspace.panels.properties"] {
        let mut h = in_properties();
        press(&mut h, hide);
        cases.push((format!("Properties, {hide}"), h, "workspace.properties.member.name"));
    }
    for (case, mut h, field) in cases {
        assert!(!has_id(&h, field), "{case}: out of sight");
        assert!(clear_to_leave(h.state_mut(), None).is_err(), "{case}: still being typed");
        h.run_steps(4);
        assert!(has_id(&h, field), "{case}: in sight again");
        let seen = rect_of(&h, field);
        assert!(h.ctx.content_rect().contains_rect(seen), "{case}: {seen:?}");
        tap(&mut h, Key::Escape);
        assert!(clear_to_leave(h.state_mut(), None).is_ok(), "{case}: Escape cancels it");
    }
}

fn refused_on_cards() -> Vec<(String, Window, &'static str)> {
    let mut cases: Vec<(String, Window, &str)> =
        [("actor", RENAME), ("class", RENAME), ("note", NOTE)].map(|(what, field)| (what.to_string(), refused(what).h, field)).into();
    for zoom in [1.0, 2.0, 4.0] {
        let mut t = typing("member");
        tap(&mut t.h, Key::Escape);
        for n in 0..20 {
            run(&mut t.h, "uml.attribute.add", json!({ "class": t.element, "name": format!("field{n:02}") }));
        }
        t.h.state_mut().canvas.zoom = zoom;
        let class = id(&t.element);
        assert!(archforge_ui_egui::testing::cx(t.h.state_mut(), |cx| uml_inline::open(cx, class, uml_panel::MemberKind::Attribute, None)));
        t.h.run_steps(2);
        refuse(&mut t.h, "member");
        cases.push((format!("the last of 20 attributes at {zoom}"), t.h, MEMBER));
    }
    cases
}

fn row_of(h: &Window, field: &str) -> egui::Rect {
    let drawn = |id: &str| h.ctx.read_response(archforge_shell_api::widgets::egui_id(id)).map(|r| r.rect);
    let beside = if field == MEMBER { drawn("workspace.canvas.member.type") } else { None };
    let field = drawn(field).expect("the field is drawn");
    beside.map_or(field, |beside| field.union(beside))
}

fn puts(h: &mut Window, field: &str, at: egui::Pos2) {
    let by = at - row_of(h, field).center();
    h.state_mut().canvas.pan += by;
    h.run_steps(2);
}

#[test]
fn a_refusal_leaves_a_field_in_sight_where_it_is() {
    let mut moved = Vec::new();
    for (case, mut h, field) in refused_on_cards() {
        let canvas = rect_of(&h, "workspace.canvas");
        for at in [canvas.center(), canvas.center_top() + egui::vec2(0.0, 60.0), canvas.center_bottom() - egui::vec2(0.0, 60.0)] {
            puts(&mut h, field, at);
            let before = row_of(&h, field);
            assert!(canvas.contains_rect(before), "{case}: in sight at {at:?}");
            assert!(clear_to_leave(h.state_mut(), None).is_err(), "{case}: still being typed");
            h.run_steps(4);
            if row_of(&h, field) != before {
                moved.push(format!("{case}, at {at:?}"));
            }
        }
    }
    assert!(moved.is_empty(), "{moved:#?}");
}

#[test]
fn a_refusal_brings_a_field_on_a_card_into_sight_whole() {
    let mut cut = Vec::new();
    for (case, mut h, field) in refused_on_cards() {
        let canvas = rect_of(&h, "workspace.canvas");
        for at in [canvas.left_center(), canvas.right_center(), canvas.center_top(), canvas.center_bottom() + egui::vec2(0.0, 3000.0)] {
            puts(&mut h, field, at);
            assert!(!canvas.contains_rect(row_of(&h, field)), "{case}: cut at {at:?}");
            assert!(clear_to_leave(h.state_mut(), None).is_err(), "{case}: still being typed");
            h.run_steps(4);
            if !canvas.contains_rect(row_of(&h, field)) {
                cut.push(format!("{case}, at {at:?}"));
            }
        }
    }
    assert!(cut.is_empty(), "{cut:#?}");
}

#[test]
fn a_drag_ends_as_its_diagram_is_no_longer_drawn() {
    let mut left = Vec::new();
    for what in ["a figure", "a selection box", "the minimap"] {
        for away in ["a skill", "Effective contents", "another diagram"] {
            let mut t = typing("class");
            tap(&mut t.h, Key::Escape);
            let other = run(&mut t.h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": t.package, "name": "Other" }));
            let from = match what {
                "a figure" => rect_of(&t.h, &node_id(&t.node)).center(),
                "a selection box" => empty(&t.h),
                _ => rect_of(&t.h, "workspace.minimap.view").center(),
            };
            let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            t.h.event(egui::Event::PointerMoved(from));
            t.h.event(button(from, true));
            t.h.step();
            for x in [8.0, 16.0, 24.0] {
                t.h.event(egui::Event::PointerMoved(from + egui::vec2(x, 0.0)));
                t.h.step();
            }
            let dragged = |h: &Window| h.state().canvas.gesture.is_some() || h.state().canvas.minimap_drag.is_some();
            assert!(dragged(&t.h), "{what}: dragged");
            let was = read(&mut t.h, &t.here);
            match away {
                "a skill" => archforge_ui_egui::skill_tab::open(t.h.state_mut(), id(&t.skill)),
                "another diagram" => archforge_ui_egui::canvas::open(t.h.state_mut(), id(&other)),
                _ => archforge_ui_egui::canvas::open(t.h.state_mut(), id(&t.result)),
            }
            t.h.step();
            if dragged(&t.h) {
                left.push(format!("{what}, {away}: still dragged"));
            }
            t.h.event(button(from + egui::vec2(24.0, 0.0), false));
            t.h.run_steps(3);
            if read(&mut t.h, &t.here) != was {
                left.push(format!("{what}, {away}: the release moved it out of sight"));
            }
            if clear_to_leave(t.h.state_mut(), None).is_err() {
                left.push(format!("{what}, {away}: refused after the release"));
            }
        }
    }
    assert!(left.is_empty(), "{left:#?}");
}

#[test]
fn a_drawing_ends_as_a_version_s_details_cover_it() {
    let (mut h, ..) = super::actor_figures::drawing(2);
    assert!(clear_to_leave(h.state_mut(), None).is_err(), "a drawing in sight is an edit");
    details(&mut h);
    assert_eq!((super::actor_figures::ends(&h), clear_to_leave(h.state_mut(), None)), (0, Ok(())));
}
