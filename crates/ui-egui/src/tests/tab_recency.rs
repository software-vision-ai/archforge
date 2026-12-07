//! The canvas's tabs by recency (399-G), which a source action on Effective contents reads to
//! reuse the most recently active tab that shows the source: the tab shown first, then the others
//! as they were last left, whatever the strip's order, kept through tabs opened, switched, closed
//! and gone with their diagram, and with the project while it is parked.

use archforge_mof::Uuid;
use archforge_shell_api::source_destination::{Destination, Origin, source_destination};

use super::*;

/// The open tabs, the most recently active first.
fn recency(h: &Harness<'static, Shell>) -> Vec<Uuid> {
    h.state().canvas.tabs_by_recency()
}

/// Opens `d` as the explorers do.
fn open(h: &mut Harness<'static, Shell>, d: Uuid) {
    crate::canvas::open(h.state_mut(), d);
    h.run();
}

/// A, B and C opened in turn come by recency C, B, A, the strip A, B, C. Choosing A in the strip
/// puts it first; C closed behind it drops out; C opened again is first; C closed while shown hands
/// over to B, the tab before it in the strip, and A, left after B, follows.
#[test]
fn tabs_go_by_recency_as_they_open_switch_and_close() {
    let (mut h, [a, b, c]) = three_sketch_diagrams(ThemeKind::Light);
    for d in [a, b, c] {
        open(&mut h, d);
    }
    assert_eq!((h.state().canvas.tabs.clone(), recency(&h)), (vec![a, b, c], vec![c, b, a]), "opened in turn");
    click_id(&mut h, &format!("workspace.tabs.{a}"));
    assert_eq!(recency(&h), [a, c, b], "A chosen in the strip");
    click_id(&mut h, &format!("workspace.tabs.{c}.close"));
    assert_eq!(recency(&h), [a, b], "C closed behind A");
    open(&mut h, c);
    assert_eq!(recency(&h), [c, a, b], "C opened again");
    click_id(&mut h, &format!("workspace.tabs.{c}.close"));
    assert_eq!((h.state().canvas.active, recency(&h)), (Some(b), vec![b, a]), "C closed while shown: B takes over");
}

/// The tabs a project opens with, as the shell resumes them (the one it showed opened, then the
/// strip set): B, the one shown, first, then those not shown since in the strip's order; C chosen
/// goes before them.
#[test]
fn tabs_a_project_opens_with_follow_in_the_strips_order() {
    let (mut h, [a, b, c]) = three_sketch_diagrams(ThemeKind::Light);
    open(&mut h, b);
    h.state_mut().canvas.tabs = vec![a, b, c];
    h.run();
    assert_eq!(recency(&h), [b, a, c]);
    click_id(&mut h, &format!("workspace.tabs.{c}"));
    assert_eq!(recency(&h), [c, b, a]);
}

/// The tab shown, B, gone with its diagram: C, the last in the strip, takes over, and A follows.
#[test]
fn a_tab_gone_with_its_diagram_drops_out_of_the_recency() {
    let (mut h, [a, b, c]) = three_sketch_diagrams(ThemeKind::Light);
    for d in [a, b, c, b] {
        open(&mut h, d);
    }
    assert_eq!(recency(&h), [b, c, a]);
    h.state_mut().session.as_mut().unwrap().execute("diagram.remove", &serde_json::json!({ "diagram": b.to_string() })).unwrap();
    h.run();
    assert_eq!(recency(&h), [c, a]);
}

/// A project parked while another shows, by opening it or by Home, comes back with its tabs in the
/// recency it was left with; the other project's tabs are its own.
#[test]
fn a_parked_project_keeps_its_tabs_recency() {
    let (mut h, [a, b, c]) = three_sketch_diagrams(ThemeKind::Light);
    for d in [a, b, c, a] {
        open(&mut h, d);
    }
    assert_eq!(recency(&h), [a, c, b]);
    h.state_mut().open_project(crate::Opened { name: "Other".into(), path: "/tmp/Other.archforge".into(), ..Default::default() });
    h.run_steps(3);
    assert_eq!(recency(&h), [], "the other project has no tabs");
    h.state_mut().activate(0);
    h.run_steps(3);
    assert_eq!(recency(&h), [a, c, b], "back from the other project");
    h.state_mut().go_home();
    h.run_steps(3);
    h.state_mut().activate(0);
    h.run_steps(3);
    assert_eq!(recency(&h), [a, c, b], "back from Home");
}

/// A source that A and B show, its action taken on C: the tab of the two last active is where it
/// goes, as the strip's choices change it, never C's own.
#[test]
fn a_source_goes_to_the_most_recently_active_of_several_open_tabs() {
    let (mut h, [a, b, c]) = three_sketch_diagrams(ThemeKind::Light);
    let goes = |h: &Harness<'static, Shell>| source_destination(&Origin { tab: c, read: 1, shown: 1 }, &recency(h), None, &[a, b, c]);
    for d in [a, b, c] {
        open(&mut h, d);
    }
    assert_eq!(goes(&h), Destination::Focus(b), "B left last");
    for d in [a, c] {
        click_id(&mut h, &format!("workspace.tabs.{d}"));
    }
    assert_eq!(goes(&h), Destination::Focus(a), "A left last");
}
