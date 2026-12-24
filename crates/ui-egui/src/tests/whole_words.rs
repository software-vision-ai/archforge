//! A long reason, such as how to take a merge back with the commands for it, is read whole at each
//! place that says why a project or a branch did not open, and its commands can be copied (AR-995).

use super::*;
use crate::BranchNotice;
use crate::close_ask::Ask;

/// Why a branch with a merge that may have lost something does not open, as the host says it.
fn why() -> String {
    let hash = "0123456789abcdefghijklmnopqrstuv";
    let kept: Vec<String> = ["aaaaaaaa", "bbbbbbbb", "cccccccc"].iter().map(|k| format!("dolt branch kept-{k} {hash}")).collect();
    let goes = [hash; 12].join(", ");
    format!(
        "two branches in it were merged after they had merged each other before, and both had changed Order, Customer and others. The merge \
         may have lost something. If you take it back, 12 versions and unsaved work since then go with it. The manual says how to keep \
         them. To take it back, run these commands in the project's database folder, in this order. Run them one at a time, and stop when one \
         reports an error.\n{}\ndolt --branch=\"Contact details\" reset --hard {hash}\nThat takes the branch back to before the merge \
         {hash}.\nWhat goes with it: {goes}.\nThen go on with one of these branches and make there \
         again what only the others have. Do not merge them with each other again.",
        kept.join("\n")
    )
}

/// The words that end with `end` as laid out in more than a row, and the part of the window they are
/// seen through; none when they are not there or a row of them is left out.
fn laid_out(h: &Harness<'static, Shell>, end: &str) -> Option<(egui::Rect, egui::Rect)> {
    h.output().shapes.iter().find_map(|c| match &c.shape {
        egui::Shape::Text(t) if t.galley.text().contains(end) && t.galley.rows.len() > 1 && !t.galley.elided => {
            Some((egui::Rect::from_min_size(t.pos, t.galley.size()), c.clip_rect))
        }
        _ => None,
    })
}

/// Asserts that every row of the words that end with `end` can be brought into the window: their first
/// row shows, and the wheel over the middle of what shows of them brings the last.
fn read_whole(h: &mut Harness<'static, Shell>, end: &str, case: &str) {
    let window = h.ctx.content_rect();
    let seen = |h: &Harness<'static, Shell>| {
        let (all, through) = laid_out(h, end).unwrap_or_else(|| panic!("{case}: not whole, {:?}", painted(h)));
        (all, through.intersect(window))
    };
    let (all, through) = seen(h);
    assert!(through.top() <= all.top() + 1.0 && through.bottom() > all.top() + 12.0, "{case}: the first row, {all:?} through {through:?}");
    let at = all.intersect(through).center();
    wheel(h, at, -20_000.0);
    let (all, through) = seen(h);
    assert!(through.bottom() + 1.0 >= all.bottom(), "{case}: the last row, {all:?} through {through:?}");
    wheel(h, at, 20_000.0);
}

/// In the words that end with `end`: where character `more` of `on` is drawn, brought into sight, the
/// part of the window they are seen through, and the whole line `on` is in.
fn found(h: &mut Harness<'static, Shell>, end: &str, on: &str, more: usize, case: &str) -> (egui::Pos2, egui::Rect, String) {
    let find = |h: &Harness<'static, Shell>| {
        let drawn = h.output().shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text().contains(end) && t.galley.rows.len() > 1 => {
                let words = t.galley.text();
                let from = words.find(on)?;
                let start = words[..from].rfind('\n').map_or(0, |n| n + 1);
                let cursor = egui::text::CCursor::new(egui::text::CharIndex(words[..from].chars().count() + more));
                let at = t.pos + t.galley.pos_from_cursor(cursor).center().to_vec2();
                Some((at, c.clip_rect.intersect(h.ctx.content_rect()), words[start..].lines().next()?.to_string()))
            }
            _ => None,
        });
        drawn.unwrap_or_else(|| panic!("{case}: no {on}"))
    };
    let (at, through, _) = find(h);
    if !through.shrink(4.0).contains(at) {
        wheel(h, through.center(), through.center().y - at.y);
    }
    let (at, through, line) = find(h);
    assert!(through.contains(at), "{case}: {on} at {at:?} is not in {through:?}");
    (at, through, line)
}

/// Copies what is selected, and gives what was put on the clipboard.
fn copied(h: &mut Harness<'static, Shell>) -> Vec<String> {
    h.event(egui::Event::Copy);
    let mut put = Vec::new();
    for _ in 0..3 {
        h.step();
        put.extend(h.output().platform_output.commands.iter().filter_map(|c| match c {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        }));
    }
    put
}

/// Three clicks on a word of a command, in the words that end with `end`, select the whole command, and
/// copying puts that on the clipboard and nothing else.
fn commands_are_copied(h: &mut Harness<'static, Shell>, end: &str, case: &str) {
    for on in ["kept-aaaaaaaa", "reset"] {
        let line = copied_by_three_clicks(h, end, on, case);
        assert!(line.starts_with("dolt "), "{case}: {line}");
    }
}

/// What three clicks on `on` and copying put on the clipboard, which is the whole line `on` is in.
fn copied_by_three_clicks(h: &mut Harness<'static, Shell>, end: &str, on: &str, case: &str) -> String {
    let (at, through, line) = found(h, end, on, 2, case);
    h.event(egui::Event::PointerMoved(at));
    h.step();
    // A press and its release in one frame: the harness gives an event of its own a frame, and
    // two of its frames are longer than a double click may take.
    for _ in 0..3 {
        h.input_mut().events.extend([true, false].map(|pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }));
        h.step();
    }
    assert_eq!(copied(h), [line.as_str()], "{case}: {on}");
    wheel(h, through.center(), 20_000.0);
    line
}

const END: &str = "each other again.";
const SIZES: [egui::Vec2; 3] = [egui::vec2(1600.0, 1120.0), egui::vec2(1024.0, 640.0), egui::vec2(900.0, 420.0)];

/// The toast of a refused step, over a diagram and over the empty centre, and its commands can be
/// copied. The wheel over it leaves the canvas where it is, and moves the canvas over a toast that shows
/// its words whole, as before.
#[test]
fn a_refused_steps_toast_is_read_whole() {
    in_both_appearances(|theme| {
        for size in SIZES {
            for diagram in [false, true] {
                let case = format!("{theme:?} {size:?} diagram {diagram}");
                let (mut h, _host) = saving_harness(Some(commerce()), None);
                h.state_mut().state.theme = theme;
                h.set_size(size);
                if diagram {
                    let id = version_chip::add_diagram(&mut h, "Alpha");
                    version_chip::show_diagram(&mut h, id);
                }
                h.state_mut().canvas.say_refused_step(Some(why()));
                h.run_steps(3);
                let pan = h.state().canvas.pan;
                read_whole(&mut h, END, &case);
                commands_are_copied(&mut h, END, &case);
                assert_eq!(h.state().canvas.pan, pan, "{case}: the canvas stays");
                if diagram {
                    h.state_mut().canvas.say_refused_step(Some("Finish or cancel your edit first.".into()));
                    h.run_steps(3);
                    let at = rect_of(&h, "workspace.canvas.notice").center();
                    wheel(&mut h, at, -40.0);
                    assert_ne!(h.state().canvas.pan, pan, "{case}: a short one leaves the wheel to the canvas");
                }
            }
        }
    });
}

/// Another project that does not open is said whole over the project shown, until the card is closed
/// or another opening starts; a reason the status bar has room for needs no card.
#[test]
fn a_failed_opening_is_read_whole_in_the_workspace() {
    in_both_appearances(|theme| {
        for size in SIZES {
            let case = format!("{theme:?} {size:?}");
            let (mut h, _host) = saving_harness(Some(commerce()), None);
            h.state_mut().state.theme = theme;
            h.set_size(size);
            h.state_mut().open_error = Some("no".into());
            h.run_steps(3);
            assert!(!has_id(&h, "workspace.notice"), "{case}: a short reason");
            h.state_mut().open_error = Some(why());
            h.run_steps(3);
            read_whole(&mut h, END, &case);
            commands_are_copied(&mut h, END, &case);
            assert!(has_id(&h, "workspace.notice"), "{case}: a press on its words leaves the card");
            assert_eq!(crate::testing::said(&h, "workspace.notice.close").map(|s| s.0).as_deref(), Some("Close"), "{case}");
            click_id(&mut h, "workspace.notice.close");
            h.run_steps(2);
            assert!(!has_id(&h, "workspace.notice") && h.state().open_error.is_none(), "{case}: closed");
        }
    });
}

/// Why a project did not open on its branch is said whole. Closed, it stays closed, on another tab and
/// back too, and the status bar still says it.
#[test]
fn why_a_project_is_not_on_its_branch_is_read_whole() {
    in_both_appearances(|theme| {
        for size in SIZES {
            let case = format!("{theme:?} {size:?}");
            let notice = BranchNotice::CannotOpen { name: "topic".into(), why: why() };
            let (mut h, _host) = saving_harness(Some(crate::Opened { notice: Some(notice.clone()), ..commerce() }), None);
            h.state_mut().state.theme = theme;
            h.set_size(size);
            h.run_steps(3);
            read_whole(&mut h, END, &case);
            // A step refused meanwhile is said first, at that place.
            h.state_mut().canvas.say_refused_step(Some("Finish or cancel your edit first.".into()));
            h.run_steps(2);
            assert!(!has_id(&h, "workspace.notice"), "{case}: one card at a time");
            h.state_mut().canvas.say_refused_step(None);
            h.run_steps(2);
            click_id(&mut h, "workspace.notice.close");
            h.run_steps(2);
            let closed = |h: &Harness<'static, Shell>| !has_id(h, "workspace.notice") && h.state().project.as_ref().unwrap().notice.is_some();
            assert!(closed(&h), "{case}: closed");
            let first = h.state().active.unwrap();
            h.state_mut().open_project(crate::Opened { path: "/tmp/other.archforge".into(), name: "other".into(), ..Default::default() });
            h.run_steps(2);
            h.state_mut().activate(first);
            h.run_steps(2);
            assert!(closed(&h), "{case}: on coming back too");
        }
    });
}

/// The dialogs: a switch that failed, and a new branch refused.
#[test]
fn a_refused_branch_or_switch_is_read_whole_in_its_dialog() {
    in_both_appearances(|theme| {
        for size in SIZES {
            let (mut h, host, _) = work_and_earlier();
            h.state_mut().state.theme = theme;
            h.set_size(size);
            *host.branch_now.lock().unwrap() = Some("main".to_string());
            h.state_mut().ask_switch_branch("elsewhere".to_string()).unwrap();
            h.run_steps(2);
            click_id(&mut h, "switch-ask.switch");
            h.run_steps(4);
            host.switches.lock().unwrap().remove(0).check.send(Err(why().into())).unwrap();
            h.run_steps(4);
            read_whole(&mut h, "your work is unchanged.", &format!("{theme:?} {size:?} switch"));
            commands_are_copied(&mut h, "your work is unchanged.", &format!("{theme:?} {size:?} switch"));
            click_id(&mut h, "switch-ask.close");
            h.run_steps(2);
            assert!(h.state().ask.is_none(), "{theme:?} {size:?}: its button is in the window");

            let (mut h, host) = branches::naming(theme, "Fresh");
            h.set_size(size);
            h.run_steps(2);
            branches::create(&mut h, &host);
            host.branch_makes.lock().unwrap().remove(0).1.send(Err(crate::BranchRefused::Failed(why()))).unwrap();
            h.run_steps(4);
            assert!(matches!(h.state().ask, Some(Ask::Branch { .. })), "{theme:?} {size:?}");
            read_whole(&mut h, END, &format!("{theme:?} {size:?} new branch"));
            commands_are_copied(&mut h, END, &format!("{theme:?} {size:?} new branch"));
            click_id(&mut h, "branch-ask.cancel");
            h.run_steps(2);
            assert!(h.state().ask.is_none(), "{theme:?} {size:?}: its button is in the window");
        }
    });
}

/// The command that gives an unfinished merge up is the last line of its message. In the dialogs and on
/// the cards three clicks copy it alone: what the switch dialog adds, in each of its three endings,
/// starts a line of its own, in every language (AR-995).
#[test]
fn a_command_at_the_end_of_a_message_is_copied_alone() {
    const COMMAND: &str = "dolt --branch=main merge --abort";
    let why = || {
        format!(
            "The project stayed on its branch: a merge in it is not finished. Finish it, or give it up with this command in the project's \
             database folder:\n{COMMAND}"
        )
    };
    let alone =
        |h: &mut Harness<'static, Shell>, case: &str| assert_eq!(copied_by_three_clicks(h, "--abort", "merge --abort", case), COMMAND, "{case}");

    // No face here draws Japanese or Chinese, so their words are looked at below.
    for language in crate::i18n::LANGUAGES.iter().filter(|l| !["ja", "zh-Hans"].contains(&l.code)) {
        for (answer, saved, refused) in [("switch-ask.switch", false, false), ("switch-ask.save", true, false), ("switch-ask.switch", false, true)] {
            let case = format!("{}, saved {saved}, refused {refused}", language.code);
            let (mut h, host, _) = work_and_earlier();
            h.state_mut().state.language = language.code.into();
            *host.branch_now.lock().unwrap() = Some("feature".to_string());
            h.state_mut().ask_switch_branch("main".to_string()).unwrap();
            h.run_steps(2);
            if refused {
                *host.write_error.lock().unwrap() = Some("No rows.".into());
            }
            click_id(&mut h, answer);
            h.run_steps(4);
            if saved {
                host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
                h.run_steps(6);
            }
            host.switches.lock().unwrap().remove(0).check.send(Err(why().into())).unwrap();
            h.run_steps(4);
            assert!(matches!(&h.state().ask, Some(Ask::Switch { .. })) && painted_has(&h, "feature"), "{case}: {:?}", painted(&h));
            alone(&mut h, &case);
        }
    }
    for code in ["ja", "zh-Hans"] {
        crate::i18n::set_language(code);
        for template in [
            crate::i18n::tr("{why} You are still on {branch} and your work is unchanged."),
            crate::i18n::tr("{why} You are still on {branch}. Your work is saved."),
            crate::i18n::tr("{why} Your work could not be kept, so the switch was not made. You are still on {branch}."),
        ] {
            let said = crate::i18n::fmt(&crate::switch_ask::apart(template.clone(), &why()), &[("why", &why())]);
            assert!(!template.is_ascii() && said.lines().count() == 3 && said.lines().nth(1) == Some(COMMAND), "{code}: {said}");
        }
    }
    crate::i18n::set_language("en");

    let (mut h, host) = branches::naming(ThemeKind::Light, "Fresh");
    branches::create(&mut h, &host);
    host.branch_makes.lock().unwrap().remove(0).1.send(Err(crate::BranchRefused::Failed(why()))).unwrap();
    h.run_steps(4);
    alone(&mut h, "a new branch");

    let (mut h, _host) = saving_harness(Some(commerce()), None);
    h.state_mut().open_error = Some(why());
    h.run_steps(3);
    alone(&mut h, "another project");

    let notice = BranchNotice::CannotOpen { name: "topic".into(), why: why() };
    let (mut h, _host) = saving_harness(Some(crate::Opened { notice: Some(notice), ..commerce() }), None);
    h.run_steps(3);
    alone(&mut h, "the branch it was on");

    let (mut h, _) = home_at_its_foot(ThemeKind::Light, crate::state::RecentView::List, SIZES[0]);
    h.state_mut().open_error = Some(why());
    h.run_steps(2);
    alone(&mut h, "Home");
}

/// A switch, a new branch and a step that fail once more with the same words are said from the first
/// row again, wherever the words were scrolled to before.
#[test]
fn what_fails_once_more_is_said_from_its_first_row() {
    let starts = |h: &Harness<'static, Shell>, end: &str, case: &str| {
        let (all, through) = laid_out(h, end).unwrap_or_else(|| panic!("{case}: {:?}", painted(h)));
        (all.top() - through.top()).abs() < 24.0 && all.bottom() > through.bottom()
    };
    let to_the_end = |h: &mut Harness<'static, Shell>, end: &str, case: &str| {
        assert!(starts(h, end, case), "{case}: the first time");
        let (all, through) = laid_out(h, end).unwrap();
        wheel(h, all.intersect(through).center(), -20_000.0);
        assert!(!starts(h, end, case), "{case}: scrolled");
    };
    let size = egui::vec2(900.0, 420.0);
    let (mut h, host, _) = work_and_earlier();
    h.set_size(size);
    *host.branch_now.lock().unwrap() = Some("main".to_string());
    for again in [false, true] {
        h.state_mut().ask_switch_branch("elsewhere".to_string()).unwrap();
        h.run_steps(2);
        click_id(&mut h, "switch-ask.switch");
        h.run_steps(4);
        host.switches.lock().unwrap().remove(0).check.send(Err(why().into())).unwrap();
        h.run_steps(4);
        to_the_end(&mut h, "your work is unchanged.", &format!("a switch, again {again}"));
        click_id(&mut h, "switch-ask.close");
        h.run_steps(2);
    }

    let (mut h, host) = branches::naming(ThemeKind::Light, "Fresh");
    h.set_size(size);
    h.run_steps(2);
    for again in [false, true] {
        branches::create(&mut h, &host);
        host.branch_makes.lock().unwrap().remove(0).1.send(Err(crate::BranchRefused::Failed(why()))).unwrap();
        h.run_steps(4);
        to_the_end(&mut h, END, &format!("a new branch, again {again}"));
    }

    let (mut h, _host) = saving_harness(Some(commerce()), None);
    h.set_size(size);
    for again in [false, true] {
        h.state_mut().canvas.say_refused_step(Some(why()));
        h.run_steps(3);
        to_the_end(&mut h, END, &format!("a step, again {again}"));
    }
}

/// Home's card: a command is copied with three clicks, and a part of the words with a drag over them.
/// Neither moves the card or opens a project under it.
#[test]
fn the_commands_on_homes_card_are_copied() {
    in_both_appearances(|theme| {
        for size in SIZES {
            let case = format!("{theme:?} {size:?}");
            let (mut h, _) = home_at_its_foot(theme, crate::state::RecentView::List, size);
            h.state_mut().open_error = Some(why());
            h.run_steps(2);
            commands_are_copied(&mut h, END, &case);
            let card = rect_of(&h, "home.notice");
            let start = found(&mut h, END, "reset", 0, &case).0;
            let end = found(&mut h, END, "--hard", "--hard".len(), &case).0;
            assert!((end.y - start.y).abs() < 1.0, "{case}: both on one row, which was in sight");
            for (at, pressed) in [(start, true), (end, false)] {
                h.event(egui::Event::PointerMoved(at));
                h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
                h.step();
            }
            assert_eq!(copied(&mut h), ["reset --hard"], "{case}: by a drag");
            assert!(rect_of(&h, "home.notice") == card && h.state().project.is_none(), "{case}: the card stays");
        }
    });
}
