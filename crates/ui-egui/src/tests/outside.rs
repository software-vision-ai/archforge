//! What the window says and offers once something other than Archforge changed the project (AR-1028).

use std::sync::atomic::Ordering::SeqCst;

use super::*;
use crate::close_ask::Ask;

const STOPPED: &str = "Archforge stopped saving, because the project was changed outside it.";
const NEXT: &str = "New branch… keeps your work. To go on with the changed project, close it and open it again.";
const NOT_SENT: &str = "Not sent, because the project was changed outside Archforge. Copy your question before you close the project.";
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
/// field, or its bubble, and the panel says why and to copy it. It goes once the change is taken back.
#[test]
fn a_question_beside_a_change_from_outside_stays_in_its_field() {
    use crate::chat::{ChatEvent, FailureKind, TurnEnd};
    let why = NOT_SENT;
    in_both_appearances(|theme| {
        let (mut h, rig) = chat_harness(theme, true);
        let changed = |yes: bool| rig.store.outside.store(yes, SeqCst);
        for (sent, question) in ["Which classes have no description yet?", "How many are there?"].into_iter().enumerate() {
            changed(true);
            ask_in_chat(&mut h, question);
            assert_eq!(h.state().chat_panel.draft, question, "{theme:?}: it stays");
            assert!(painted_has(&h, why), "{theme:?}: {:?}", painted(&h));
            assert_eq!(chat_calls(&rig).1, sent, "{theme:?}: nothing reached the agent");
            changed(false);
            h.state_mut().chat_panel.draft.clear();
            ask_in_chat(&mut h, question);
            assert!(h.state().chat_panel.draft.is_empty() && !painted_has(&h, why), "{theme:?}: {:?}", painted(&h));
            let last = question.starts_with("How");
            let end = if last { failed_turn(FailureKind::Other) } else { ChatEvent::TurnEnded(TurnEnd::Completed) };
            chat_event(&mut h, &rig, end);
        }
        changed(true);
        let calls = chat_calls(&rig);
        click_id(&mut h, "workspace.chat.turn.2.retry");
        h.run();
        assert!(painted_has(&h, why), "{theme:?}: {:?}", painted(&h));
        assert_eq!((chat_calls(&rig), painted_times(&h, "How many are there?")), (calls, 1), "{theme:?}: it stays in its bubble");
        changed(false);
        click_id(&mut h, "workspace.chat.turn.2.retry");
        h.run();
        assert!(!painted_has(&h, why) && chat_calls(&rig).1 == calls.1 + 1, "{theme:?}: {:?}", painted(&h));
    });
}

/// Why a question was not sent stands whole in the panel at its narrowest, in every language.
#[test]
fn why_a_question_was_not_sent_stands_whole_in_the_narrowest_panel() {
    const ROOM: f32 = 208.0;
    for language in crate::i18n::LANGUAGES {
        crate::i18n::set_language(language.code);
        let why = crate::i18n::tr(NOT_SENT);
        assert!(language.code == "en" || why != NOT_SENT, "{}", language.code);
        if ["ja", "zh-Hans"].contains(&language.code) {
            // No face here draws them: each of their signs is as wide as the type is high.
            let wide: f32 = why.chars().map(|c| if c.is_ascii() { 0.6 } else { 1.0 }).sum();
            let rows = wide * crate::ux::types::SMALL.size / ROOM;
            assert!(rows <= 3.7, "{}: {rows} rows", language.code);
            continue;
        }
        let (mut h, rig) = chat_harness(ThemeKind::Light, true);
        h.state_mut().state.language = language.code.into();
        h.state_mut().state.panel_width = 0.0;
        rig.store.outside.store(true, SeqCst);
        h.run();
        ask_in_chat(&mut h, "How many are there?");
        let shown = h.output().shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text() == why => Some((t.galley.clone(), t.pos)),
            _ => None,
        });
        let (galley, at) = shown.unwrap_or_else(|| panic!("{}: {:?}", language.code, painted(&h)));
        assert!(!galley.elided && (2..=4).contains(&galley.rows.len()), "{}: {} rows", language.code, galley.rows.len());
        // The switch below ends where the panel's column does.
        let width = rect_of(&h, "workspace.chat.allow-changes").right() - at.x;
        assert!(galley.size().x <= width && width <= ROOM, "{}: {:?} in {width}", language.code, galley.size());
    }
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
            host.branch_makes.lock().unwrap().pop().unwrap().1.send(Ok(())).unwrap();
            h.run_steps(6);
            assert_eq!(host.switches.lock().unwrap().len(), 1, "{theme:?}, viewing {viewing}: it goes there");
            // As every way out does; the host finds it on the new branch.
            assert_eq!(host.written.lock().unwrap().len(), handed + 2, "{theme:?}, viewing {viewing}");
        }
    });
}

/// Work of which nothing is unsaved is not handed over for New branch…, as the host would keep it waiting then, also
/// where the branch is not reached. It goes along with the creation: the work, not a version in view, and as a save
/// under way left it.
#[test]
fn new_branch_takes_saved_work_along_and_hands_none_over() {
    in_both_appearances(|theme| {
        for (viewing, saving) in [(false, false), (true, false), (false, true)] {
            let what = format!("{theme:?}, viewing {viewing}, saving {saving}");
            let (mut h, host) = changed(theme);
            let work = rows_now(&h);
            h.state_mut().save();
            let answer = |h: &mut Harness<'static, Shell>| {
                host.saves.lock().unwrap().remove(0).send(Ok(true)).unwrap();
                h.run_steps(4);
            };
            if !saving {
                answer(&mut h);
            }
            if viewing {
                start_viewing(&mut h, "c1");
                answer_read(&mut h, &host, Ok(rows_now(&saving_harness(Some(commerce()), None).0)));
            }
            let before = handed(&host).0;
            crate::branch_ask::open(h.state_mut());
            h.run_steps(2);
            h.event(egui::Event::Text("Mine".into()));
            h.run_steps(2);
            assert_eq!(branches::create(&mut h, &host), usize::from(!saving), "{what}");
            if saving {
                answer(&mut h);
            }
            assert!(*host.branch_saved.lock().unwrap() == [(*work).clone()], "{what}: the work goes along");
            assert_eq!((handed(&host).0, dirty(&h)), (before, false), "{what}");
            host.branch_makes.lock().unwrap().pop().unwrap().1.send(Ok(())).unwrap();
            h.run_steps(6);
            assert_eq!((handed(&host).0, host.switches.lock().unwrap().len()), (before, 1), "{what}: it goes there");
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

/// A way to leave current work, up to where only the host's answers are missing.
type Leave = (&'static str, fn(&mut Harness<'static, Shell>, &SavingHost));

/// Every way out of current work that goes through the window; the list of the chip is taken from the keyboard.
const LEAVES: [Leave; 8] = [
    ("a branch row", |h, _| {
        click_id(h, "workspace.versions.branch.row.try-cancellations");
        h.run_steps(2);
        click_id(h, "switch-ask.switch");
    }),
    ("the chip's list", |h, host| {
        branches::chip_list(h, host, true);
        key(h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        key(h, egui::Key::Enter, egui::Modifiers::NONE);
        h.run_steps(2);
        click_id(h, "switch-ask.switch");
    }),
    (SAVE_FIRST, |h, _| {
        h.state_mut().ask_switch_branch("try-cancellations".into()).unwrap();
        h.run_steps(2);
        click_id(h, "switch-ask.save");
    }),
    (NEW_BRANCH, |h, host| {
        click_id(h, "workspace.versions.branches.new");
        h.run_steps(2);
        h.event(egui::Event::Text("Mine".into()));
        h.run_steps(2);
        branches::create(h, host);
    }),
    ("Start a branch here…", |h, host| {
        crate::branch_ask::open_at(h.state_mut(), "c1".into(), "First".into());
        h.run_steps(2);
        assert!(painted_has(h, "Your unsaved changes stay on main."), "{:?}", painted(h));
        h.event(egui::Event::Text("Mine".into()));
        h.run_steps(2);
        assert_eq!(branches::create(h, host), 1, "it takes nothing of current work, so it waits for no save");
        host.branch_makes.lock().unwrap().pop().unwrap().1.send(Ok(())).unwrap();
    }),
    ("Restore this version…", |h, _| {
        crate::restore_ask::ask(h.state_mut(), ("c2".into(), "d".into(), "d".into()));
        h.run_steps(2);
        click_id(h, "restore-ask.restore");
    }),
    ("a version viewed", |h, _| h.state_mut().view_version("c1").unwrap()),
    ("a replacement", |h, _| h.state_mut().begin_replacement(std::sync::mpsc::channel().1, None).unwrap()),
];
const SAVE_FIRST: &str = "Save version and switch";
const NEW_BRANCH: &str = "New branch…";

/// What the host was handed of the project shown: how often, and the last of it.
fn handed(host: &SavingHost) -> (usize, Option<archforge_mof::rows::Rows>) {
    let written = host.written.lock().unwrap();
    (written.len(), written.last().map(|w| w.1.clone()))
}

/// Unsaved work goes over whole once more when it is really left, whichever way that is, though the host had it
/// before: a save that was refused may have left the project without it. One still under way is waited for first,
/// so that its refusal is known. Work that is saved does not go over again.
#[test]
fn leaving_hands_unsaved_work_over_once_more_behind_a_refused_save() {
    in_both_appearances(|theme| {
        for ((way, leave), saving) in LEAVES.into_iter().flat_map(|l| [(l, false), (l, true)]) {
            let what = format!("{theme:?}, {way}, a save under way: {saving}");
            let (mut h, host) = branches::branches_read(theme, Ok(branches::listed(true)));
            add_schema(&mut h, "shop");
            let work = rows_now(&h);
            if saving {
                h.state_mut().save();
            }
            let before = handed(&host).0;
            leave(&mut h, &host);
            h.run_steps(4);
            if saving {
                assert_eq!(handed(&host).0, before, "{what}: not beside the save");
                assert!(host.switches.lock().unwrap().is_empty() && (way != NEW_BRANCH || host.branch_makes.lock().unwrap().is_empty()), "{what}");
                assert!(h.state().is_held() || way == NEW_BRANCH, "{what}: it waits");
                host.outside.store(true, SeqCst);
                host.saves.lock().unwrap().remove(0).send(Err(crate::SaveError::ChangedOutside)).unwrap();
                h.run_steps(4);
            }
            assert_eq!(handed(&host), (before + 1, Some((*work).clone())), "{what}: the work, once");
            if way == SAVE_FIRST {
                assert_eq!(host.saves.lock().unwrap().len(), 1, "{what}: and then it is saved");
                host.saves.lock().unwrap().remove(0).send(Ok(true)).unwrap();
                h.run_steps(4);
            }
            if way == NEW_BRANCH {
                host.branch_makes.lock().unwrap().pop().unwrap().1.send(Ok(())).unwrap();
                h.run_steps(6);
                assert_eq!(handed(&host), (before + 2, Some((*work).clone())), "{what}: on the way to the new branch as well");
            }
            let goes = way.contains("branch") || way == SAVE_FIRST || way.contains("chip");
            assert_eq!(host.switches.lock().unwrap().len(), usize::from(goes), "{what}");
        }
        let (mut h, host) = branches::branches_read(theme, Ok(branches::listed(true)));
        add_schema(&mut h, "shop");
        h.state_mut().save();
        host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
        h.run_steps(2);
        let before = handed(&host).0;
        h.state_mut().ask_switch_branch("try-cancellations".into()).unwrap();
        h.run_steps(4);
        assert_eq!((handed(&host).0, host.switches.lock().unwrap().len()), (before, 1), "{theme:?}: saved work");
    });
}

/// So does Stop and go on in Chat's question before each of them.
#[test]
fn stop_and_go_on_hands_the_work_over_behind_a_refused_save() {
    use crate::chat::{ChatEvent, TurnEnd};
    let ways: [(&str, fn(&mut Shell) -> Result<(), crate::hold::HoldRefused>); 3] = [
        ("a branch row", |s| s.ask_switch_branch("elsewhere".into())),
        ("a restore", |s| s.restore_version("c1", "d")),
        ("a version viewed", |s| s.view_version("c1")),
    ];
    in_both_appearances(|theme| {
        for (way, leave) in ways {
            let (mut h, rig, host, _) = chat_and_a_version(theme);
            *host.branch_now.lock().unwrap() = Some("main".into());
            add_schema(&mut h, "shop");
            ask_in_chat(&mut h, "A long question");
            h.state_mut().save();
            let (work, before) = (rows_now(&h), handed(&host).0);
            assert_eq!(leave(h.state_mut()), Err(crate::hold::HoldRefused::ChatRunning), "{theme:?}, {way}");
            h.run();
            click_id(&mut h, "close-ask.stop-chat");
            h.run_steps(2);
            if matches!(h.state().ask, Some(Ask::Switch { .. })) {
                click_id(&mut h, "switch-ask.switch");
                h.run_steps(2);
            }
            host.outside.store(true, SeqCst);
            host.saves.lock().unwrap().remove(0).send(Err(crate::SaveError::ChangedOutside)).unwrap();
            h.run_steps(3);
            assert!(handed(&host).0 == before && h.state().is_held(), "{theme:?}, {way}: the reply ends first");
            chat_event(&mut h, &rig, ChatEvent::TurnEnded(TurnEnd::Stopped));
            h.run_steps(4);
            assert_eq!(handed(&host), (before + 1, Some((*work).clone())), "{theme:?}, {way}");
        }
    });
}

/// A closing refused while its project stands behind another one: its work goes over again once it shows, also when
/// the other one is held then. The other one's is left alone.
#[test]
fn a_refused_closing_behind_another_project_hands_its_own_work_over_again() {
    in_both_appearances(|theme| {
        for held in [false, true] {
            let what = format!("{theme:?}, the other one held: {held}");
            let (mut h, host, _) = work_and_earlier();
            h.state_mut().state.theme = theme;
            let work = rows_now(&h);
            h.state_mut().open_project(crate::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
            h.run_steps(3);
            let of = |name: &str| host.written.lock().unwrap().iter().filter(|w| w.0.ends_with(name)).map(|w| w.1.clone()).collect::<Vec<_>>();
            let (mine, other) = ("Commerce platform.archforge", "Library.archforge");
            let behind = h.state().tabs.iter().position(|t| t.path.ends_with(mine)).unwrap();
            h.state_mut().discard_tab(behind, false);
            h.run_steps(2);
            let before = (of(mine).len(), of(other).len());
            if held {
                h.state_mut().begin_hold().unwrap();
            }
            host.closings.lock().unwrap().pop().unwrap().send(Err("why".into())).unwrap();
            h.run_steps(3);
            if held {
                assert_eq!((of(mine).len(), of(other).len()), before, "{what}: not while it stands behind");
                h.state_mut().end_hold();
                h.run_steps(5);
            }
            assert!(h.state().project.as_ref().unwrap().path.ends_with(mine) && h.state().shown_unsaved(), "{what}");
            assert_eq!((of(mine).len(), of(other).len()), (before.0 + 1, before.1), "{what}");
            assert!(of(mine).last() == Some(&*work), "{what}: the work");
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

/// The question before a switch says that unsaved work stays on its branch. Once the project was changed outside it
/// cannot, so the question closes: nothing is switched, and the status bar says why. How a switch failed stays.
#[test]
fn the_question_before_a_switch_closes_once_the_change_is_known() {
    in_both_appearances(|theme| {
        let (mut h, host) = changed(theme);
        host.outside.store(false, SeqCst);
        h.state_mut().ask_switch_branch("elsewhere".into()).unwrap();
        h.run_steps(3);
        assert!(has_id(&h, "switch-ask.switch") && !says(&h, STOPPED), "{theme:?}: {:?}", painted(&h));
        host.outside.store(true, SeqCst);
        h.run_steps(2);
        assert!(h.state().ask.is_none() && !has_id(&h, "switch-ask") && says(&h, STOPPED), "{theme:?}: {:?}", painted(&h));
        assert!(!h.state().is_held() && host.switches.lock().unwrap().is_empty() && dirty(&h), "{theme:?}");
        *host.switch_refused.lock().unwrap() = Some("The branch is gone.".into());
        h.state_mut().ask_switch_branch("elsewhere".into()).unwrap();
        h.run_steps(6);
        assert!(has_id(&h, "switch-ask.close"), "{theme:?}: {:?}", painted(&h));
    });
}

/// How a quit begins; the last is asked for while a hold runs, and waits for it.
type Quit = (&'static str, fn(&mut Harness<'static, Shell>, &SavingHost));
const QUITS: [Quit; 4] = [
    ("the menu", |h, _| crate::actions::run(h.state_mut(), crate::actions::QUIT)),
    ("its key", |h, _| key(h, egui::Key::Q, egui::Modifiers::MAC_CMD.plus(egui::Modifiers::COMMAND))),
    ("the close button", |h, _| h.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close)),
    ("a quit that waited for a hold", |h, host| through_hold(h, host, Shell::request_quit, Shell::end_hold)),
];

/// A project whose work was undone, which leaves nothing unsaved, and the undo still on its way to it: shown, or
/// behind another one that has everything. The clock stands at the number given back until the test moves it.
fn undone(theme: ThemeKind, behind: bool) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>, std::sync::Arc<std::sync::atomic::AtomicU64>) {
    let (mut h, host, _) = work_and_earlier();
    h.state_mut().state.theme = theme;
    let now = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(1_000));
    let clock = now.clone();
    h.state_mut().services.clock = Some(std::sync::Arc::new(move || crate::chat_words::Clock { now: clock.load(SeqCst), offset: None }));
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    *host.written_to.lock().unwrap() = Some(COMMERCE.into());
    host.waits.store(true, SeqCst);
    h.run_steps(2);
    if behind {
        h.state_mut().open_project(crate::Opened { name: "Library".into(), path: LIBRARY.into(), ..Default::default() });
        h.run_steps(3);
    }
    assert!(!h.state().tab_unsaved(0));
    (h, host, now)
}
const LIBRARY: &str = "/tmp/Library.archforge";

/// Neither has quitting gone ahead, nor is there a question: it waits, and looks again soon.
#[track_caller]
fn waits(h: &Harness<'static, Shell>, what: &str) {
    assert!(h.state().quitting() && !h.state().quit_confirmed() && h.state().ask.is_none(), "{what}: {:?}", h.state().ask);
    let again = h.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    assert!(again <= std::time::Duration::from_millis(100), "{what}: the next look is in {again:?}");
}

/// The question that quitting has about the project at `path`, which shows with it, for `why`.
#[track_caller]
fn cannot_write(h: &Harness<'static, Shell>, why: &str, what: &str) {
    assert_eq!(h.state().ask, Some(Ask::CannotWrite { path: COMMERCE.into(), why: why.into() }), "{what}");
    assert!(h.state().project.as_ref().unwrap().path.ends_with(COMMERCE) && !h.state().quit_confirmed(), "{what}");
}

/// Quitting waits for what is on its way to a project, though nothing in it is unsaved, and asks nothing once it is
/// there. When it cannot be written, or takes too long, quitting asks, for whatever reason that is.
#[test]
fn quitting_waits_for_an_undo_on_its_way_and_asks_when_it_does_not_arrive() {
    in_both_appearances(|theme| {
        for ((way, quit), behind) in QUITS.into_iter().flat_map(|q| [(q, false), (q, true)]) {
            let what = format!("{theme:?}, {way}, behind another project: {behind}");
            let quitting = || {
                let (mut h, host, now) = undone(theme, behind);
                quit(&mut h, &host);
                h.run_steps(3);
                waits(&h, &what);
                (h, host, now)
            };
            let (mut h, host, _) = quitting();
            host.waits.store(false, SeqCst);
            h.run_steps(2);
            assert!(h.state().quit_confirmed() && !h.state().quitting() && h.state().ask.is_none(), "{what}: written");

            for outside in [true, false] {
                let (mut h, host, _) = quitting();
                host.outside.store(outside, SeqCst);
                *host.write_error.lock().unwrap() = Some("The server is gone.".into());
                h.run_steps(3);
                let why = if outside { format!("{STOPPED} {NEXT}") } else { "The server is gone.".into() };
                cannot_write(&h, &why, &what);
                assert!(outside || painted_has(&h, &why), "{what}: {:?}", painted(&h));
                click_id(&mut h, "close-ask.keep");
                h.run_steps(3);
                assert!(!h.state().quitting() && !h.state().quit_confirmed() && h.state().ask.is_none(), "{what}: it stays open");
            }

            let (mut h, host, now) = quitting();
            now.fetch_add(9, SeqCst);
            h.run_steps(2);
            waits(&h, &what);
            now.fetch_add(1, SeqCst);
            h.run_steps(2);
            cannot_write(&h, "Writing them takes longer than 10 seconds.", &what);
            close_without_writing(&mut h);
            host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
            h.run_steps(4);
            assert!(h.state().quit_confirmed() && h.state().ask.is_none(), "{what}: a writer that never answers does not stop it for good");
        }
    });
}

/// Quitting that waits holds nobody up, so a name may be typed meanwhile. It is kept, and asked about, as one that
/// was being typed when quitting began. A field with nothing new in it only lets go.
#[test]
fn a_name_typed_while_quitting_waits_is_kept() {
    in_both_appearances(|theme| {
        for typed in [true, false] {
            let what = format!("{theme:?}, typed: {typed}");
            let (mut h, host, _) = undone(theme, false);
            let session = h.state_mut().session.as_mut().unwrap();
            let added = session.execute("sketch.package.add", &serde_json::json!({ "name": "kept" })).unwrap().value["id"].clone();
            h.run_steps(2);
            h.state_mut().save();
            host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
            h.run_steps(3);
            h.state_mut().request_quit();
            h.run_steps(3);
            waits(&h, &what);
            h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [added] })).unwrap();
            h.state_mut().explorer.focused = true;
            key(&mut h, egui::Key::F2, egui::Modifiers::NONE);
            h.run_steps(2);
            if typed {
                h.event(egui::Event::Text(" too".into()));
                h.run_steps(2);
            }
            assert_eq!(h.state().explorer.rename.as_ref().map(|r| r.text.as_str()), Some(if typed { "kept too" } else { "kept" }), "{what}");
            host.waits.store(false, SeqCst);
            h.run_steps(4);
            assert_eq!(h.state().quit_confirmed(), !typed, "{what}");
            if typed {
                assert_eq!(h.state().ask, asked_unsaved(COMMERCE), "{what}");
                assert!(schema_names(&h).contains(&"kept too".to_string()), "{what}: {:?}", schema_names(&h));
            }
        }
    });
}

/// Closes the project asked about without writing, and loses its changes.
fn close_without_writing(h: &mut Harness<'static, Shell>) {
    for button in ["close-ask.close-anyway", "close-ask.confirm"] {
        click_id(h, button);
        h.run_steps(2);
    }
}

/// Close without writing is an answer for good. A closing that fails, or has no answer, as when the database does not
/// answer, does not bring the question back: quitting goes on, whatever kept the work from being written.
#[test]
fn quitting_does_not_ask_again_about_what_was_given_up() {
    in_both_appearances(|theme| {
        let whys: [(&str, fn(&SavingHost)); 3] = [
            ("it takes too long", |_| {}),
            ("the write failed", |host| *host.write_error.lock().unwrap() = Some("The server is gone.".into())),
            ("changed outside", |host| host.outside.store(true, SeqCst)),
        ];
        for ((why, happens), behind, answers) in
            whys.into_iter().flat_map(|w| [(w, false, true), (w, true, true), (w, false, false), (w, true, false)])
        {
            let what = format!("{theme:?}, {why}, behind another project: {behind}, the host answers: {answers}");
            let (mut h, host, now) = undone(theme, behind);
            h.state_mut().request_quit();
            h.run_steps(3);
            happens(&host);
            now.fetch_add(10, SeqCst);
            h.run_steps(3);
            assert!(matches!(h.state().ask, Some(Ask::CannotWrite { .. })), "{what}: {:?}", h.state().ask);
            close_without_writing(&mut h);
            waits(&h, &what);
            let closing = host.closings.lock().unwrap().pop().unwrap();
            if answers {
                closing.send(Err("the changes are still being written; try again in a moment".into())).unwrap();
            } else {
                now.fetch_add(9, SeqCst);
                h.run_steps(3);
                waits(&h, &what);
                now.fetch_add(1, SeqCst);
            }
            h.run_steps(4);
            assert!(h.state().quit_confirmed() && !h.state().quitting() && h.state().ask.is_none(), "{what}: {:?}", h.state().ask);
            assert_eq!(host.unwritten.lock().unwrap().len(), 1, "{what}: it was asked for once");
        }
    });
}

/// What was given up is that work and no other, and for that quit alone: a change to it since, or a quit called off,
/// brings the question back. While another project is asked about, a closing that fails late leaves that one on screen.
#[test]
fn quitting_asks_again_about_new_work_and_after_it_was_called_off() {
    in_both_appearances(|theme| {
        for (changes, late) in [(true, false), (false, true)] {
            let what = format!("{theme:?}, new work: {changes}, the closing fails late: {late}");
            let (mut h, host, now) = undone(theme, true);
            *host.write_error.lock().unwrap() = Some("The server is gone.".into());
            add_schema(&mut h, "books");
            h.state_mut().request_quit();
            h.run_steps(3);
            cannot_write(&h, "The server is gone.", &what);
            close_without_writing(&mut h);
            let closing = host.closings.lock().unwrap().pop().unwrap();
            if late {
                now.fetch_add(10, SeqCst);
                h.run_steps(3);
                assert_eq!(h.state().ask, asked_unsaved(LIBRARY), "{what}: not waited for any longer");
            }
            closing.send(Err("why".into())).unwrap();
            h.run_steps(4);
            assert_eq!(h.state().ask, asked_unsaved(LIBRARY), "{what}: the next one");
            assert!(h.state().project.as_ref().unwrap().path.ends_with(LIBRARY), "{what}: which shows");
            if changes {
                let work = h.state_mut().tabs[0].parked.as_mut().unwrap().session.as_mut().unwrap();
                work.execute("sketch.package.add", &serde_json::json!({ "name": "later" })).unwrap();
                click_id(&mut h, "close-ask.discard");
                h.run_steps(2);
                host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
                h.run_steps(4);
                assert_eq!(h.state().ask, asked_unsaved(COMMERCE), "{what}");
            } else {
                click_id(&mut h, "close-ask.cancel");
                h.run_steps(3);
                assert!(!h.state().quitting() && h.state().ask.is_none() && h.state().tabs.len() == 2, "{what}: called off");
                h.state_mut().request_quit();
                h.run_steps(3);
                cannot_write(&h, "The server is gone.", &what);
            }
        }
    });
}

/// A name typed in one project while quitting waits for another is kept when the question comes, before which it lets
/// go of its field: it is in its project, which is asked about too.
#[test]
fn a_name_typed_while_quitting_waits_for_another_project_is_kept() {
    in_both_appearances(|theme| {
        for fails in [true, false] {
            let what = format!("{theme:?}, the write fails: {fails}");
            let (mut h, host, now) = undone(theme, false);
            add_schema(&mut h, "kept");
            let model = Some(rows_now(&h));
            h.state_mut().session.as_mut().unwrap().undo().unwrap();
            h.state_mut().open_project(crate::Opened { name: "Library".into(), path: LIBRARY.into(), model, ..Default::default() });
            h.run_steps(3);
            h.state_mut().request_quit();
            h.run_steps(3);
            waits(&h, &what);
            let session = h.state_mut().session.as_mut().unwrap();
            let kept = session.doc().alive().find(|o| archforge_core::name_of(session.doc(), *o) == "kept").unwrap();
            let id = session.doc().uuid(kept).unwrap().to_string();
            session.execute("view.select", &serde_json::json!({ "ids": [id] })).unwrap();
            h.state_mut().explorer.focused = true;
            key(&mut h, egui::Key::F2, egui::Modifiers::NONE);
            h.run_steps(2);
            h.event(egui::Event::Text(" too".into()));
            h.run_steps(2);
            waits(&h, &what);
            assert_eq!(h.state().explorer.rename.as_ref().map(|r| r.text.as_str()), Some("kept too"), "{what}");
            if fails {
                *host.write_error.lock().unwrap() = Some("The server is gone.".into());
                h.run_steps(4);
                cannot_write(&h, "The server is gone.", &what);
                close_without_writing(&mut h);
                host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
            } else {
                now.fetch_add(10, SeqCst);
            }
            h.run_steps(4);
            assert_eq!(h.state().ask, asked_unsaved(LIBRARY), "{what}");
            assert!(schema_names(&h).contains(&"kept too".to_string()), "{what}: {:?}", schema_names(&h));
        }
    });
}

/// The list of versions and branches, opened while quitting waits, takes the keyboard back in each frame. It holds
/// quitting up no longer than what is waited for, and no question either.
#[test]
fn quitting_goes_on_while_the_version_list_is_open() {
    in_both_appearances(|theme| {
        for arrives in [true, false] {
            let what = format!("{theme:?}, the work arrives: {arrives}");
            let (mut h, host, now) = undone(theme, false);
            h.state_mut().request_quit();
            h.run_steps(3);
            click_id(&mut h, "workspace.header.version");
            h.run_steps(3);
            assert!(crate::edit_menu::on_field(h.state()), "{what}");
            waits(&h, &what);
            if arrives {
                host.waits.store(false, SeqCst);
                h.run_steps(4);
                assert!(h.state().quit_confirmed() && h.state().ask.is_none(), "{what}: {:?}", h.state().ask);
            } else {
                now.fetch_add(10, SeqCst);
                h.run_steps(4);
                cannot_write(&h, "Writing them takes longer than 10 seconds.", &what);
            }
        }
    });
}

/// Every project is looked at anew after each answer: one that cannot be written, or gets work, while quitting asks
/// about another one is asked about next.
#[test]
fn quitting_asks_about_a_project_that_changes_during_another_question() {
    in_both_appearances(|theme| {
        for refused in [true, false] {
            let what = format!("{theme:?}, refused: {refused}");
            let (mut h, host, _) = undone(theme, true);
            host.waits.store(refused, SeqCst);
            add_schema(&mut h, "books");
            h.state_mut().request_quit();
            h.run_steps(3);
            assert_eq!(h.state().ask, asked_unsaved(LIBRARY), "{what}");
            if refused {
                host.outside.store(true, SeqCst);
            } else {
                let work = h.state_mut().tabs[0].parked.as_mut().unwrap().session.as_mut().unwrap();
                work.execute("sketch.package.add", &serde_json::json!({ "name": "later" })).unwrap();
            }
            click_id(&mut h, "close-ask.discard");
            h.run_steps(2);
            host.closings.lock().unwrap().pop().unwrap().send(Ok(())).unwrap();
            h.run_steps(4);
            if refused {
                cannot_write(&h, &format!("{STOPPED} {NEXT}"), &what);
            } else {
                assert_eq!(h.state().ask, asked_unsaved(COMMERCE), "{what}");
            }
        }
    });
}

/// A quit that waited for a hold that failed says that first. What is on its way is waited for after that.
#[test]
fn quitting_after_a_failed_hold_still_says_so_first() {
    in_both_appearances(|theme| {
        let (mut h, host, _) = undone(theme, false);
        through_hold(&mut h, &host, Shell::request_quit, Shell::fail_hold);
        assert!(matches!(h.state().ask, Some(Ask::HoldFailed { .. })), "{theme:?}: {:?}", h.state().ask);
        click_id(&mut h, "close-ask.go-on");
        h.run_steps(3);
        waits(&h, &format!("{theme:?}"));
        host.waits.store(false, SeqCst);
        h.run_steps(2);
        assert!(h.state().quit_confirmed(), "{theme:?}");
    });
}

/// A closing that is refused while another project is held, with a quit waiting for the same hold: quitting hands
/// over what that project may be without first, whichever of the two came first.
#[test]
fn quitting_hands_over_what_a_refused_closing_may_have_dropped() {
    in_both_appearances(|theme| {
        for quit_first in [true, false] {
            let what = format!("{theme:?}, the quit first: {quit_first}");
            let (mut h, host, _) = undone(theme, true);
            host.waits.store(false, SeqCst);
            h.state_mut().close_tab(0);
            h.run_steps(2);
            let of = || host.written.lock().unwrap().iter().filter(|w| w.0.ends_with(COMMERCE)).count();
            let before = of();
            h.state_mut().begin_hold().unwrap();
            let quit = |h: &mut Harness<'static, Shell>| {
                h.state_mut().request_quit();
                h.run_steps(2);
            };
            if quit_first {
                quit(&mut h);
            }
            host.closings.lock().unwrap().pop().unwrap().send(Err("why".into())).unwrap();
            h.run_steps(2);
            if !quit_first {
                quit(&mut h);
            }
            assert_eq!((of(), h.state().quit_confirmed()), (before, false), "{what}");
            // The host tells of it from the moment it has it, and not before: quitting must not look first.
            host.slow.store(true, SeqCst);
            h.state_mut().end_hold();
            h.run_steps(4);
            assert_eq!(of(), before + 1, "{what}");
            waits(&h, &what);
        }
    });
}

/// Why a closing failed is old news once a save has worked, also one that ends while another project shows: the
/// status bar says that the project is saved, and closing it asks nothing.
#[test]
fn a_save_that_works_takes_back_why_a_closing_failed() {
    in_both_appearances(|theme| {
        for behind in [false, true] {
            let what = format!("{theme:?}, behind another project: {behind}");
            let (mut h, host, _) = work_and_earlier();
            h.state_mut().state.theme = theme;
            h.run_steps(2);
            let said = |h: &Harness<'static, Shell>| painted_has(h, "The project could not be closed: why, in the host's words");
            click_id(&mut h, CLOSE);
            h.run_steps(2);
            click_id(&mut h, "close-ask.discard");
            h.run_steps(2);
            host.closings.lock().unwrap().pop().unwrap().send(Err("why, in the host's words".into())).unwrap();
            h.run_steps(3);
            assert!(said(&h), "{what}: {:?}", painted(&h));
            h.state_mut().save();
            h.run_steps(2);
            if behind {
                h.state_mut().open_project(crate::Opened { name: "Library".into(), path: LIBRARY.into(), ..Default::default() });
                h.run_steps(2);
            }
            host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
            h.run_steps(3);
            if behind {
                h.state_mut().activate(0);
                h.run_steps(3);
            }
            assert!(!said(&h) && painted_has(&h, "Saved"), "{what}: {:?}", painted(&h));
            click_id(&mut h, CLOSE);
            h.run_steps(2);
            assert!(h.state().ask.is_none() && host.closed.lock().unwrap().len() == 1, "{what}: {:?}", h.state().ask);
        }
    });
}
