use archforge_mof::Uuid;
use archforge_shell_api::source_destination::{Destination, Origin, source_destination};

use super::*;

fn recency(h: &Harness<'static, Shell>) -> Vec<Uuid> {
    h.state().canvas.tabs_by_recency()
}

fn open(h: &mut Harness<'static, Shell>, d: Uuid) {
    crate::canvas::open(h.state_mut(), d);
    h.run();
}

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
