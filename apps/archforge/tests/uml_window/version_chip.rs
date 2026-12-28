//! Leaving current work for a version over UML's model: a notice sits below the path bar, and what
//! Properties holds (an association's ends, a refused role or description) stops the leaving, or goes
//! as Cancel when the selection moves on, before a replacement.

use super::*;

/// Runs `test` on an open project, once in each appearance.
fn in_both(test: impl Fn(Harness<'static, Shell>, std::sync::Arc<SavingHost>)) {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        host.version_reads.lock().unwrap().clear();
        test(h, host);
    }
}

/// Over a diagram the words stay below its path bar.
#[test]
fn a_notice_sits_below_the_path_bar() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _) = nested_orders(theme);
        h.state_mut().canvas.notice = Some("Refused".into());
        h.run();
        let words = text_boxes(&h).into_iter().find(|(t, _)| t == "Refused").map(|(_, r)| r).unwrap();
        assert!(words.top() >= rect_of(&h, "workspace.canvas.path").bottom(), "{words:?}");
    }
}

const ID: archforge_mof::Uuid = archforge_mof::Uuid([7; 16]);

/// An association's ends stop leaving only while holding something not yet written: the panel
/// fills them in for any association, and an open fold holds nothing.
#[test]
fn an_end_typed_on_the_selected_association_stops_leaving() {
    use archforge_ui_egui::hold::HoldRefused::Editing;
    use uml_relate::{EndModifiers, EndsEdit};
    /// An end's modifiers as a plain end has them.
    fn modifiers() -> EndModifiers {
        EndModifiers {
            is_static: false,
            default: String::new(),
            derived: false,
            read_only: false,
            ordered: false,
            unique: true,
            subsets: vec![],
            redefines: vec![],
        }
    }
    /// The ends as the panel fills them in with nothing typed.
    fn untouched() -> EndsEdit {
        let (none, written) = ([String::new(), String::new()], ["1".to_string(), "*".to_string()]);
        EndsEdit {
            association: ID,
            role: none.clone(),
            multiplicity: written.clone(),
            written_role: none,
            written,
            refused: [None, None],
            role_tried: [None, None],
            modifiers: [modifiers(), modifiers()],
            written_modifiers: [modifiers(), modifiers()],
            modifier_refused: [None, None],
            modifiers_open: [false, false],
            modifiers_last: None,
        }
    }
    type Change = fn(&mut EndsEdit);
    let typed: [(&str, Change); 3] = [
        ("role", |e| e.role[0] = "x".into()),
        ("multiplicity", |e| e.multiplicity[1] = "2..3".into()),
        ("modifiers", |e| e.modifiers[1].derived = true),
    ];
    in_both(|mut h, _| {
        let s = h.state_mut();
        uml_of_mut(s).ends = Some(untouched());
        assert!(archforge_ui_egui::testing::clear_to_leave(s, None).is_ok(), "the panel filled them in and nothing was typed");
        uml_of_mut(s).ends.as_mut().unwrap().modifiers_open = [true, true];
        assert!(archforge_ui_egui::testing::clear_to_leave(s, None).is_ok(), "an open fold holds nothing");
        for (what, change) in typed {
            uml_of_mut(s).ends = Some(untouched());
            change(uml_of_mut(s).ends.as_mut().unwrap());
            assert_eq!(archforge_ui_egui::testing::clear_to_leave(s, None).err(), Some(Editing), "{what}");
        }
    });
}

/// A click off an association ends its draft: what reads is written though its field never saw the
/// click, the rest goes as Cancel, and a replacement without the association has nothing to lose.
#[test]
fn a_moved_selection_ends_an_associations_draft_before_a_replacement() {
    in_both(|mut h, _| {
        let earlier = rows_now(&h);
        archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::open_sample).unwrap();
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        let away = rect_of(&h, "workspace.canvas").left_top() + egui::vec2(30.0, 30.0);
        for (field, typed) in [("role", "payer"), ("multiplicity", "2..5")] {
            select_named(&mut h, archforge_uml::ASSOCIATION, "paid by");
            let before = revision(&h);
            retype(&mut h, &format!("workspace.properties.end.1.{field}"), typed);
            assert_eq!(revision(&h), before, "{field}: still selected, it is only typed");
            uml_of_mut(h.state_mut()).ends.as_mut().unwrap().modifiers[1].derived = true;
            click(&mut h, away);
            assert!(uml_of(h.state()).ends.is_none(), "{field}");
        }
        let paid = select_named(&mut h, archforge_uml::ASSOCIATION, "paid by");
        let st = h.state().session.as_ref().unwrap().doc();
        let end = archforge_uml::figures::member_ends(st, st.by_uuid(paid).unwrap()).unwrap()[1];
        let model = (archforge_core::name_of(st, end), archforge_uml::figures::multiplicity(st, end), archforge_uml::modifiers::is_derived(st, end));
        assert_eq!(model, ("payer".to_string(), "2..5".to_string(), false), "what read is written, Modifiers not Applied are not");
        let before = revision(&h);
        let ends = uml_of_mut(h.state_mut()).ends.as_mut().unwrap();
        (ends.multiplicity[0], ends.refused[0]) = ("3".into(), Some("refused".into()));
        ends.multiplicity[1] = "5..2".into();
        assert_eq!(
            archforge_ui_egui::testing::clear_to_leave(h.state_mut(), None).err(),
            Some(archforge_ui_egui::hold::HoldRefused::Editing),
            "selected, it holds work"
        );
        click(&mut h, away);
        assert!(uml_of(h.state()).ends.is_none() && revision(&h) == before, "a refused or unreadable value is dropped, not written");
        let read = start_replacing(&mut h, None);
        read.send(Ok(earlier)).unwrap();
        h.steps(4);
        assert!(!h.state().is_held() && h.state().session.as_ref().unwrap().doc().by_uuid(paid).is_none(), "replaced without it");
        assert!(uml_of(h.state()).ends.is_none() && h.state().panels.notice.is_none());
    });
}

/// A role the model refused goes as Cancel when the selection moves on, even once nothing would
/// refuse it any more; what was tried is forgotten once the model's role changes.
#[test]
fn a_refused_role_is_not_written_when_the_selection_moves_on() {
    const ROLE: &str = "workspace.properties.end.1.role";
    /// What end `i` of `a` is called in the model.
    fn role(h: &Harness<'static, Shell>, a: archforge_mof::Uuid, i: usize) -> String {
        let st = h.state().session.as_ref().unwrap().doc();
        archforge_core::name_of(st, archforge_uml::figures::member_ends(st, st.by_uuid(a).unwrap()).unwrap()[i])
    }
    in_both(|mut h, _| {
        archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::open_sample).unwrap();
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        let paid = select_named(&mut h, archforge_uml::ASSOCIATION, "paid by");
        let name_end = |h: &mut Harness<'static, Shell>, end: usize, name: &str| {
            let params = serde_json::json!({ "association": paid.to_string(), "end": end, "role": name });
            h.state_mut().session.as_mut().unwrap().execute("uml.association.set-end", &params).unwrap();
            h.run();
        };
        name_end(&mut h, 0, "taken");
        retype(&mut h, ROLE, "taken");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(role(&h, paid, 1), "payment", "refused: the other end has that role");
        name_end(&mut h, 0, "buyer");
        let away = rect_of(&h, "workspace.canvas").left_top() + egui::vec2(30.0, 30.0);
        click(&mut h, away);
        assert!(uml_of(h.state()).ends.is_none() && role(&h, paid, 1) == "payment", "never written, though nothing refuses it now");
        select_named(&mut h, archforge_uml::ASSOCIATION, "paid by");
        retype(&mut h, ROLE, "payer");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        h.run();
        assert_eq!(role(&h, paid, 1), "payer");
        name_end(&mut h, 1, "other");
        retype(&mut h, ROLE, "payer");
        click(&mut h, away);
        assert_eq!(role(&h, paid, 1), "payer", "the model moved on, so this typing is new");
    });
}

/// A Chat turn running on a project a version can be read from.
fn turn_running(theme: ThemeKind) -> (Harness<'static, Shell>, archforge_ui_egui::chat_fixture::Rig, std::sync::Arc<SavingHost>) {
    let (mut h, rig, host, _) = chat_and_a_version(theme);
    ask_in_chat(&mut h, "A long question");
    (h, rig, host)
}

/// That the turn is left running, not stopped, with no question up.
#[track_caller]
fn turn_left_alone(h: &Harness<'static, Shell>, rig: &archforge_ui_egui::chat_fixture::Rig, what: &str) {
    assert_eq!(
        (h.state().ask.clone(), chat_calls(rig).2, chat_turns(h).last().unwrap().state.clone()),
        (None, 0, archforge_ui_egui::chat_panel::TurnState::Running),
        "{what}"
    );
}

/// A text already refused stops the leaving anyway, so Chat isn't asked about.
#[test]
fn a_refused_description_stops_leaving_before_the_question() {
    in_both_appearances(|theme| {
        let (mut h, rig, _host) = turn_running(theme);
        let target = archforge_ui_egui::chat_fixture::element(h.state(), archforge_uml::CLASS, "Customer").unwrap();
        h.state_mut().panels.description = Some(archforge_shell_api::panels::DescriptionDraft { target, text: "a\u{7}b".into(), refused: true });
        assert_eq!(h.state_mut().view_version("c1"), Err(archforge_ui_egui::hold::HoldRefused::Description));
        turn_left_alone(&h, &rig, "no question");
    });
}

/// Whatever is opened, typed or dragged on the model while a branch switch runs goes with the state it was
/// meant for: on the other branch, whose elements have the same ids, none of it is open, and letting the
/// button go, typing on and Enter change nothing there. A name in Models and on its card, an attribute and a
/// note typed in place, a skill's text and its name, and a card and a row on their way.
#[test]
fn what_is_opened_while_a_switch_runs_is_not_carried_to_the_other_branch() {
    use super::use_case_contexts::{drawn_library, run, spot, tap, typed};
    use egui::{Event, Key, Modifiers, PointerButton};
    type Cards = std::collections::BTreeMap<&'static str, String>;
    type Open = fn(&mut Harness<'static, Shell>, &Cards, &Cards);
    type Is = fn(&Shell) -> bool;
    /// Presses at `from` and drags to `to` without letting go.
    fn drag_on(h: &mut Harness<'static, Shell>, from: egui::Pos2, to: egui::Pos2) {
        h.event(Event::PointerMoved(from));
        h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.run();
        for step in 1..=4 {
            h.event(Event::PointerMoved(from + (to - from) * (step as f32 / 4.0)));
            h.run();
        }
    }
    fn row(made: &Cards, name: &str) -> String {
        format!("workspace.explorer.row.{}", made[name])
    }
    let ways: [(&str, Open, Is); 8] = [
        (
            "a name in Models",
            |h, made, _| {
                super::toolbars::press(h, &row(made, "Top"));
                tap(h, Key::F2);
            },
            |s| s.explorer.rename.is_some(),
        ),
        (
            "a name on its card",
            |h, _, cards| {
                let at = spot(h, cards, "Top");
                double_click(h, at);
            },
            |s| s.canvas.rename.is_some(),
        ),
        (
            "an attribute on its card",
            |h, _, cards| {
                let at = spot(h, cards, "Top");
                click(h, at);
                key(h, Key::Enter, Modifiers::COMMAND);
            },
            |s| uml_of(s).inline.is_some(),
        ),
        (
            "a note",
            |h, made, _| {
                let at = rect_of(h, &format!("workspace.canvas.node.{}", made["note"])).center();
                double_click(h, at);
            },
            |s| s.canvas.note_edit.is_some(),
        ),
        (
            "a skill's text",
            |h, made, _| {
                archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&made["skill"]).unwrap());
                h.run();
                let at = rect_of(h, "workspace.skill.text").left_top() + egui::vec2(20.0, 12.0);
                click(h, at);
                typed(h, "Held");
            },
            |s| s.canvas.skills[0].text.contains("Held"),
        ),
        (
            "a skill's name",
            |h, made, _| {
                archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&made["skill"]).unwrap());
                h.run();
                super::toolbars::press(h, "workspace.skill.name");
                typed(h, "Held");
            },
            |s| s.canvas.skills[0].name.contains("Held"),
        ),
        (
            "a card on its way",
            |h, _, cards| {
                let at = spot(h, cards, "Top");
                drag_on(h, at, at + egui::vec2(60.0, 40.0));
            },
            |s| s.canvas.gesture.is_some(),
        ),
        (
            "a row on its way",
            |h, made, _| {
                let (from, to) = (rect_of(h, &row(made, "Top")).center(), rect_of(h, &row(made, "Services")).center());
                drag_on(h, from, to);
            },
            |s| s.explorer.dragging.is_some(),
        ),
    ];
    for (what, open, is_open) in ways {
        let (mut h, mut made, cards) = drawn_library();
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Models);
        let shown = h.state().canvas.active.unwrap().to_string();
        made.insert(
            "note",
            run(&mut h, "diagram.note", serde_json::json!({ "diagram": shown, "text": "why", "x": 270, "y": 180, "width": 110, "height": 60 })),
        );
        made.insert("skill", run(&mut h, "skill.add", serde_json::json!({ "subject": made["Top"], "name": "Naming", "body": "Short." })));
        archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&made["skill"]).unwrap());
        archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&shown).unwrap());
        for package in ["Services", "Shop"] {
            h.state_mut().explorer.expanded.insert(archforge_mof::Uuid::parse(&made[package]).unwrap());
        }
        h.run();
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let there = rows_now(&h);
        h.state_mut().switch_branch("elsewhere".into()).unwrap();
        h.run_steps(4);
        open(&mut h, &made, &cards);
        assert!(is_open(h.state()), "{what} opens while held");
        typed(&mut h, "Held");
        let ends = host.switches.lock().unwrap().remove(0);
        ends.check.send(Ok(there.clone())).unwrap();
        h.steps(4);
        ends.moved.0.send(Ok(())).unwrap();
        h.steps(8);
        assert!(!h.state().is_held() && !is_open(h.state()), "{what}");
        let at = h.ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default();
        h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.run();
        if !what.starts_with("a skill") {
            typed(&mut h, "Typed");
            tap(&mut h, Key::Enter);
        }
        // Past the pause after which a skill's text is kept.
        h.event(Event::PointerMoved(egui::Pos2::ZERO));
        h.run_steps(80);
        let undo = h.state().session.as_ref().unwrap().undo_label().map(str::to_string);
        assert_eq!((rows_now(&h) == there, undo), (true, None), "{what}: the other branch is as it was");
    }
}

/// A skill's name being typed stops leaving as any name typed in place does, so it is not lost (AR-1072): Enter
/// keeps it, and then nothing stands in the way. One that an agent gave a skill in another tab does not.
#[test]
fn a_skills_name_being_typed_stops_leaving() {
    use super::actors::agent;
    use super::use_case_contexts::{drawn_library, run, tap, typed};
    use archforge_ui_egui::hold::HoldRefused::Editing;
    let stops = |h: &mut Harness<'static, Shell>| archforge_ui_egui::testing::clear_to_leave(h.state_mut(), None).err();
    let (mut h, made, _) = drawn_library();
    let shown = h.state().canvas.active.unwrap();
    let skill = run(&mut h, "skill.add", serde_json::json!({ "subject": made["Top"], "name": "Naming", "body": "Short." }));
    let id = archforge_mof::Uuid::parse(&skill).unwrap();
    archforge_ui_egui::canvas::open(h.state_mut(), id);
    h.run();
    super::toolbars::press(&mut h, "workspace.skill.name");
    assert_eq!(stops(&mut h), None, "nothing typed yet");
    typed(&mut h, " rules");
    assert_eq!(stops(&mut h), Some(Editing));
    tap(&mut h, egui::Key::Enter);
    assert_eq!(stops(&mut h), None);
    archforge_ui_egui::canvas::open(h.state_mut(), shown);
    h.run();
    agent(&mut h, "skill.rename", serde_json::json!({ "skill": skill, "name": "Words" }));
    assert_eq!(stops(&mut h), None, "in another tab");
}
