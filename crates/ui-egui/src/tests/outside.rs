//! What the window says and offers once something other than Archforge changed the project (AR-1028).

use std::sync::atomic::Ordering::SeqCst;

use super::*;
use crate::close_ask::Ask;

const STOPPED: &str = "Archforge stopped saving, because the project was changed outside it.";
const NEXT: &str = "New branch… keeps your work. To go on with the changed project, close it and open it again.";
const CLOSE: &str = "workspace.header.project.0.close";

/// A project with unsaved work on screen, which the host cannot write as the project was changed outside.
fn changed(theme: ThemeKind) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>) {
    let (mut h, host, _) = work_and_earlier();
    h.state_mut().state.theme = theme;
    *host.branch_now.lock().unwrap() = Some("main".into());
    host.outside.store(true, SeqCst);
    h.run_steps(2);
    (h, host)
}

/// Why the project is not saved, as an agent is told.
fn told(h: &mut Harness<'static, Shell>) -> serde_json::Value {
    let (reply, _answer) = std::sync::mpsc::channel();
    let request = crate::control::ControlRequest {
        method: "document.inspect".into(),
        params: serde_json::json!({}),
        origin: None,
        conversation: None,
        reply,
        state: Default::default(),
        read_only: true,
        live: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
        generation: h.state().session_generation(),
    };
    crate::control::answer_request(h.state_mut(), &request).unwrap()["save_error"].take()
}

fn says(h: &Harness<'static, Shell>, words: &str) -> bool {
    painted(h).iter().any(|t| t == words)
}

/// `words` stand whole on more than one row, as in a dialog narrower than they are.
fn whole_in_rows(h: &Harness<'static, Shell>, words: &str) -> bool {
    h.output()
        .shapes
        .iter()
        .any(|c| matches!(&c.shape, egui::Shape::Text(t) if t.galley.text() == words && !t.galley.elided && t.galley.rows.len() > 1))
}

/// Chat asks nothing beside a change from outside, neither first nor later nor again. The question stays in its
/// field, or its bubble, and the panel says why with the reason a save has. It goes once the change is taken back.
#[test]
fn a_question_beside_a_change_from_outside_stays_in_its_field() {
    use crate::chat::{ChatEvent, FailureKind, TurnEnd};
    let why = format!("This conversation could not be saved: {STOPPED} {NEXT}");
    in_both_appearances(|theme| {
        let (mut h, rig) = chat_harness(theme, true);
        let changed = |yes: bool| rig.store.outside.store(yes, SeqCst);
        for (sent, question) in ["Which classes have no description yet?", "How many are there?"].into_iter().enumerate() {
            changed(true);
            ask_in_chat(&mut h, question);
            assert_eq!(h.state().chat_panel.draft, question, "{theme:?}: it stays");
            assert!(painted_has(&h, &why), "{theme:?}: {:?}", painted(&h));
            assert_eq!(chat_calls(&rig).1, sent, "{theme:?}: nothing reached the agent");
            changed(false);
            h.state_mut().chat_panel.draft.clear();
            ask_in_chat(&mut h, question);
            assert!(h.state().chat_panel.draft.is_empty() && !painted_has(&h, &why), "{theme:?}: {:?}", painted(&h));
            let last = question.starts_with("How");
            let end = if last { failed_turn(FailureKind::Other) } else { ChatEvent::TurnEnded(TurnEnd::Completed) };
            chat_event(&mut h, &rig, end);
        }
        changed(true);
        let calls = chat_calls(&rig);
        click_id(&mut h, "workspace.chat.turn.2.retry");
        h.run();
        assert!(painted_has(&h, &why), "{theme:?}: {:?}", painted(&h));
        assert_eq!((chat_calls(&rig), painted_times(&h, "How many are there?")), (calls, 1), "{theme:?}: it stays in its bubble");
        changed(false);
        click_id(&mut h, "workspace.chat.turn.2.retry");
        h.run();
        assert!(!painted_has(&h, &why) && chat_calls(&rig).1 == calls.1 + 1, "{theme:?}: {:?}", painted(&h));
    });
}

/// Both lines stand in the status bar for as long as the host says so, whatever else is said there, and no
/// longer. A save that finds the change leaves the work unsaved, and an agent that asked for it is told why.
#[test]
fn the_status_bar_says_that_the_project_was_changed_outside() {
    in_both_appearances(|theme| {
        let (mut h, host) = changed(theme);
        assert!(says(&h, STOPPED) && says(&h, NEXT), "{theme:?}: {:?}", painted(&h));
        host.outside.store(false, SeqCst);
        h.run_steps(2);
        assert!(!says(&h, STOPPED) && !says(&h, NEXT) && painted(&h).iter().any(|t| t.starts_with("Unsaved changes")), "{theme:?}: taken back");
        h.state_mut().save();
        host.outside.store(true, SeqCst);
        host.saves.lock().unwrap().pop().unwrap().send(Err(crate::SaveError::ChangedOutside)).unwrap();
        h.run_steps(2);
        assert!(says(&h, STOPPED) && says(&h, NEXT) && !says(&h, "Not saved") && dirty(&h), "{theme:?}: {:?}", painted(&h));
        let ticket = h.state().save_ticket;
        assert_eq!(h.state().save_state(ticket), crate::SaveState::Failed(format!("{STOPPED} {NEXT}")), "{theme:?}");
        assert_eq!(told(&mut h), format!("{STOPPED} {NEXT}"), "{theme:?}");
        host.outside.store(false, SeqCst);
        h.run_steps(2);
        assert!(!says(&h, "Not saved"), "{theme:?}: nothing of it is left behind");
        assert!(told(&mut h).is_null(), "{theme:?}");
        // An older reason stands behind it for an agent too, and comes back after it.
        h.state_mut().save_error = Some("the disk is full".into());
        assert_eq!(told(&mut h), "the disk is full", "{theme:?}");
        host.outside.store(true, SeqCst);
        assert_eq!(told(&mut h), format!("{STOPPED} {NEXT}"), "{theme:?}");
    });
}

/// Without room for both lines they show whole on a card. Closed, it stays away, and the bar goes on saying it.
/// A later change from outside is news again.
#[test]
fn a_narrow_window_says_it_whole_on_a_card() {
    in_both_appearances(|theme| {
        let (mut h, host) = changed(theme);
        h.set_size(egui::vec2(900.0, 700.0));
        h.run_steps(3);
        let whole = format!("{STOPPED} {NEXT}");
        assert!(says(&h, &whole), "{theme:?}: {:?}", painted(&h));
        click_id(&mut h, "workspace.notice.close");
        h.run_steps(2);
        assert!(!says(&h, &whole) && says(&h, STOPPED), "{theme:?}: {:?}", painted(&h));
        host.outside.store(false, SeqCst);
        h.run_steps(2);
        assert!(!says(&h, &whole) && !says(&h, STOPPED), "{theme:?}: {:?}", painted(&h));
        host.outside.store(true, SeqCst);
        h.run_steps(3);
        assert!(says(&h, &whole), "{theme:?}: {:?}", painted(&h));
    });
}

/// The heading of a closing's question has a second row for a project's name that needs it, and what stands below
/// moves down by it.
#[test]
fn a_long_name_shows_whole_in_the_heading_of_a_closing() {
    let place = |h: &Harness<'static, Shell>, starts: &str| {
        let mut texts = h.output().shapes.iter().filter_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text().starts_with(starts) => Some((egui::Rect::from_min_size(t.pos, t.galley.size()), t.galley.elided)),
            _ => None,
        });
        texts.next_back().unwrap_or_else(|| panic!("{starts:?} is not there"))
    };
    in_both_appearances(|theme| {
        let (mut h, _host) = changed(theme);
        let below = |h: &Harness<'static, Shell>| place(h, STOPPED).0.top() - place(h, "The changes to").0.bottom();
        h.state_mut().tabs[0].name = "Shop".into();
        h.run_steps(2);
        click_id(&mut h, CLOSE);
        h.run_steps(2);
        let (one_row, apart) = (place(&h, "The changes to").0, below(&h));
        h.state_mut().tabs[0].name = "Commerce platform".into();
        h.run_steps(2);
        let (heading, cut) = place(&h, "The changes to");
        assert!(!cut && heading.height() > one_row.height() * 1.5, "{theme:?}: {heading:?}, one row {one_row:?}");
        assert!((below(&h) - apart).abs() < 2.0, "{theme:?}: {} below it, {apart} with one row", below(&h));
        assert!(place(&h, NEXT).0.bottom() < rect_of(&h, "close-ask.keep").top(), "{theme:?}: the buttons stand below the text");
    });
}

/// Saving and not saving would both be refused, so a closing offers neither: the project stays open or closes
/// without writing. So does a quit, and a closing during which the change is found, by its save or by Don't save.
#[test]
fn a_closing_offers_to_close_without_writing() {
    let asked = |h: &Harness<'static, Shell>, what: &str| {
        assert!(matches!(h.state().ask, Some(Ask::CannotWrite { .. })), "{what}: {:?}", h.state().ask);
        assert_eq!(painted_times(h, NEXT), 2, "{what}: in the bar and in the question");
        for line in [STOPPED, NEXT] {
            assert!(whole_in_rows(h, line), "{what}: {line:?} is cut in the question");
        }
        assert!(!painted(h).iter().any(|t| t.starts_with("It stays open until")), "{what}");
    };
    in_both_appearances(|theme| {
        let (mut h, host) = changed(theme);
        click_id(&mut h, CLOSE);
        h.run_steps(2);
        asked(&h, "a closing");
        click_id(&mut h, "close-ask.keep");
        h.run_steps(2);
        h.state_mut().request_quit();
        h.run_steps(2);
        asked(&h, "a quit");
        click_id(&mut h, "close-ask.close-anyway");
        h.run_steps(2);
        click_id(&mut h, "close-ask.confirm");
        h.run_steps(2);
        assert_eq!(host.unwritten.lock().unwrap().len(), 1, "{theme:?}");
        assert!(host.discarded.lock().unwrap().is_empty() && host.saves.lock().unwrap().is_empty(), "{theme:?}");
        host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
        h.run_steps(3);
        assert!(h.state().quit_confirmed(), "{theme:?}: it was the last one");

        // An undo back to the last save leaves nothing unsaved, but the project is without it for as long as it
        // waits, so a quit asks about it as a closing does.
        let (mut h, host) = changed(theme);
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        host.waits.store(true, SeqCst);
        h.run_steps(2);
        assert!(!h.state().tab_unsaved(0), "{theme:?}");
        click_id(&mut h, CLOSE);
        h.run_steps(2);
        asked(&h, "a closing after an undo");
        click_id(&mut h, "close-ask.keep");
        h.run_steps(2);
        h.state_mut().request_quit();
        h.run_steps(3);
        asked(&h, "a quit after an undo");
        assert!(!h.state().quit_confirmed(), "{theme:?}");
        click_id(&mut h, "close-ask.keep");
        host.waits.store(false, SeqCst);
        h.run_steps(2);
        h.state_mut().request_quit();
        h.run_steps(3);
        assert!(h.state().ask.is_none() && h.state().quit_confirmed(), "{theme:?}: with nothing waiting it asks nothing");
        // So do both after a hold that failed, in place of only saying that.
        for leave in [Shell::request_quit, |s: &mut Shell| s.close_tab(0)] {
            let (mut h, host) = changed(theme);
            h.state_mut().session.as_mut().unwrap().undo().unwrap();
            host.waits.store(true, SeqCst);
            h.run_steps(2);
            through_hold(&mut h, &host, leave, Shell::fail_hold);
            asked(&h, "after a failed hold");
        }

        for (answer, what) in [("close-ask.save", "its save"), ("close-ask.discard", "Don't save")] {
            let (mut h, host) = changed(theme);
            host.outside.store(false, SeqCst);
            click_id(&mut h, CLOSE);
            h.run_steps(2);
            assert!(matches!(h.state().ask, Some(Ask::Unsaved { .. })), "{theme:?}: nothing has looked yet");
            click_id(&mut h, answer);
            h.run_steps(2);
            host.outside.store(true, SeqCst);
            match host.saves.lock().unwrap().pop() {
                Some(save) => save.send(Err(crate::SaveError::ChangedOutside)).unwrap(),
                None => host.closings.lock().unwrap().pop().unwrap().send(Err("why, in the host's words".into())).unwrap(),
            }
            h.run_steps(3);
            if what == "Don't save" {
                assert!(h.state().close_error().is_none() && says(&h, STOPPED) && dirty(&h), "{theme:?}: it stays, and the bar says why");
                click_id(&mut h, CLOSE);
                h.run_steps(2);
            }
            asked(&h, what);
        }
    });
}

/// New branch… says that the branch left stays as it was changed. The work is handed over once more, though the
/// host had it before, so that the new branch gets it; also while a version is in view.
#[test]
fn new_branch_hands_the_work_over_once_more() {
    in_both_appearances(|theme| {
        for viewing in [false, true] {
            let (mut h, host) = changed(theme);
            let work = rows_now(&h);
            if viewing {
                start_viewing(&mut h, "c1");
                answer_read(&mut h, &host, Ok(rows_now(&saving_harness(Some(commerce()), None).0)));
                assert_eq!(h.state().viewing(), Some("c1"));
            }
            let handed = host.written.lock().unwrap().len();
            crate::branch_ask::open(h.state_mut());
            h.run_steps(2);
            let starts = "It starts from your work here in Archforge. main stays as it was changed outside Archforge.";
            assert!(painted_has(&h, starts) && !painted_has(&h, "keeps them too"), "{theme:?}: {:?}", painted(&h));
            h.event(egui::Event::Text("Mine".into()));
            h.run_steps(2);
            assert_eq!(branches::create(&mut h, &host), 1, "{theme:?}");
            let written = host.written.lock().unwrap();
            assert_eq!(written.len(), handed + 1, "{theme:?}, viewing {viewing}");
            assert!(written.last().unwrap().1 == *work, "{theme:?}, viewing {viewing}: the work");
            drop(written);
            // Once more on the way to the new branch it would count as work done since.
            host.branch_makes.lock().unwrap().pop().unwrap().1.send(Ok(())).unwrap();
            h.run_steps(6);
            assert_eq!(host.switches.lock().unwrap().len(), 1, "{theme:?}, viewing {viewing}: it goes there");
            assert_eq!(host.written.lock().unwrap().len(), handed + 1, "{theme:?}, viewing {viewing}");
        }
    });
}

/// Whatever a closing that did not go through has done with the work, the host has it again after it, and an
/// ordinary save is asked for it. The reason the project stays open for is said until the next change.
#[test]
fn a_closing_that_does_not_go_through_hands_the_work_over_again() {
    in_both_appearances(|theme| {
        for buttons in [["close-ask.discard"].as_slice(), &["close-ask.close-anyway", "close-ask.confirm"], &[]] {
            let (mut h, host, _) = work_and_earlier();
            h.state_mut().state.theme = theme;
            h.run_steps(2);
            let (work, handed) = (rows_now(&h), host.written.lock().unwrap().len());
            match buttons {
                ["close-ask.discard"] => click_id(&mut h, CLOSE),
                [] => h.state_mut().close_tab_now(0),
                _ => h.state_mut().ask = Some(Ask::CannotWrite { path: "/tmp/Commerce platform.archforge".into(), why: "The disk is full".into() }),
            }
            h.run_steps(2);
            for button in buttons {
                if *button == "close-ask.confirm" {
                    assert!(says(&h, "Changes that are not in the project are lost."), "{theme:?}: {:?}", painted(&h));
                }
                click_id(&mut h, button);
                h.run_steps(2);
            }
            assert_eq!(host.written.lock().unwrap().len(), handed, "{theme:?}, {buttons:?}: it closes");
            host.closings.lock().unwrap().pop().unwrap().send(Err("why, in the host's words".into())).unwrap();
            h.run_steps(4);
            let written = host.written.lock().unwrap();
            assert_eq!(written.len(), handed + 1, "{theme:?}, {buttons:?}: once more, and no more than that");
            assert!(written.last().unwrap().1 == *work, "{theme:?}, {buttons:?}: the work");
            drop(written);
            assert!(painted_has(&h, "The project could not be closed: why, in the host's words"), "{theme:?}, {buttons:?}: {:?}", painted(&h));
            h.state_mut().save();
            assert_eq!(host.saves.lock().unwrap().len(), 1, "{theme:?}, {buttons:?}: a save is asked of the host");
            host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
            add_schema(&mut h, "later");
            assert!(h.state().close_error().is_none(), "{theme:?}, {buttons:?}: a change replaces it");
        }
    });
}

/// Unsaved work stays on the branch it is left on, so the host has it once more before a branch row or a branch
/// started at a version leaves it: a save that was refused may have found the project without it.
#[test]
fn leaving_a_branch_hands_unsaved_work_over_once_more() {
    in_both_appearances(|theme| {
        for (what, unsaved) in [("switch-ask.switch", true), ("switch-ask.save", true), ("a branch at a version", true), ("nothing unsaved", false)] {
            let (mut h, host, _) = work_and_earlier();
            h.state_mut().state.theme = theme;
            *host.branch_now.lock().unwrap() = Some("main".into());
            if !unsaved {
                h.state_mut().save();
                host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
            }
            h.run_steps(2);
            let (work, handed) = (rows_now(&h), host.written.lock().unwrap().len());
            if what == "a branch at a version" {
                crate::branch_ask::open_at(h.state_mut(), "c1".into(), "First".into());
                h.run_steps(2);
                assert!(painted_has(&h, "Your unsaved changes stay on main."), "{theme:?}: {:?}", painted(&h));
                h.event(egui::Event::Text("Mine".into()));
                h.run_steps(2);
                assert_eq!(branches::create(&mut h, &host), 1, "{theme:?}");
            } else {
                h.state_mut().ask_switch_branch("elsewhere".into()).unwrap();
                h.run_steps(2);
                if unsaved {
                    click_id(&mut h, what);
                }
                h.run_steps(4);
            }
            let written = host.written.lock().unwrap();
            assert_eq!(written.len(), handed + usize::from(unsaved), "{theme:?}, {what}");
            assert!(written.last().unwrap().1 == *work, "{theme:?}, {what}: the work");
        }
    });
}

/// A switch or a restore that ends as the project was changed outside says so with what can be done, not that the
/// work could not be kept, and leaves nothing of it in the status bar. While nothing is saved no question says that
/// the work stays on the branch: the switch is tried at once.
#[test]
fn a_switch_and_a_restore_stopped_by_it_say_so() {
    in_both_appearances(|theme| {
        let (mut h, host) = changed(theme);
        host.outside.store(false, SeqCst);
        h.state_mut().ask_switch_branch("elsewhere".into()).unwrap();
        h.run_steps(2);
        click_id(&mut h, "switch-ask.save");
        h.run_steps(3);
        host.outside.store(true, SeqCst);
        host.saves.lock().unwrap().pop().unwrap().send(Err(crate::SaveError::ChangedOutside)).unwrap();
        h.run_steps(4);
        let said = format!("{STOPPED} {NEXT} You are still on main and your work is unchanged.");
        assert!(says(&h, &said), "{theme:?}: {:?}", painted(&h));
        assert!(host.switches.lock().unwrap().is_empty() && h.state().save_error.is_none(), "{theme:?}");

        let (mut h, host) = changed(theme);
        *host.switch_refused.lock().unwrap() = Some(format!("{STOPPED} {NEXT}"));
        h.state_mut().ask_switch_branch("elsewhere".into()).unwrap();
        assert!(h.state().ask.is_none(), "{theme:?}: it asks nothing");
        h.run_steps(4);
        assert!(says(&h, &said) && h.state().save_error.is_none(), "{theme:?}: {:?}", painted(&h));
        // Another reason is told as ever, also while the host says that the project was changed.
        let (mut h, host) = changed(theme);
        *host.switch_refused.lock().unwrap() = Some("The branch is gone.".into());
        h.state_mut().ask_switch_branch("elsewhere".into()).unwrap();
        h.run_steps(4);
        assert!(says(&h, "The branch is gone. You are still on main and your work is unchanged."), "{theme:?}: {:?}", painted(&h));
        assert!(says(&h, STOPPED), "{theme:?}: and the bar goes on saying it");
        h.state_mut().ask = None;
        crate::branch_ask::open_at(h.state_mut(), "c1".into(), "First".into());
        h.run_steps(2);
        assert!(painted_has(&h, "It starts from the version of First.") && !painted_has(&h, "stay on"), "{theme:?}: {:?}", painted(&h));

        let (mut h, host, earlier) = work_and_earlier();
        h.state_mut().state.theme = theme;
        let (answer, _reading) = restore_under_way(&mut h, &host, earlier);
        h.state_mut().save_error = Some("An older reason.".into());
        host.outside.store(true, SeqCst);
        answer.send(Err(crate::replace::JobFailure::Failed(format!("{STOPPED} {NEXT}")))).unwrap();
        h.run_steps(4);
        the_work_shows(&h);
        assert!(h.state().save_error.is_none() && told(&mut h) == format!("{STOPPED} {NEXT}"), "{theme:?}");
    });
}
