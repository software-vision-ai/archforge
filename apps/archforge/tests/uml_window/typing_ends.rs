use super::actor_figures::{
    Actors, RENAME, Window, draws, empty, ends, figures, id, node_id, note, notice, open, place, read, retype, revision, structure, undo_label,
};
use super::actor_properties::{ENDS_AS_IT_WAS, begin_hold, end_hold, other_branch};
use super::toolbars::press;
use super::use_case_contexts::{at as object, doc, run, tap, typed, undo};
use super::*;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::testing::clear_to_leave;
use egui::{Key, Modifiers};
use serde_json::json;

const NOTE: &str = "workspace.canvas.note";
const MEMBER: &str = "workspace.canvas.member.name";
const KINDS: [&str; 4] = ["actor", "class", "note", "member"];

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
    let result = structure(&mut h, &made["Services"], "Result");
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
            let d = structure(&mut h, &made["Services"], "Classes");
            let node = place(&mut h, &d, &made["Loan"], 300, 200);
            (d, node, made["Loan"].clone())
        }
    };
    open(&mut h, &here);
    let mut t = Typing { h, here, node, element, skill, result, package: made["Services"].clone() };
    open_field(&mut t, what);
    t
}

fn open_field(t: &mut Typing, what: &str) {
    if what == "member" {
        let class = id(&t.element);
        assert!(archforge_ui_egui::testing::cx(t.h.state_mut(), |cx| uml_inline::open(cx, class, uml_panel::MemberKind::Attribute, None)));
        t.h.run_steps(2);
    } else {
        let at = rect_of(&t.h, &node_id(&t.node)).center();
        if what == "note" {
            double_click(&mut t.h, at);
        } else {
            click(&mut t.h, at);
            tap(&mut t.h, Key::F2);
        }
    }
    assert!(fields(&t.h), "{what}: open");
}

fn fill(h: &mut Window, what: &str, refused: bool) {
    if what == "member" {
        typed(h, "rating");
        if refused {
            tap(h, Key::Tab);
            typed(h, "Currency");
        }
    } else {
        retype(h, if refused { " " } else { "rating" });
    }
}

fn enter(h: &mut Window, what: &str) {
    key(h, Key::Enter, if what == "note" { Modifiers::COMMAND } else { Modifiers::NONE });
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

fn close_others(t: &mut Typing) {
    let here = id(&t.here);
    for other in t.h.state().canvas.tabs.clone().into_iter().filter(|tab| *tab != here) {
        archforge_ui_egui::canvas::close_tab(t.h.state_mut(), other);
    }
}

type Way = fn(&mut Typing);

const WAYS: [(&str, Way); 5] = [
    ("a skill's tab", |t| press(&mut t.h, &format!("workspace.tabs.{}", t.skill))),
    ("a tab with Effective contents", |t| press(&mut t.h, &format!("workspace.tabs.{}", t.result))),
    ("its tab closed", |t| press(&mut t.h, &format!("workspace.tabs.{}.close", t.here))),
    ("the last tab closed", |t| {
        close_others(t);
        t.h.step();
        press(&mut t.h, &format!("workspace.tabs.{}.close", t.here));
        assert_eq!(t.h.state().canvas.active, None);
    }),
    ("a version's details", |t| details(&mut t.h)),
];

#[test]
fn a_text_still_typed_ends_whatever_takes_the_place_of_its_diagram() {
    for (what, (way, go)) in KINDS.into_iter().flat_map(|what| WAYS.map(|way| (what, way))) {
        for refused in [false, true] {
            for entered in [false, true] {
                let mut t = typing(what);
                let case = format!("{what}, {way}, refused {refused}, entered {entered}");
                let was = text(&mut t, what);
                fill(&mut t.h, what, refused);
                if entered {
                    enter(&mut t.h, what);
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

fn lies_over(h: &Window, why: &str) -> Vec<String> {
    let Some(area) = super::models::painted_whole(h, why) else { return vec!["it is cut short".into()] };
    let controls = h.state().widgets().iter().filter(|w| w.id.starts_with("workspace.skill.") && rect_of(h, &w.id).intersects(area));
    let mut over: Vec<String> = controls.map(|w| w.id.clone()).collect();
    let mut later = false;
    for c in &h.output().shapes {
        let words = if let egui::Shape::Text(t) = &c.shape { Some(t.galley.text()) } else { None };
        let seen = c.clip_rect.intersect(c.shape.visual_bounding_rect());
        if words == Some(why) {
            later = true;
        } else if (later || words.is_some()) && seen.is_positive() && seen.intersects(area) {
            over.push(words.unwrap_or("a shape").into());
        }
    }
    over
}

#[test]
fn a_reason_of_several_lines_reads_whole_above_a_skill() {
    const LONG: &str = "Member of the reading club for the children of the northern district who has paid the fee for this year and for the next one";
    let mut wrong = Vec::new();
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for (size, name, several) in [
            ([1440.0, 900.0], "Guest", false),
            ([1440.0, 900.0], LONG, true),
            ([1100.0, 720.0], "Volunteer of the northern reading club", true),
            ([800.0, 600.0], LONG, true),
        ] {
            let mut t = typing("actor");
            t.h.state_mut().state.theme = theme;
            super::actors::added(&mut t.h, &t.package, name);
            retype(&mut t.h, name);
            tap(&mut t.h, Key::Enter);
            archforge_ui_egui::canvas::close_tab(t.h.state_mut(), id(&t.result));
            t.h.set_size(size.into());
            t.h.run_steps(3);
            press(&mut t.h, &format!("workspace.tabs.{}", t.skill));
            t.h.run_steps(3);
            let over = lies_over(&t.h, &notice(&t.h).expect("refused"));
            let below = rect_of(&t.h, "workspace.skill.name");
            t.h.state_mut().canvas.notice = None;
            t.h.run_steps(3);
            let moved = below.top() - rect_of(&t.h, "workspace.skill.name").top();
            if !over.is_empty() || (moved > 0.0) != several {
                wrong.push(format!("{theme:?}, {size:?}, {name}: the tab is {moved} lower, over the reason: {}", over.join(", ")));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_text_taken_as_a_skill_shows_is_unsaved_work() {
    for what in KINDS {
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
    fill(h, what, true);
    enter(h, what);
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
        open_field(&mut t, "member");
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

const MESSAGE: &str = "workspace.canvas.notice";
const FIELDS: [(&str, &str); 4] = [("actor", RENAME), ("class", RENAME), ("note", NOTE), ("member", MEMBER)];

fn picks_a_version(h: &mut Window) {
    assert!(!archforge_ui_egui::testing::view_version(h.state_mut(), "c1".into(), "yesterday".into()));
    h.run_steps(4);
    assert!(painted_has(h, "Finish or cancel your edit first."), "{:?}", notice(h));
}

pub(super) fn lies_on_the_canvas(h: &Window) -> Vec<(&'static str, egui::Rect)> {
    let around = |what, parts: &str, by| {
        let parts = h.state().widgets().iter().filter(|w| w.id.starts_with(parts)).map(|w| rect_of(h, &w.id));
        Some((what, parts.reduce(egui::Rect::union)?.expand2(by)))
    };
    let toolbar = around("the toolbar", "workspace.tools.", egui::vec2(7.0, 9.0));
    let list = around("the version list", "workspace.header.version.", egui::Vec2::splat(6.0));
    let all = [
        ("the minimap", "workspace.minimap"),
        ("the message", MESSAGE),
        ("the toast", "workspace.toast"),
        ("the path", "workspace.canvas.path"),
        ("the switch to Effective contents", "workspace.canvas.effective.toggle"),
        ("the way back to Effective contents", "workspace.canvas.effective.return"),
        ("the toast of a conversation", "workspace.chat.toast"),
        ("the hint of a drawing", "workspace.canvas.gestureHint"),
    ];
    all.into_iter().filter(|(_, id)| has_id(h, id)).map(|(what, id)| (what, rect_of(h, id))).chain(toolbar).chain(list).collect()
}

pub(super) fn covers(h: &Window, part: egui::Rect) -> Vec<&'static str> {
    let outside = (!rect_of(h, "workspace.canvas").expand(2.0).contains_rect(part)).then_some("the edge of the canvas");
    let over = lies_on_the_canvas(h).into_iter().filter(|(_, at)| at.shrink(2.0).intersects(part)).map(|(what, _)| what);
    over.chain(outside).collect()
}

const ALSO: [Way; 6] = [
    |_| {},
    |t| {
        let undo_label = undo_label(&t.h);
        t.h.state_mut().canvas.toast = Some(archforge_shell_api::canvas::Toast { text: "Moved".into(), until: u64::MAX, undo_label });
    },
    |t| super::keys_of_the_selection::deletes_a_conversation(&mut t.h),
    |t| {
        uml_of_mut(t.h.state_mut()).relation = uml_relate::Relate::NAry;
        t.h.state_mut().canvas.tool = archforge_shell_api::canvas::Tool::Connect("relationship");
    },
    |t| _ = t.h.state_mut().canvas.returns.insert(id(&t.here), id(&t.result)),
    |t| {
        t.h.state_mut().services.projects = Some(std::sync::Arc::new(SavingHost::default()));
        press(&mut t.h, "workspace.header.version");
    },
];

#[test]
fn a_message_that_an_edit_is_open_comes_with_its_field_clear_of_all_that_lies_over_the_canvas() {
    let (mut covered, mut tried) = (Vec::new(), std::collections::BTreeSet::new());
    for (what, field) in FIELDS {
        for also in ALSO {
            let mut t = refused(what);
            also(&mut t);
            let mut h = t.h;
            h.run_steps(2);
            picks_a_version(&mut h);
            for (over, at) in lies_on_the_canvas(&h) {
                puts(&mut h, field, at.center());
                assert!(at.shrink(2.0).intersects(row_of(&h, field)), "{what}: behind {over}");
                tried.insert(over);
                picks_a_version(&mut h);
                let still = covers(&h, row_of(&h, field));
                if !still.is_empty() {
                    covered.push(format!("{what}, put behind {over}: {still:?}"));
                }
            }
        }
    }
    assert_eq!(tried.len(), 10, "{tried:?}");
    assert!(covered.is_empty(), "{covered:#?}");
}

#[test]
fn a_message_that_an_edit_is_open_leaves_a_diagram_whose_field_is_clear_where_it_is() {
    let mut moved = Vec::new();
    for (what, field) in FIELDS {
        let mut h = refused(what).h;
        picks_a_version(&mut h);
        let (canvas, half) = (rect_of(&h, "workspace.canvas"), row_of(&h, field).size() / 2.0 + egui::Vec2::splat(3.0));
        let beside = lies_on_the_canvas(&h).into_iter().flat_map(|(over, at)| {
            [
                (over, at.center_top() - egui::vec2(0.0, half.y)),
                (over, at.center_bottom() + egui::vec2(0.0, half.y)),
                (over, at.left_center() - egui::vec2(half.x, 0.0)),
                (over, at.right_center() + egui::vec2(half.x, 0.0)),
            ]
        });
        let mut clear = 0;
        let open = [("the middle", canvas.center()), ("the first corner", canvas.min + half)];
        for (over, at) in beside.chain(open).collect::<Vec<_>>() {
            puts(&mut h, field, at);
            let before = row_of(&h, field);
            if !covers(&h, before).is_empty() {
                continue;
            }
            clear += 1;
            picks_a_version(&mut h);
            if row_of(&h, field) != before {
                moved.push(format!("{what}, beside {over} at {at:?}"));
            }
        }
        assert!(clear > 4, "{what}: {clear} places");
    }
    assert!(moved.is_empty(), "{moved:#?}");
}

fn pointer(h: &mut Window, at: egui::Pos2, button: Option<(egui::PointerButton, bool)>) {
    h.event(match button {
        Some((button, pressed)) => egui::Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE },
        None => egui::Event::PointerMoved(at),
    });
    h.run_steps(2);
}

fn on_the_diagram(h: &Window, at: egui::Pos2) -> egui::Vec2 {
    let canvas = &h.state().canvas;
    (at - rect_of(h, "workspace.canvas").min - canvas.pan) / canvas.zoom
}

fn slides_as_refused(h: &mut Window, button: egui::PointerButton, from: egui::Pos2, refuses: impl FnOnce(&mut Window)) -> f32 {
    let step = egui::vec2(20.0, -20.0);
    pointer(h, from, None);
    pointer(h, from, Some((button, true)));
    pointer(h, from + step, None);
    pointer(h, from + step * 2.0, None);
    let under_the_mouse = on_the_diagram(h, from + step * 2.0);
    refuses(h);
    assert!(painted_has(h, "Finish or cancel your edit first."), "{:?}", notice(h));
    let slid = (on_the_diagram(h, from + step * 2.0) - under_the_mouse).length();
    pointer(h, from + step * 3.0, None);
    pointer(h, from + step * 3.0, Some((button, false)));
    h.run_steps(4);
    slid
}

fn older_version(h: &mut Window) {
    archforge_ui_egui::testing::view_version(h.state_mut(), "c1".into(), "yesterday".into());
    h.run_steps(3);
}

#[test]
fn a_step_refused_during_a_drag_shows_the_field_once_the_button_is_up() {
    let mut wrong = Vec::new();
    for (what, field) in FIELDS {
        for drags in ["a card", "the diagram by the middle button", "the diagram by the tool Pan"] {
            let mut t = refused(what);
            let minimap = rect_of(&t.h, "workspace.minimap").center();
            puts(&mut t.h, field, minimap);
            let middle = on_the_diagram(&t.h, rect_of(&t.h, "workspace.canvas").center());
            let card = note(&mut t.h, &t.here, (middle.x as i32 - 100, middle.y as i32));
            t.h.run_steps(2);
            if drags.ends_with("Pan") {
                t.h.state_mut().canvas.tool = archforge_shell_api::canvas::Tool::Pan;
            }
            let from = rect_of(&t.h, &node_id(&card)).center();
            let button = if drags.ends_with("button") { egui::PointerButton::Middle } else { egui::PointerButton::Primary };
            let was = node_bounds(&t.h, &card);
            let slid = slides_as_refused(&mut t.h, button, from, older_version);
            if slid > 1.0 {
                wrong.push(format!("{what}, {drags}: the diagram slid by {slid} under the mouse"));
            }
            let (now, moved) = (node_bounds(&t.h, &card), if drags == "a card" { 60.0 } else { 0.0 });
            assert!((now.x - was.x - moved).abs() < 1.0 && (now.y - was.y + moved).abs() < 1.0, "{what}, {drags}: {was:?} {now:?}");
            assert_eq!(covers(&t.h, row_of(&t.h, field)), Vec::<&str>::new(), "{what}, {drags}: the field shows once the button is up");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn an_older_version_read_as_a_card_is_dragged_leaves_the_card_under_the_mouse() {
    let mut t = refused("actor");
    let host = std::sync::Arc::new(SavingHost::default());
    t.h.state_mut().services.projects = Some(host.clone());
    t.h.run_steps(2);
    host.version_reads.lock().unwrap().clear();
    let minimap = rect_of(&t.h, "workspace.minimap").center();
    puts(&mut t.h, RENAME, minimap);
    let middle = on_the_diagram(&t.h, rect_of(&t.h, "workspace.canvas").center());
    let card = note(&mut t.h, &t.here, (middle.x as i32 - 100, middle.y as i32));
    t.h.run_steps(2);
    key(&mut t.h, Key::ArrowLeft, Modifiers::COMMAND | Modifiers::ALT);
    let from = rect_of(&t.h, &node_id(&card)).center();
    let slid = slides_as_refused(&mut t.h, egui::PointerButton::Primary, from, |h| {
        let reply = host.version_reads.lock().unwrap().pop().expect("the versions are read");
        let versions = ["2026-11-06T15:05:00Z", "2026-11-05T15:05:00Z"].map(|date| version_row(date, None, (None, false), date)).into();
        reply.send(Ok(archforge_ui_egui::VersionsPage { versions, more: false })).unwrap();
        h.run_steps(3);
    });
    assert!(slid < 1.0, "the diagram slid by {slid} under the mouse");
    assert_eq!(covers(&t.h, row_of(&t.h, RENAME)), Vec::<&str>::new(), "the field shows once the button is up");
}

#[test]
fn a_step_refused_during_a_drag_opens_models_or_properties_once_the_button_is_up() {
    let mut wrong = Vec::new();
    for edit in ["a name in Models", "a new attribute in Properties"] {
        let mut t = typing("class");
        tap(&mut t.h, Key::Escape);
        let field = if edit.ends_with("Models") {
            press(&mut t.h, &super::actors::row(&t.element));
            tap(&mut t.h, Key::F2);
            retype(&mut t.h, " ");
            tap(&mut t.h, Key::Enter);
            press(&mut t.h, "workspace.explorers.models");
            "workspace.explorer.rename"
        } else {
            t.h.state_mut().state.show_panel(Panel::Properties);
            press(&mut t.h, &node_id(&t.node));
            press(&mut t.h, "workspace.properties.attributes.add");
            press(&mut t.h, "workspace.panels.properties");
            t.h.set_size(egui::vec2(800.0, 900.0));
            "workspace.properties.member.name"
        };
        t.h.run_steps(3);
        assert!(!has_id(&t.h, field), "{edit}: out of sight");
        let from = rect_of(&t.h, &node_id(&t.node)).center();
        let slid = slides_as_refused(&mut t.h, egui::PointerButton::Primary, from, older_version);
        if slid > 1.0 {
            wrong.push(format!("{edit}: the diagram slid by {slid} under the mouse"));
        }
        assert!(has_id(&t.h, field), "{edit}: shown once the button is up");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_field_with_no_room_beside_what_lies_over_the_canvas_shows_where_typing_goes() {
    let mut covered = Vec::new();
    for size in [egui::vec2(640.0, 400.0), egui::vec2(800.0, 600.0)] {
        for (what, field, zoom, text) in [
            ("note", NOTE, 1.0, "one more line\n".repeat(60)),
            ("note", NOTE, 3.0, " ".to_string()),
            ("actor", RENAME, 4.0, "Member of the reading club for the children of the northern district".to_string()),
        ] {
            let mut t = typing(what);
            t.h.state_mut().canvas.zoom = zoom;
            t.h.set_size(size);
            t.h.run_steps(3);
            retype(&mut t.h, &text);
            for by in [egui::Vec2::ZERO, egui::vec2(120.0, 90.0), egui::vec2(-120.0, -90.0)] {
                t.h.state_mut().canvas.pan += by;
                t.h.run_steps(2);
                picks_a_version(&mut t.h);
                let caret = t.h.output().platform_output.ime.as_ref().expect("the field has the keyboard").cursor_rect;
                assert!(row_of(&t.h, field).expand(3.0).contains_rect(caret), "{what}: {caret:?}");
                let still = covers(&t.h, caret);
                if !still.is_empty() {
                    covered.push(format!("{what} at {zoom} in {size:?}, moved by {by:?}: {still:?}"));
                }
                t.h.run_steps(5);
                assert!(painted_has(&t.h, EDIT_OPEN), "{what} at {zoom} in {size:?}, moved by {by:?}: said while the caret is in sight");
            }
        }
    }
    assert!(covered.is_empty(), "{covered:#?}");
}

#[test]
fn a_drag_ends_as_its_diagram_is_no_longer_drawn() {
    let mut left = Vec::new();
    for what in ["a figure", "a selection box", "the minimap"] {
        for away in ["a skill", "Effective contents", "another diagram"] {
            let mut t = typing("class");
            tap(&mut t.h, Key::Escape);
            let other = structure(&mut t.h, &t.package, "Other");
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

fn drawn_with_enter(h: &mut Window, cards: &[String]) -> bool {
    tap(h, Key::Escape);
    draws(h, cards);
    tap(h, Key::Enter);
    ends(h) == 0
}

#[test]
fn the_type_menu_goes_with_its_field() {
    let unpressed: [(&str, Way); 4] = [
        ("a skill's tab shown by an agent", |t| open(&mut t.h, &t.skill.clone())),
        ("a tab with Effective contents shown by an agent", |t| open(&mut t.h, &t.result.clone())),
        ("its class removed", |t| _ = run(&mut t.h, "element.remove", json!({ "ids": [t.element] }))),
        ("its card taken off the diagram", |t| _ = run(&mut t.h, "diagram.unplace", json!({ "nodes": [t.node] }))),
    ];
    let mut left = Vec::new();
    for (way, go) in WAYS.into_iter().chain(unpressed) {
        let mut t = typing("member");
        let cards = [("Book", 600, 200), ("Film", 300, 500), ("Guide", 600, 360)].map(|(name, x, y)| {
            let class = run(&mut t.h, "uml.class.add", json!({ "name": name, "package": t.package }));
            place(&mut t.h, &t.here, &class, x, y)
        });
        fill(&mut t.h, "member", true);
        press(&mut t.h, "workspace.canvas.member.type.menu");
        assert!(t.h.state().panels.menu.is_some(), "{way}: the menu is open");
        go(&mut t);
        t.h.run_steps(3);
        if fields(&t.h) || t.h.state().panels.menu.is_some() {
            left.push(format!("{way}: {:?}", t.h.state().panels.menu));
        }
        t.h.state_mut().services.projects = None;
        t.h.state_mut().state.show_explorer(Explorer::Models);
        open(&mut t.h, &t.here.clone());
        if !drawn_with_enter(&mut t.h, &cards) {
            left.push(format!("{way}: Enter does not finish a drawing"));
        }
    }
    assert!(left.is_empty(), "{left:#?}");
}

const ANOTHER: [&str; 2] = ["another version", "another branch"];
const RESTORED: &str = "a version restored";

fn held(what: &str, ending: &str) -> (Typing, std::sync::Arc<SavingHost>) {
    let mut t = typing(what);
    let host = hold(&mut t, what, ending);
    (t, host)
}

fn hold(t: &mut Typing, what: &str, ending: &str) -> std::sync::Arc<SavingHost> {
    tap(&mut t.h, Key::Escape);
    let host = std::sync::Arc::new(SavingHost::default());
    t.h.state_mut().services.projects = Some(host.clone());
    if ending == RESTORED {
        t.h.state_mut().restore_version("c1", "2026-11-06T15:05:00Z").unwrap();
        t.h.run_steps(3);
    } else {
        begin_hold(
            &mut t.h,
            match ending {
                "another version" => "a version not read",
                "another branch" => "a switch refused",
                same => same,
            },
        );
    }
    open_field(t, what);
    host
}

fn over(t: &mut Typing, host: &SavingHost, ending: &str, rows: std::sync::Arc<archforge_mof::rows::Rows>) {
    match ending {
        "another version" => answer_read(&mut t.h, host, Ok(rows)),
        "another branch" => other_branch(&mut t.h, host, rows),
        RESTORED => {
            answer_read(&mut t.h, host, Ok(rows));
            host.restores.lock().unwrap().remove(0).0.send(Ok(())).unwrap();
            t.h.steps(8);
        }
        same => end_hold(&mut t.h, host, same),
    }
    assert!(!t.h.state().is_held(), "{ending}");
}

#[test]
fn a_text_typed_while_the_project_is_held_is_taken_when_the_hold_is_over() {
    let mut lost = Vec::new();
    for (what, ending) in KINDS.into_iter().flat_map(|what| ENDS_AS_IT_WAS.into_iter().chain(ANOTHER).map(move |ending| (what, ending))) {
        for refused in [false, true] {
            for (entered, stays) in [(false, false), (true, false), (false, true)] {
                if stays && ending != "another version" {
                    continue;
                }
                let case = format!("{what}, {ending}, refused {refused}, entered {entered}, its diagram in sight {stays}");
                let (mut t, host) = held(what, ending);
                let (rows, was) = (rows_now(&t.h), text(&mut t, what));
                fill(&mut t.h, what, refused);
                if entered {
                    enter(&mut t.h, what);
                }
                if !stays {
                    press(&mut t.h, &format!("workspace.tabs.{}", t.skill));
                    t.h.run_steps(2);
                    let now = (fields(&t.h), notice(&t.h), text(&mut t, what));
                    if now != (false, None, was.clone()) {
                        lost.push(format!("{case}: out of sight and held, {now:?}"));
                    }
                }
                over(&mut t, &host, ending, rows);
                let why = notice(&t.h);
                let elsewhere = ending == "another branch";
                let said = why.as_ref().is_some_and(|why| painted(&t.h).contains(why) && why.contains("rating") == elsewhere);
                if said != if elsewhere { !refused || what == "member" } else { refused } || said != why.is_some() {
                    lost.push(format!("{case}: said {why:?}"));
                }
                if clear_to_leave(t.h.state_mut(), None).is_err() || fields(&t.h) {
                    lost.push(format!("{case}: still being typed"));
                }
                if ending == "another version" {
                    assert!(t.h.state_mut().back_to_current_work(), "{case}");
                    t.h.run_steps(3);
                }
                let now = text(&mut t, what);
                let taken = !refused && !elsewhere;
                if now != if taken { "rating" } else { was.as_str() } {
                    lost.push(format!("{case}: {now:?}"));
                } else if taken {
                    undo(&mut t.h);
                    assert_eq!(text(&mut t, what), was, "{case}: one undo step");
                }
            }
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn a_text_typed_for_what_another_branch_lacks_does_not_vanish_unsaid() {
    let mut lost = Vec::new();
    for what in KINDS {
        for gone in ["the element", "the diagram"] {
            for stays in [false, true] {
                let case = format!("{what}, {gone}, its diagram in sight {stays}");
                let (mut t, host) = held(what, "another branch");
                let mut there = archforge_ui_egui::testing::build_session(t.h.state(), &rows_now(&t.h)).unwrap();
                match (gone, what) {
                    ("the element", "note") => there.execute("diagram.unplace", &json!({ "nodes": [t.node] })),
                    ("the element", _) => there.execute("element.remove", &json!({ "ids": [t.element] })),
                    _ => there.execute("diagram.remove", &json!({ "diagram": t.here })),
                }
                .unwrap();
                let (tables, junctions) = archforge_notations::NOTATIONS.storage();
                let rows = archforge_mof::rows::snapshot(there.doc(), &tables, &junctions).unwrap();
                fill(&mut t.h, what, false);
                if !stays {
                    press(&mut t.h, &format!("workspace.tabs.{}", t.skill));
                }
                over(&mut t, &host, "another branch", std::sync::Arc::new(rows));
                if clear_to_leave(t.h.state_mut(), None).is_err() || fields(&t.h) {
                    lost.push(format!("{case}: still being typed"));
                }
                let why = notice(&t.h);
                let taken = gone == "the diagram" && what != "note" && text(&mut t, what) == "rating";
                if taken || !why.as_ref().is_some_and(|why| why.contains("rating") && painted(&t.h).contains(why)) {
                    lost.push(format!("{case}: taken {taken}, said {why:?}"));
                }
            }
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn a_text_typed_while_the_project_is_held_is_kept_as_the_project_is_left() {
    let mut lost = Vec::new();
    for what in KINDS {
        for refused in [false, true] {
            for stays in [false, true] {
                let case = format!("{what}, refused {refused}, its diagram in sight {stays}");
                let (mut t, host) = held(what, "a switch refused");
                let was = text(&mut t, what);
                fill(&mut t.h, what, refused);
                if !stays {
                    press(&mut t.h, &format!("workspace.tabs.{}", t.skill));
                }
                t.h.state_mut().go_home();
                t.h.run_steps(2);
                assert!(t.h.state().active.is_some(), "{case}: leaving waits for the hold");
                end_hold(&mut t.h, &host, "a switch refused");
                assert!(t.h.state().active.is_none(), "{case}: left");
                t.h.state_mut().activate(0);
                t.h.run_steps(3);
                let (now, why) = (text(&mut t, what), notice(&t.h));
                if fields(&t.h) || now != if refused { was.as_str() } else { "rating" } || why.is_some() != refused {
                    lost.push(format!("{case}: {now:?}, said {why:?}"));
                }
            }
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn a_reason_given_as_the_project_is_left_reads_once_it_shows_again() {
    let every: &[&str] = &["another version", "a version not read", "a switch refused", "another branch", RESTORED];
    let away: [(&str, Way, &[&str]); 4] = [
        ("Home", |t| press(&mut t.h, "workspace.header.home"), every),
        ("another project", |t| press(&mut t.h, "workspace.header.project.1"), every),
        ("a close given up", |t| press(&mut t.h, "workspace.header.project.0.close"), &every[..1]),
        ("a quit given up", |t| t.h.state_mut().request_quit(), &every[..1]),
    ];
    let mut lost = Vec::new();
    for (what, (way, leave, endings)) in KINDS.into_iter().flat_map(|what| away.into_iter().map(move |away| (what, away))) {
        for (ending, stays) in endings.iter().flat_map(|ending| [(*ending, true), (*ending, false)]) {
            let case = format!("{what}, {ending}, {way}, its diagram in sight {stays}");
            let mut t = typing(what);
            let library = archforge_ui_egui::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() };
            t.h.state_mut().open_project(library);
            t.h.state_mut().activate(0);
            t.h.run_steps(3);
            let host = hold(&mut t, what, ending);
            let (rows, was) = (rows_now(&t.h), text(&mut t, what));
            fill(&mut t.h, what, stays || !["another branch", RESTORED].contains(&ending));
            if !stays {
                press(&mut t.h, &format!("workspace.tabs.{}", t.skill));
            }
            leave(&mut t);
            t.h.run_steps(2);
            assert!(t.h.state().active == Some(0) && t.h.state().is_held(), "{case}: leaving waits for the hold");
            over(&mut t, &host, ending, rows);
            t.h.run_steps(3);
            t.h.state_mut().ask = None;
            t.h.run_steps(2);
            if t.h.state().active != Some(0) {
                press(&mut t.h, "workspace.header.project.0");
                t.h.run_steps(3);
            }
            assert!(t.h.state().active == Some(0) && t.h.state().viewing().is_none(), "{case}: back in current work");
            assert_eq!(text(&mut t, what), was, "{case}");
            if fields(&t.h) || !reads(&t.h) {
                lost.push(case);
            }
        }
    }
    assert!(lost.is_empty(), "nothing says why the text is gone: {lost:#?}");
}

#[test]
fn a_reason_said_on_a_version_goes_back_with_the_person_unless_it_was_put_away() {
    for what in KINDS {
        for put_away in [false, true] {
            let (mut t, host) = held(what, "another version");
            let rows = rows_now(&t.h);
            fill(&mut t.h, what, true);
            over(&mut t, &host, "another version", rows);
            assert!(reads(&t.h) && t.h.state().viewing().is_some(), "{what}: said on the version");
            if put_away {
                open(&mut t.h, &t.result.clone());
                assert_eq!(notice(&t.h), None, "{what}: another tab puts it away");
            }
            assert!(t.h.state_mut().back_to_current_work());
            t.h.run_steps(3);
            assert_eq!(reads(&t.h), !put_away, "{what}, put away {put_away}: {:?}", notice(&t.h));
        }
    }
}

fn reason(what: &str) -> String {
    let mut t = typing(what);
    fill(&mut t.h, what, true);
    press(&mut t.h, &format!("workspace.tabs.{}", t.skill));
    notice(&t.h).expect("refused")
}

#[test]
fn a_reason_is_read_beside_the_word_that_a_version_was_skipped() {
    let mut lost = Vec::new();
    let steps = |h: &mut Window| key(h, Key::ArrowLeft, Modifiers::COMMAND | Modifiers::ALT);
    for (what, home) in KINDS.into_iter().flat_map(|what| [false, true].map(|home| (what, home))) {
        let (why, case) = (reason(what), format!("{what}, Home clicked meanwhile {home}"));
        let mut t = typing(what);
        tap(&mut t.h, Key::Escape);
        let host = std::sync::Arc::new(SavingHost::default());
        t.h.state_mut().services.projects = Some(host.clone());
        t.h.run_steps(2);
        let rows = rows_now(&t.h);
        steps(&mut t.h);
        let reply = host.version_reads.lock().unwrap().pop().expect("the versions are read");
        let versions = ["2026-11-06T15:05:00Z", "2026-11-05T15:05:00Z"].map(|date| version_row(date, None, (None, false), date)).into();
        reply.send(Ok(archforge_ui_egui::VersionsPage { versions, more: false })).unwrap();
        t.h.run_steps(3);
        answer_read(&mut t.h, &host, Err(archforge_ui_egui::VersionReadError::Unavailable));
        steps(&mut t.h);
        t.h.run_steps(2);
        open_field(&mut t, what);
        fill(&mut t.h, what, true);
        if home {
            press(&mut t.h, "workspace.header.home");
        }
        answer_read(&mut t.h, &host, Ok(rows));
        t.h.run_steps(3);
        if home {
            press(&mut t.h, "workspace.header.project.0");
        } else {
            assert_eq!(t.h.state().viewing(), Some("2026-11-05T15:05:00Z"), "{case}: skipped to");
            let said = notice(&t.h).unwrap_or_default();
            let both = said.contains(&why) && said.contains("can't be shown. Skipped to");
            if !both || super::models::painted_whole(&t.h, &said).is_none() {
                lost.push(format!("{case}: the version says {said:?}, not {why:?}"));
            }
            assert!(t.h.state_mut().back_to_current_work(), "{case}");
        }
        t.h.run_steps(3);
        if notice(&t.h).as_ref() != Some(&why) || !reads(&t.h) {
            lost.push(format!("{case}: current work says {:?}, not {why:?}", notice(&t.h)));
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

const REPLACED: [&str; 2] = ["another branch", RESTORED];

fn held_beside_another_project(what: &str, ending: &str) -> (Typing, std::sync::Arc<SavingHost>) {
    let mut t = typing(what);
    let library = archforge_ui_egui::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() };
    t.h.state_mut().open_project(library);
    t.h.state_mut().activate(0);
    t.h.run_steps(3);
    let (package, here) = (t.package.clone(), t.here.clone());
    let another = structure(&mut t.h, &package, "Another");
    open(&mut t.h, &another);
    open(&mut t.h, &here);
    let host = hold(&mut t, what, ending);
    (t, host)
}

#[test]
fn a_text_typed_over_what_a_switch_or_a_restore_replaces_is_quoted_and_never_written() {
    let ways: [(&str, Way); 7] = [
        ("it stays in sight", |_| {}),
        ("Home", |t| press(&mut t.h, "workspace.header.home")),
        ("another project", |t| press(&mut t.h, "workspace.header.project.1")),
        ("another diagram", |t| {
            let known = [&t.here, &t.result, &t.skill].map(|tab| id(tab));
            let other = *t.h.state().canvas.tabs.iter().find(|tab| !known.contains(tab)).unwrap();
            press(&mut t.h, &format!("workspace.tabs.{other}"));
        }),
        WAYS[0],
        WAYS[1],
        WAYS[3],
    ];
    let mut wrong = Vec::new();
    for (what, (way, go)) in KINDS.into_iter().flat_map(|what| ways.map(|way| (what, way))) {
        for (ending, entered) in REPLACED.into_iter().flat_map(|ending| [false, true].map(|entered| (ending, entered))) {
            let case = format!("{what}, {way}, {ending}, entered {entered}");
            let (mut t, host) = held_beside_another_project(what, ending);
            let (rows, was) = (rows_now(&t.h), text(&mut t, what));
            fill(&mut t.h, what, false);
            if entered {
                enter(&mut t.h, what);
            }
            go(&mut t);
            t.h.run_steps(2);
            over(&mut t, &host, ending, rows);
            if t.h.state().active != Some(0) {
                press(&mut t.h, "workspace.header.project.0");
            }
            t.h.run_steps(3);
            let quoted = |h: &Window| reads(h) && notice(h).is_some_and(|why| why.contains("“rating”"));
            let first = (fields(&t.h), quoted(&t.h), text(&mut t, what) == was);
            home_and_back(&mut t.h);
            let again = (fields(&t.h), quoted(&t.h), text(&mut t, what) == was);
            enter(&mut t.h, what);
            t.h.run_steps(2);
            let after = (undo_label(&t.h), text(&mut t, what) == was);
            if (first, again) != ((false, true, true), (false, true, true)) || after != (None, true) {
                wrong.push(format!(
                    "{case}: open, quoted, as it was {first:?}, after Home and back {again:?}, after Enter {after:?}: {:?}",
                    notice(&t.h)
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_name_typed_in_models_as_a_switch_or_a_restore_ends_is_quoted_and_never_written() {
    for (ending, home) in REPLACED.into_iter().flat_map(|ending| [false, true].map(|home| (ending, home))) {
        let case = format!("{ending}, Home {home}");
        let (mut t, host) = held_beside_another_project("class", ending);
        tap(&mut t.h, Key::Escape);
        let (rows, was) = (rows_now(&t.h), text(&mut t, "class"));
        t.h.state_mut().state.show_explorer(Explorer::Models);
        press(&mut t.h, &super::actors::row(&t.element));
        tap(&mut t.h, Key::F2);
        assert!(has_id(&t.h, "workspace.explorer.rename"), "{case}: open");
        retype(&mut t.h, "rating");
        if home {
            press(&mut t.h, "workspace.header.home");
        }
        over(&mut t, &host, ending, rows);
        if home {
            press(&mut t.h, "workspace.header.project.0");
        }
        t.h.run_steps(3);
        tap(&mut t.h, Key::Enter);
        let quoted = reads(&t.h) && notice(&t.h).is_some_and(|why| why.contains("“rating”"));
        assert_eq!((has_id(&t.h, "workspace.explorer.rename"), quoted, text(&mut t, "class")), (false, true, was), "{case}");
    }
}

#[test]
fn keys_pressed_on_as_a_switch_ends_the_field_change_nothing() {
    for what in KINDS {
        let (mut t, host) = held(what, "another branch");
        let rows = rows_now(&t.h);
        fill(&mut t.h, what, false);
        over(&mut t, &host, "another branch", rows.clone());
        typed(&mut t.h, "n");
        for pressed in [Key::Backspace, Key::Delete, Key::ArrowLeft, Key::Enter] {
            tap(&mut t.h, pressed);
        }
        assert_eq!((fields(&t.h), rows_now(&t.h) == rows, undo_label(&t.h)), (false, true, None), "{what}");
    }
}

#[test]
fn a_drag_and_a_drawing_go_on_as_a_switch_ends() {
    let mut t = typing("class");
    let card = run(&mut t.h, "uml.class.add", json!({ "name": "Book", "package": t.package }));
    let card = place(&mut t.h, &t.here, &card, 600, 200);
    let host = hold(&mut t, "class", "another branch");
    tap(&mut t.h, Key::Escape);
    let rows = rows_now(&t.h);
    draws(&mut t.h, &[t.node.clone(), card.clone()]);
    over(&mut t, &host, "another branch", rows);
    assert_eq!(ends(&t.h), 2, "the line is still being drawn");

    let mut t = typing("class");
    let host = hold(&mut t, "class", "another branch");
    tap(&mut t.h, Key::Escape);
    let (rows, was) = (rows_now(&t.h), node_bounds(&t.h, &t.node));
    let from = rect_of(&t.h, &node_id(&t.node)).center();
    pointer(&mut t.h, from, None);
    pointer(&mut t.h, from, Some((egui::PointerButton::Primary, true)));
    pointer(&mut t.h, from + egui::vec2(60.0, 0.0), None);
    over(&mut t, &host, "another branch", rows);
    pointer(&mut t.h, from + egui::vec2(60.0, 0.0), Some((egui::PointerButton::Primary, false)));
    assert!((node_bounds(&t.h, &t.node).x - was.x - 60.0).abs() < 1.0, "the card stays under the mouse");
}

#[test]
fn a_refused_text_in_sight_keeps_its_reason_as_a_switch_or_a_restore_ends() {
    let mut wrong = Vec::new();
    for (what, ending) in KINDS.into_iter().flat_map(|what| REPLACED.map(|ending| (what, ending))) {
        let why = reason(what);
        for home in [false, true] {
            let (mut t, host) = held_beside_another_project(what, ending);
            let (rows, was) = (rows_now(&t.h), text(&mut t, what));
            fill(&mut t.h, what, true);
            if home {
                press(&mut t.h, "workspace.header.home");
            }
            over(&mut t, &host, ending, rows);
            if home {
                press(&mut t.h, "workspace.header.project.0");
            }
            t.h.run_steps(3);
            let said = notice(&t.h).unwrap_or_default();
            let quoted = said.contains("“rating: Currency”") == (what == "member");
            if !reads(&t.h) || !said.starts_with(&why) || !quoted || fields(&t.h) || text(&mut t, what) != was {
                wrong.push(format!("{what}, {ending}, Home {home}: open {}, said {said:?}, not {why:?}", fields(&t.h)));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_field_in_sight_stays_open_only_over_the_document_it_was_opened_on() {
    let mut wrong = Vec::new();
    for (what, ending) in KINDS.into_iter().flat_map(|what| ENDS_AS_IT_WAS.into_iter().chain(REPLACED).map(move |ending| (what, ending))) {
        for typed in [false, true] {
            let (mut t, host) = held(what, ending);
            let (rows, was) = (rows_now(&t.h), text(&mut t, what));
            if typed {
                fill(&mut t.h, what, false);
            }
            over(&mut t, &host, ending, rows);
            let (open, said) = (fields(&t.h), notice(&t.h));
            if open {
                enter(&mut t.h, what);
                t.h.run_steps(2);
            }
            let (same, now) = (!REPLACED.contains(&ending), text(&mut t, what));
            if open != same || said.is_some() != (typed && !same) || now != if typed && same { "rating" } else { was.as_str() } {
                wrong.push(format!("{what}, {ending}, typed {typed}: open {open}, said {said:?}, {now:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_text_typed_in_a_hold_that_only_closing_ends_is_dropped_with_a_word() {
    let mut lost = Vec::new();
    for what in KINDS {
        for before in [true, false] {
            let case = format!("{what}, out of sight before the answer {before}");
            let (mut t, host) = held(what, "another branch");
            let (rows, was) = (rows_now(&t.h), text(&mut t, what));
            fill(&mut t.h, what, false);
            if before {
                press(&mut t.h, &format!("workspace.tabs.{}", t.skill));
            }
            let ends = host.switches.lock().unwrap().remove(0);
            ends.check.send(Ok(rows)).unwrap();
            t.h.steps(4);
            drop(ends);
            t.h.steps(4);
            assert!(t.h.state().is_held(), "{case}");
            if !before {
                press(&mut t.h, &format!("workspace.tabs.{}", t.skill));
            }
            t.h.run_steps(3);
            let why = notice(&t.h);
            if fields(&t.h) || text(&mut t, what) != was || !why.as_ref().is_some_and(|why| painted(&t.h).contains(why)) {
                lost.push(format!("{case}: said {why:?}"));
            }
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn a_text_that_waits_for_the_hold_is_no_edit_to_finish() {
    for what in KINDS {
        let (mut t, _host) = held(what, "a switch refused");
        fill(&mut t.h, what, false);
        open(&mut t.h, &t.result.clone());
        for effective in [false, true] {
            press(&mut t.h, "workspace.canvas.effective.toggle");
            t.h.run_steps(3);
            let said = painted(&t.h).iter().any(|words| words == "Finish or cancel your edit first.");
            assert!(!fields(&t.h) && !said && t.h.state().canvas.inspecting_effective() == effective, "{what}, {effective}: {:?}", notice(&t.h));
        }
    }
}

#[test]
fn a_text_typed_on_what_an_agent_takes_away_is_taken() {
    let mut lost = Vec::new();
    for what in ["actor", "class", "member"] {
        for (gone, alone) in [("its diagram", false), ("its diagram", true), ("its figure", false)] {
            for (refused, entered) in [(false, false), (true, false), (true, true)] {
                let case = format!("{what}, {gone}, the only tab {alone}, refused {refused}, entered {entered}");
                let mut t = typing(what);
                if alone {
                    close_others(&mut t);
                    t.h.run();
                }
                let was = text(&mut t, what);
                fill(&mut t.h, what, refused);
                if entered {
                    enter(&mut t.h, what);
                }
                if gone == "its diagram" {
                    run(&mut t.h, "diagram.remove", json!({ "diagram": t.here }));
                } else {
                    run(&mut t.h, "diagram.unplace", json!({ "nodes": [t.node] }));
                }
                t.h.run_steps(3);
                let (now, why) = (text(&mut t, what), notice(&t.h));
                if fields(&t.h) || now != if refused { was.as_str() } else { "rating" } {
                    lost.push(format!("{case}: {now:?}"));
                }
                if why.is_some() != refused || why.as_ref().is_some_and(|why| !painted(&t.h).contains(why)) {
                    lost.push(format!("{case}: said {why:?}"));
                }
                if clear_to_leave(t.h.state_mut(), None).is_err() {
                    lost.push(format!("{case}: still being typed"));
                }
                if now == "rating" {
                    undo(&mut t.h);
                    assert_eq!(text(&mut t, what), was, "{case}: one undo step");
                }
            }
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn a_text_typed_for_an_element_an_agent_removes_goes_with_it() {
    for what in KINDS {
        let mut t = typing(what);
        fill(&mut t.h, what, false);
        if what == "note" {
            run(&mut t.h, "diagram.unplace", json!({ "nodes": [t.node] }));
        } else {
            run(&mut t.h, "element.remove", json!({ "ids": [t.element] }));
        }
        t.h.run_steps(3);
        assert_eq!((fields(&t.h), notice(&t.h), clear_to_leave(t.h.state_mut(), None)), (false, None, Ok(())), "{what}");
    }
}

fn reads(h: &Window) -> bool {
    notice(h).is_some_and(|why| has_id(h, "workspace.canvas.notice") && painted(h).contains(&why))
}

#[test]
fn a_double_click_on_what_shows_next_leaves_the_reason() {
    let mut lost = Vec::new();
    for what in KINDS {
        for way in ["a skill's tab", "a tab with Effective contents", "another diagram's tab", "a row of Diagrams"] {
            let mut t = typing(what);
            tap(&mut t.h, Key::Escape);
            let (package, here) = (t.package.clone(), t.here.clone());
            let other = structure(&mut t.h, &package, "Another");
            let to = match way {
                "a skill's tab" => format!("workspace.tabs.{}", t.skill),
                "a tab with Effective contents" => format!("workspace.tabs.{}", t.result),
                "another diagram's tab" => {
                    open(&mut t.h, &other);
                    open(&mut t.h, &here);
                    format!("workspace.tabs.{other}")
                }
                _ => {
                    t.h.state_mut().state.show_explorer(Explorer::Diagrams);
                    t.h.run_steps(2);
                    format!("workspace.diagrams.row.{other}")
                }
            };
            open_field(&mut t, what);
            fill(&mut t.h, what, true);
            let at = rect_of(&t.h, &to).center();
            double_click(&mut t.h, at);
            t.h.run_steps(3);
            assert!(!fields(&t.h) && t.h.state().canvas.active != Some(id(&here)), "{what}, {way}: ended");
            if !reads(&t.h) {
                lost.push(format!("{what}, {way}"));
            }
            open(&mut t.h, &here);
            assert_eq!(notice(&t.h), None, "{what}, {way}: a third tab clears it");
        }
    }
    assert!(lost.is_empty(), "nothing says why the text is gone: {lost:#?}");
}

#[test]
fn an_old_reason_goes_as_the_next_text_is_typed() {
    let mut stay = Vec::new();
    for what in KINDS {
        for leaving in [false, true] {
            let mut t = typing(what);
            fill(&mut t.h, what, true);
            home_and_back(&mut t.h);
            assert!(reads(&t.h) && !fields(&t.h), "{what}: the reason shows on the way back");
            open_field(&mut t, what);
            fill(&mut t.h, what, false);
            if !leaving {
                enter(&mut t.h, what);
            }
            home_and_back(&mut t.h);
            assert_eq!(text(&mut t, what), "rating", "{what}, typed on the way out: {leaving}");
            if let Some(why) = notice(&t.h) {
                stay.push(format!("{what}, typed on the way out: {leaving}: {why}"));
            }
        }
    }
    assert!(stay.is_empty(), "{stay:#?}");
}

#[test]
fn an_old_reason_goes_as_a_name_is_typed_in_models_or_in_properties() {
    let mut stay = Vec::new();
    for (by, opens) in [
        ("F2 in Models", (|h, _| tap(h, Key::F2)) as fn(&mut Window, &str)),
        ("a click on its row", |h, row| press(h, row)),
        ("the menu of its row", |h, row| {
            let at = rect_of(h, row).center();
            right_click(h, at);
            press(h, "workspace.explorer.contextMenu.rename");
        }),
        ("Name in Properties", |h, _| press(h, "workspace.properties.name")),
    ] {
        let mut t = typing("actor");
        fill(&mut t.h, "actor", true);
        let other = structure(&mut t.h, &t.package, "Another");
        open(&mut t.h, &other);
        let row = super::actors::row(&t.element);
        press(&mut t.h, &row);
        t.h.state_mut().state.show_panel(Panel::Properties);
        t.h.run_steps(30);
        assert!(reads(&t.h) && !fields(&t.h), "{by}: the reason shows");
        opens(&mut t.h, &row);
        t.h.run_steps(2);
        retype(&mut t.h, "Reader");
        tap(&mut t.h, Key::Enter);
        t.h.run_steps(3);
        assert_eq!(text(&mut t, "actor"), "Reader", "{by}");
        if let Some(why) = notice(&t.h) {
            stay.push(format!("{by}: {why}"));
        }
    }
    assert!(stay.is_empty(), "{stay:#?}");
}

#[test]
fn an_old_reason_goes_as_a_generalization_set_is_named() {
    let (mut h, _) = related_sample_in(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let (kinds, _) = archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::put_payment_kinds).unwrap();
    let set = run(&mut h, "uml.generalization-set.add", json!({ "generalizations": kinds, "name": "method" }));
    h.state_mut().session.as_mut().unwrap().execute("view.select", &json!({ "ids": [set] })).unwrap();
    h.state_mut().state.show_panel(Panel::Properties);
    h.state_mut().canvas.notice = Some("A name can't be empty.".into());
    h.run_steps(3);
    press(&mut h, "workspace.properties.name");
    assert!(reads(&h), "a click types nothing yet");
    typed(&mut h, "s");
    assert_eq!(notice(&h), None);
}

const EDIT_OPEN: &str = "Finish or cancel your edit first.";
const NAME: &str = "workspace.properties.name";
const NEW_ATTRIBUTE: &str = "workspace.properties.member.name";
const EDITS: [(&str, &str); 7] = [
    ("actor", RENAME),
    ("class", RENAME),
    ("note", NOTE),
    ("member", MEMBER),
    ("a name in Models", "workspace.explorer.rename"),
    ("a name in Properties", NAME),
    ("a new attribute in Properties", NEW_ATTRIBUTE),
];

fn editing(what: &str) -> Typing {
    if KINDS.contains(&what) {
        return refused(what);
    }
    let mut t = typing("class");
    tap(&mut t.h, Key::Escape);
    t.h.state_mut().state.show_panel(Panel::Properties);
    press(&mut t.h, &super::actors::row(&t.element));
    match what {
        "a name in Models" => tap(&mut t.h, Key::F2),
        "a name in Properties" => press(&mut t.h, NAME),
        _ => press(&mut t.h, "workspace.properties.attributes.add"),
    }
    if what == "a name in Properties" {
        retype(&mut t.h, "rat");
    } else {
        retype(&mut t.h, " ");
        tap(&mut t.h, Key::Enter);
    }
    t
}

type Ends = fn(&mut Window, &str);

const ENDS: [(&str, Ends); 2] = [
    ("Escape", |h, _| tap(h, Key::Escape)),
    ("a text that fits", |h, what| {
        if what == "a new attribute in Properties" {
            press(h, NEW_ATTRIBUTE);
        }
        retype(h, if what == "member" { "Loan" } else { "rating" });
        match what {
            "a new attribute in Properties" => press(h, "workspace.properties.member.apply"),
            _ => enter(h, what),
        }
        if what == "member" {
            enter(h, what);
        }
    }),
];

const PAGES: [(&str, Way); 4] = [
    ("the diagram", |_| {}),
    ("a skill", |t| open(&mut t.h, &t.skill.clone())),
    ("a version's details", |t| details(&mut t.h)),
    ("Compare", |t| {
        details(&mut t.h);
        archforge_ui_egui::testing::compare_from_menu(t.h.state_mut());
        t.h.run_steps(2);
        assert!(archforge_ui_egui::testing::compare_open(t.h.state()));
    }),
];

fn refuses_a_step(t: &mut Typing, case: &str) {
    older_version(&mut t.h);
    t.h.run_steps(30);
    assert!(painted_has(&t.h, EDIT_OPEN) && clear_to_leave(t.h.state_mut(), None).is_err(), "{case}: said while the edit is open");
}

fn still_said(t: &mut Typing) -> Option<&'static str> {
    if painted_has(&t.h, EDIT_OPEN) {
        return Some("stays");
    }
    home_and_back(&mut t.h);
    if painted_has(&t.h, EDIT_OPEN) {
        return Some("comes back after Home");
    }
    t.h.state_mut().services.projects = None;
    t.h.state_mut().versions = Default::default();
    open(&mut t.h, &t.here.clone());
    let at = rect_of(&t.h, &node_id(&t.node)).center();
    click(&mut t.h, at);
    tap(&mut t.h, Key::F2);
    t.h.run_steps(3);
    painted_has(&t.h, EDIT_OPEN).then_some("comes back with the next edit")
}

#[test]
fn the_message_that_an_edit_is_open_ends_with_the_edit() {
    let mut stays = Vec::new();
    for (what, field) in EDITS {
        for (page, goes) in PAGES.into_iter().filter(|(page, _)| *page == "the diagram" || !KINDS.contains(&what)) {
            for (how, ends) in ENDS {
                let case = format!("{what}, over {page}, {how}");
                let mut t = editing(what);
                goes(&mut t);
                refuses_a_step(&mut t, &case);
                assert!(has_id(&t.h, field), "{case}: in sight");
                ends(&mut t.h, what);
                assert_eq!(clear_to_leave(t.h.state_mut(), None), Ok(()), "{case}: ended");
                stays.extend(still_said(&mut t).map(|how| format!("{case}: {how}")));
            }
        }
    }
    for what in KINDS {
        for (way, leaves) in WAYS {
            let mut t = editing(what);
            refuses_a_step(&mut t, what);
            leaves(&mut t);
            t.h.run_steps(3);
            assert!(!fields(&t.h) && notice(&t.h).is_some(), "{what}, {way}: a reason why the text is gone");
            stays.extend(still_said(&mut t).map(|how| format!("{what}, {way}: {how}")));
        }
    }
    assert!(stays.is_empty(), "{stays:#?}");
}

#[test]
fn the_message_that_an_edit_is_open_goes_in_the_frame_the_edit_ends() {
    let mut late = Vec::new();
    for (what, field) in EDITS.into_iter().chain([("Settings", "settings.close")]) {
        let mut t = if what == "Settings" { typing("class") } else { editing(what) };
        if what == "Settings" {
            tap(&mut t.h, Key::Escape);
            key(&mut t.h, Key::Comma, Modifiers::COMMAND);
        }
        refuses_a_step(&mut t, what);
        t.h.key_down(Key::Escape);
        t.h.step();
        assert_eq!(clear_to_leave(t.h.state_mut(), None), Ok(()), "{what}: ended");
        let drawn_before_it = !field.starts_with("workspace.properties.") && !field.starts_with("settings.");
        if notice(&t.h).is_some() || (drawn_before_it && painted_has(&t.h, EDIT_OPEN)) {
            late.push(format!("{what}: the frame of the key"));
        }
        t.h.step();
        if painted_has(&t.h, EDIT_OPEN) {
            late.push(format!("{what}: the next frame"));
        }
    }
    assert!(late.is_empty(), "{late:#?}");
}

#[test]
fn the_message_that_an_edit_is_open_ends_with_a_drag_a_drawing_or_a_dialog() {
    let mut stays = Vec::new();
    for drags in ["a card", "a selection box", "the minimap", "a row of Models"] {
        for ends in ["let go", "Escape"] {
            let mut t = typing("class");
            tap(&mut t.h, Key::Escape);
            let from = match drags {
                "a card" => rect_of(&t.h, &node_id(&t.node)).center(),
                "a selection box" => empty(&t.h),
                "the minimap" => rect_of(&t.h, "workspace.minimap.view").center(),
                _ => rect_of(&t.h, &super::actors::row(&t.element)).center(),
            };
            let to = from + egui::vec2(24.0, 0.0);
            pointer(&mut t.h, from, None);
            pointer(&mut t.h, from, Some((egui::PointerButton::Primary, true)));
            pointer(&mut t.h, from + egui::vec2(12.0, 0.0), None);
            pointer(&mut t.h, to, None);
            refuses_a_step(&mut t, drags);
            if ends == "Escape" {
                tap(&mut t.h, Key::Escape);
            }
            pointer(&mut t.h, to, Some((egui::PointerButton::Primary, false)));
            assert_eq!(clear_to_leave(t.h.state_mut(), None), Ok(()), "{drags}, {ends}: ended");
            stays.extend(still_said(&mut t).map(|how| format!("{drags}, {ends}: {how}")));
        }
    }
    for ends in [Key::Escape, Key::Enter] {
        let (mut h, ..) = super::actor_figures::drawing(3);
        older_version(&mut h);
        h.run_steps(30);
        assert!(painted_has(&h, EDIT_OPEN), "a drawing");
        tap(&mut h, ends);
        assert_eq!(super::actor_figures::ends(&h), 0, "{ends:?} ends the drawing");
        stays.extend(painted_has(&h, EDIT_OPEN).then(|| format!("a drawing, {ends:?}")));
    }
    let mut t = typing("class");
    tap(&mut t.h, Key::Escape);
    key(&mut t.h, Key::Comma, Modifiers::COMMAND);
    refuses_a_step(&mut t, "Settings");
    tap(&mut t.h, Key::Escape);
    assert!(t.h.state().settings.is_none(), "Escape closes Settings");
    stays.extend(still_said(&mut t).map(|how| format!("Settings: {how}")));
    assert!(stays.is_empty(), "{stays:#?}");
}

fn open_edits(h: &Window) -> String {
    let (canvas, uml) = (&h.state().canvas, uml_of(h.state()));
    let typed = (&canvas.rename, &canvas.note_edit, &uml.inline, &h.state().explorer.rename);
    format!("{typed:?}")
}

fn minimap_to(h: &mut Window, corner: egui::Align2) {
    let (view, map) = (rect_of(h, "workspace.minimap.view").center(), rect_of(h, "workspace.minimap"));
    drag(h, view, corner.pos_in_rect(&map));
}

const HIDES: [(&str, &[&str], Way); 11] = [
    ("the diagram scrolled down", &KINDS, |t| super::actor_figures::wheel(&mut t.h, egui::vec2(0.0, 5000.0))),
    ("the diagram scrolled aside", &KINDS, |t| super::actor_figures::wheel(&mut t.h, egui::vec2(-5000.0, 0.0))),
    ("the diagram zoomed", &KINDS, |t| {
        let far = rect_of(&t.h, "workspace.canvas").left_bottom() + egui::vec2(20.0, -20.0);
        t.h.event(egui::Event::PointerMoved(far));
        for _ in 0..12 {
            t.h.event(egui::Event::Zoom(1.25));
            t.h.run_steps(2);
        }
    }),
    ("the diagram moved with the minimap", &KINDS, |t| {
        t.h.state_mut().canvas.zoom = 3.0;
        t.h.run_steps(2);
        minimap_to(&mut t.h, egui::Align2::RIGHT_BOTTOM);
    }),
    ("the diagram dragged with the middle button", &KINDS, |t| {
        for _ in 0..3 {
            let canvas = rect_of(&t.h, "workspace.canvas");
            let from = canvas.center_top() + egui::vec2(0.0, 80.0);
            pointer(&mut t.h, from, None);
            pointer(&mut t.h, from, Some((egui::PointerButton::Middle, true)));
            pointer(&mut t.h, from + egui::vec2(0.0, 400.0), None);
            pointer(&mut t.h, from + egui::vec2(0.0, 400.0), Some((egui::PointerButton::Middle, false)));
        }
    }),
    ("a narrow window", &["note", "member"], |t| {
        let field = open_canvas_field(&t.h);
        let canvas = rect_of(&t.h, "workspace.canvas");
        let right = canvas.right() - row_of(&t.h, field).width() / 2.0 - 4.0;
        puts(&mut t.h, field, egui::pos2(right, canvas.center().y));
        assert!(painted_has(&t.h, EDIT_OPEN), "said while it is in sight");
        t.h.set_size(egui::vec2(700.0, 900.0));
    }),
    ("Models folded", &["a name in Models"], |t| press(&mut t.h, "workspace.explorers.models")),
    ("Diagrams in place of Models", &["a name in Models"], |t| press(&mut t.h, "workspace.explorers.diagrams")),
    ("Versions in place of Models", &["a name in Models"], |t| press(&mut t.h, "workspace.explorers.source-control")),
    ("Models scrolled", &["a name in Models"], |t| {
        for n in 0..60 {
            run(&mut t.h, "uml.class.add", json!({ "package": t.package, "name": format!("Zone {n:02}") }));
        }
        refuses_a_step(t, "Models scrolled");
        t.h.run_steps(3);
        let over = rect_of(&t.h, "workspace.explorer.filter").center() + egui::vec2(0.0, 300.0);
        super::actor_figures::wheel_at(&mut t.h, over, egui::vec2(0.0, -1900.0));
    }),
    ("no room for Models", &["a name in Models"], |t| _ = t.h.set_size(egui::vec2(640.0, 900.0))),
];

fn open_canvas_field(h: &Window) -> &'static str {
    [RENAME, NOTE, MEMBER].into_iter().find(|field| has_id(h, field)).expect("a field on the diagram")
}

#[test]
fn the_message_that_an_edit_is_open_goes_as_its_field_goes_out_of_sight() {
    let mut wrong = Vec::new();
    for (how, whats, hides) in HIDES {
        for what in whats {
            let (case, field) = (format!("{what}, {how}"), EDITS.iter().find(|(edit, _)| edit == what).unwrap().1);
            let mut t = editing(what);
            let size = t.h.ctx.content_rect().size();
            refuses_a_step(&mut t, &case);
            t.h.run_steps(3);
            assert!(has_id(&t.h, field), "{case}: in sight");
            let was = open_edits(&t.h);
            hides(&mut t);
            t.h.run_steps(3);
            assert!(!has_id(&t.h, field), "{case}: out of sight");
            if painted_has(&t.h, EDIT_OPEN) {
                wrong.push(format!("{case}: stays"));
            }
            if open_edits(&t.h) != was {
                wrong.push(format!("{case}: the edit changed"));
            }
            t.h.set_size(size);
            t.h.run_steps(3);
            archforge_ui_egui::testing::view_version(t.h.state_mut(), "c1".into(), "yesterday".into());
            let frames = std::array::from_fn::<bool, 12, _>(|_| {
                t.h.step();
                painted_has(&t.h, EDIT_OPEN)
            });
            if frames.contains(&false) || !has_id(&t.h, field) {
                wrong.push(format!("{case}: not said in every frame until its field shows, {frames:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_message_that_an_edit_is_open_goes_as_what_lies_over_the_canvas_hides_its_field_whole() {
    let (mut wrong, mut hidden, mut in_part) = (Vec::new(), 0, 0);
    for (what, field) in FIELDS {
        for zoom in [1.0, 0.4] {
            let mut h = refused(what).h;
            h.state_mut().canvas.zoom = zoom;
            h.run_steps(2);
            picks_a_version(&mut h);
            for (over, at) in lies_on_the_canvas(&h).into_iter().filter(|(over, _)| *over != "the message") {
                for to in [at.center(), at.center_top(), at.left_center()] {
                    picks_a_version(&mut h);
                    puts(&mut h, field, to);
                    let mut parts = [field, "workspace.canvas.member.type"].into_iter().filter(|part| has_id(&h, part));
                    let covered = parts.all(|part| at.contains_rect(rect_of(&h, part)));
                    if covered == painted_has(&h, EDIT_OPEN) {
                        wrong.push(format!("{what} at {zoom}, behind {over} at {to:?}: hidden {covered}"));
                    }
                    (hidden, in_part) = (hidden + usize::from(covered), in_part + usize::from(!covered));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(hidden > 5 && in_part > 5, "{hidden} hidden, {in_part} in part");
}

#[test]
fn a_long_note_keeps_the_message_that_an_edit_is_open_while_its_last_lines_are_in_sight() {
    let mut t = typing("note");
    retype(&mut t.h, &"one more line\n".repeat(20));
    refuses_a_step(&mut t, "a long note");
    t.h.run_steps(3);
    assert!(has_id(&t.h, NOTE), "the note's card is in sight");
    let text = t.h.ctx.read_response(archforge_ui_egui::widgets::egui_id(NOTE)).unwrap().rect;
    let canvas = rect_of(&t.h, "workspace.canvas");
    for (last_lines, said) in [(60.0, true), (-10.0, false)] {
        t.h.state_mut().canvas.pan.y += canvas.top() + last_lines - text.bottom();
        t.h.run_steps(3);
        assert!(!has_id(&t.h, NOTE) || !rect_of(&t.h, NOTE).intersects(canvas), "the note's card is out of sight");
        assert_eq!(painted_has(&t.h, EDIT_OPEN), said, "{last_lines} below the edge");
        t.h.state_mut().canvas.pan.y -= canvas.top() + last_lines - text.bottom();
    }
}

#[test]
fn a_drawing_keeps_the_message_that_an_edit_is_open_while_an_editor_is_hidden() {
    let (mut h, made, _) = super::actor_figures::drawing(0);
    tap(&mut h, Key::Escape);
    press(&mut h, &super::actors::row(&made["Loan"]));
    h.state_mut().state.show_panel(Panel::Properties);
    h.run_steps(3);
    press(&mut h, "workspace.properties.attributes.add");
    retype(&mut h, "rating");
    press(&mut h, "workspace.panels.properties");
    let cards = read_cards(&mut h);
    draws(&mut h, &cards);
    older_version(&mut h);
    h.run_steps(30);
    if !h.state().state.panel_collapsed {
        press(&mut h, "workspace.panels.properties");
    }
    h.run_steps(3);
    assert!(ends(&h) == cards.len() && uml_of(h.state()).member.is_some(), "a drawing, and an attribute out of sight");
    assert!(painted_has(&h, EDIT_OPEN), "said while the drawing lasts");
    tap(&mut h, Key::Escape);
    h.run_steps(3);
    assert!(ends(&h) == 0 && uml_of(h.state()).member.is_some() && !has_id(&h, NEW_ATTRIBUTE), "the attribute is open and out of sight");
    assert!(!painted_has(&h, EDIT_OPEN), "nothing in sight is meant");
}

fn read_cards(h: &mut Window) -> Vec<String> {
    let here = h.state().canvas.active.unwrap().to_string();
    read(h, &here).iter().take(2).map(|n| n["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn another_reason_a_step_is_refused_for_is_read_after_the_edit_ended() {
    for (what, _) in EDITS {
        for said in ["Wait for the change under way to finish.", "An earlier version is read only."] {
            let mut t = editing(what);
            refuses_a_step(&mut t, what);
            t.h.state_mut().canvas.say_refused_step(Some(said.to_string()));
            tap(&mut t.h, Key::Escape);
            t.h.run_steps(3);
            assert_eq!(clear_to_leave(t.h.state_mut(), None), Ok(()), "{what}: ended");
            assert!(painted_has(&t.h, said), "{what}: {said}");
        }
    }
}

fn home_and_back(h: &mut Window) {
    h.state_mut().go_home();
    h.run_steps(2);
    h.state_mut().activate(0);
    h.run_steps(3);
}

fn under(h: &Window, why: &str) -> Vec<String> {
    fn texts(s: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match s {
            egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.visual_bounding_rect())),
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    let area = super::models::painted_whole(h, why).expect("the reason reads whole");
    let mut through = Vec::new();
    for c in &h.output().shapes {
        if let egui::Shape::Rect(r) = &c.shape
            && r.fill.is_opaque()
            && c.clip_rect.intersect(r.rect).contains_rect(area)
        {
            through.clear();
        }
        let mut said = Vec::new();
        texts(&c.shape, &mut said);
        through.extend(said.into_iter().filter(|(words, at)| words != why && at.intersect(c.clip_rect).intersects(area)).map(|(words, _)| words));
    }
    through
}

#[test]
fn nothing_shows_through_the_reason_on_a_diagram_or_its_effective_contents() {
    for (theme, width) in [ThemeKind::Light, ThemeKind::Dark].into_iter().flat_map(|theme| [1440.0, 1100.0].map(|width| (theme, width))) {
        for effective in [true, false] {
            let mut t = typing("actor");
            t.h.state_mut().state.theme = theme;
            t.h.set_size(egui::vec2(width, 900.0));
            super::actors::added(&mut t.h, &t.package, "Guest");
            let other = structure(&mut t.h, &t.package, "Another");
            let under_it = note(&mut t.h, &other, (300, 200));
            retype(&mut t.h, "Guest");
            open(&mut t.h, if effective { &t.result } else { &other });
            let why = notice(&t.h).expect("refused");
            if !effective {
                let by = rect_of(&t.h, "workspace.canvas.notice").min - rect_of(&t.h, &node_id(&under_it)).min;
                super::actor_figures::wheel(&mut t.h, by - egui::vec2(12.0, 12.0));
            }
            assert_eq!(under(&t.h, &why), Vec::<String>::new(), "{theme:?}, {width}, effective {effective}: {why}");
        }
    }
}
