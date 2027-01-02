use archforge_notations::differences::Area;
use egui_kittest::kittest::Queryable;

use super::*;

pub(super) fn history() -> Vec<archforge_ui_egui::VersionEntry> {
    let mut newest = version_row("c3", Some("Payment methods split out"), (Some("Dejan"), false), "2026-11-07T16:15:00Z");
    let mut middle = version_row("c2", Some("First classes"), (None, false), "2026-11-07T08:20:00Z");
    let first = version_row("c1", None, (None, false), "2026-11-06T15:05:00Z");
    (newest.previous, middle.previous) = (Some("c2".into()), Some("c1".into()));
    vec![newest, middle, first]
}

fn tap(h: &mut Harness<'static, Shell>, id: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
}

pub(super) fn frames_until(h: &mut Harness<'static, Shell>, done: impl Fn(&Harness<'static, Shell>) -> bool) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !done(h) {
        assert!(std::time::Instant::now() < until, "still waiting");
        h.run_steps(1);
    }
    h.run_steps(1);
}

pub(super) fn list_still(h: &mut Harness<'static, Shell>) {
    h.run_steps(2);
    frames_until(h, |h| !archforge_ui_egui::testing::comparing(h.state()));
}

const BEFORE: &str = "workspace.change-view.before";

fn edit(h: &mut Harness<'static, Shell>, cmd: &str, args: serde_json::Value) -> String {
    h.state_mut().session.as_mut().unwrap().execute(cmd, &args).unwrap().value["id"].as_str().unwrap_or_default().to_string()
}

#[test]
fn a_uml_diagrams_two_sides_draw_its_kinds_own_figures() {
    in_both_appearances(|theme| {
        let (mut h, host) = versions_panel(theme);
        let sales = edit(&mut h, "uml.package.add", serde_json::json!({ "name": "Sales" }));
        let class = |h: &mut _, name: &str| edit(h, "uml.class.add", serde_json::json!({ "package": sales, "name": name }));
        let (party, customer, fresh) = (class(&mut h, "Party"), class(&mut h, "Customer"), class(&mut h, "Fresh"));
        let diagram =
            edit(&mut h, "diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Billing" }));
        let place = |h: &mut _, e: &str, x: i32, y: i32| {
            edit(h, "diagram.place", serde_json::json!({ "diagram": diagram, "element": e, "x": x, "y": y, "width": 200, "height": 120 }))
        };
        place(&mut h, &party, 0, 0);
        place(&mut h, &customer, 0, 300);
        let g = edit(&mut h, "uml.generalization.add", serde_json::json!({ "specific": customer, "general": party }));
        edit(&mut h, "diagram.connect-all", serde_json::json!({ "diagram": diagram }));
        let set = edit(&mut h, "uml.generalization-set.add", serde_json::json!({ "generalizations": [g], "name": "Kinds" }));
        versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions: history(), more: false }));
        h.run_steps(2);
        let rows = rows_now(&h);
        answer_read(&mut h, &host, Ok(rows));
        super::compared(&mut h);
        let node = place(&mut h, &fresh, 400, 0);
        list_still(&mut h);
        let row = archforge_ui_egui::testing::changes(h.state()).iter().find(|r| r.area == Area::Diagram && r.id.to_string() == node).unwrap();
        let row = format!("workspace.versions.change.{}.{}", row.id, row.class.0);
        tap(&mut h, &row);
        frames_until(&mut h, |h| !archforge_ui_egui::testing::reading_element(h.state()) && has_id(h, BEFORE));
        for side in ["before", "after"] {
            for id in [
                format!("workspace.change-view.{side}.generalizationSet.{set}"),
                format!("workspace.change-view.{side}.generalizationSet.{set}.line"),
            ] {
                assert!(has_id(&h, &id), "{theme:?}: {id}");
            }
        }
    });
}

#[test]
fn a_comparison_calls_an_actor_added_renamed_or_removed_an_actor() {
    use serde_json::json;
    for (language, word) in [("en", "Actor"), ("de", "Akteur")] {
        in_both_appearances(|theme| {
            let (mut h, host) = versions_panel(theme);
            h.state_mut().state.language = language.into();
            let library = edit(&mut h, "uml.package.add", json!({ "name": "Library" }));
            let [member, guest] = ["Member", "Guest"].map(|name| edit(&mut h, "uml.actor.add", json!({ "package": library, "name": name })));
            versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions: history(), more: false }));
            h.run_steps(2);
            let rows = rows_now(&h);
            answer_read(&mut h, &host, Ok(rows));
            super::compared(&mut h);
            let clerk = edit(&mut h, "uml.actor.add", json!({ "package": library, "name": "Clerk" }));
            edit(&mut h, "uml.actor.rename", json!({ "actor": member, "name": "Reader" }));
            edit(&mut h, "element.remove", json!({ "ids": [guest] }));
            list_still(&mut h);
            for (id, side, name) in [(&clerk, "after", "Clerk"), (&member, "after", "Reader"), (&guest, "before", "Guest")] {
                let row = archforge_ui_egui::testing::changes(h.state()).iter().find(|r| r.id.to_string() == *id).cloned().expect(name);
                archforge_ui_egui::testing::open_change(h.state_mut(), row);
                h.run_steps(2);
                let shown = format!("workspace.change-view.{side}.name");
                frames_until(&mut h, |h| !archforge_ui_egui::testing::reading_element(h.state()) && has_id(h, &shown));
                assert!(h.query_all_by_label_contains(&format!("{word}, {name}")).count() > 0, "{language} {theme:?}: {name}");
            }
        });
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn a_comparison_calls_every_change_of_a_use_case_a_use_case() {
    use serde_json::json;
    for (language, word) in [("en", "Use case"), ("de", "Anwendungsfall")] {
        in_both_appearances(|theme| {
            let (mut h, host) = versions_panel(theme);
            h.state_mut().state.language = language.into();
            let library = edit(&mut h, "uml.package.add", json!({ "name": "Library" }));
            let desk = edit(&mut h, "uml.class.add", json!({ "package": library, "name": "Desk" }));
            let goal = |h: &mut _, name: &str| edit(h, "uml.use-case.add", json!({ "owner": library, "name": name }));
            let [renamed, moved, described, offered, removed] = ["Lend", "Renew", "Return", "Reserve", "Sort"].map(|name| goal(&mut h, name));
            versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions: history(), more: false }));
            h.run_steps(2);
            let rows = rows_now(&h);
            answer_read(&mut h, &host, Ok(rows));
            super::compared(&mut h);
            let added = goal(&mut h, "Pay a fine");
            edit(&mut h, "uml.use-case.rename", json!({ "use_case": renamed, "name": "Lend a book" }));
            edit(&mut h, "uml.use-case.move", json!({ "use_case": moved, "owner": desk }));
            edit(&mut h, "element.describe", json!({ "element": described, "text": "Books come back." }));
            edit(&mut h, "uml.use-case.subject.add", json!({ "use_case": offered, "subject": desk }));
            edit(&mut h, "element.remove", json!({ "ids": [removed] }));
            list_still(&mut h);
            let all = archforge_ui_egui::testing::changes(h.state()).to_vec();
            assert!(!all.iter().any(|r| r.id.to_string() == desk), "{theme:?}: the class it moved into and that offers one is not listed");
            for (id, side, name) in [
                (&added, "after", "Pay a fine"),
                (&renamed, "after", "Lend a book"),
                (&moved, "after", "Renew"),
                (&offered, "after", "Reserve"),
                (&removed, "before", "Sort"),
            ] {
                let rows: Vec<_> = all.iter().filter(|r| r.id.to_string() == *id).cloned().collect();
                let [row] = &rows[..] else { panic!("{language} {theme:?}: {name} once: {rows:?}") };
                archforge_ui_egui::testing::open_change(h.state_mut(), row.clone());
                h.run_steps(2);
                let shown = format!("workspace.change-view.{side}.name");
                frames_until(&mut h, |h| !archforge_ui_egui::testing::reading_element(h.state()) && has_id(h, &shown));
                assert!(h.query_all_by_label_contains(&format!("{word}, {name}")).count() > 0, "{language} {theme:?}: {name}");
            }
            let paths: Vec<Vec<String>> = all.iter().filter(|r| r.name.as_deref() == Some("Books come back.")).map(|r| r.path.clone()).collect();
            assert!(matches!(&paths[..], [path] if path.last().is_some_and(|name| name == "Return")), "{language} {theme:?}: {paths:?}");
        });
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn a_comparison_calls_every_change_of_a_component_a_component() {
    use serde_json::json;
    for (language, word) in [("en", "Component"), ("de", "Komponente")] {
        in_both_appearances(|theme| {
            let (mut h, host) = versions_panel(theme);
            h.state_mut().state.language = language.into();
            let [library, shop] = ["Library", "Shop"].map(|name| edit(&mut h, "uml.package.add", json!({ "name": name })));
            let system = |h: &mut _, name: &str| edit(h, "uml.component.add", json!({ "package": library, "name": name }));
            let [renamed, moved, owns, removed] = ["Kiosk", "Till", "Gate", "Scanner"].map(|name| system(&mut h, name));
            versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions: history(), more: false }));
            h.run_steps(2);
            let rows = rows_now(&h);
            answer_read(&mut h, &host, Ok(rows));
            super::compared(&mut h);
            let added = system(&mut h, "App");
            edit(&mut h, "uml.component.rename", json!({ "component": renamed, "name": "Terminal" }));
            edit(&mut h, "uml.component.move", json!({ "component": moved, "package": shop }));
            let goal = edit(&mut h, "uml.use-case.add", json!({ "owner": owns, "name": "Open at night" }));
            edit(&mut h, "element.remove", json!({ "ids": [removed] }));
            list_still(&mut h);
            let all = archforge_ui_egui::testing::changes(h.state()).to_vec();
            let listed: Vec<String> = all.iter().map(|r| r.id.to_string()).collect();
            assert!(listed.contains(&goal) && ![&owns, &library, &shop].iter().any(|id| listed.contains(id)), "{theme:?}: {all:?}");
            for (id, side, name) in
                [(&added, "after", "App"), (&renamed, "after", "Terminal"), (&moved, "after", "Till"), (&removed, "before", "Scanner")]
            {
                let rows: Vec<_> = all.iter().filter(|r| r.id.to_string() == *id).cloned().collect();
                let [row] = &rows[..] else { panic!("{language} {theme:?}: {name} once: {rows:?}") };
                archforge_ui_egui::testing::open_change(h.state_mut(), row.clone());
                h.run_steps(2);
                let shown = format!("workspace.change-view.{side}.name");
                frames_until(&mut h, |h| !archforge_ui_egui::testing::reading_element(h.state()) && has_id(h, &shown));
                assert!(h.query_all_by_label_contains(&format!("{word}, {name}")).count() > 0, "{language} {theme:?}: {name}");
            }
        });
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn a_comparison_lists_an_actors_move_and_description_under_the_actor() {
    use serde_json::json;
    in_both_appearances(|theme| {
        let (mut h, host) = versions_panel(theme);
        let [library, shop] = ["Library", "Shop"].map(|name| edit(&mut h, "uml.package.add", json!({ "name": name })));
        let member = edit(&mut h, "uml.actor.add", json!({ "package": library, "name": "Member" }));
        versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions: history(), more: false }));
        h.run_steps(2);
        let rows = rows_now(&h);
        answer_read(&mut h, &host, Ok(rows));
        super::compared(&mut h);
        edit(&mut h, "uml.actor.move", json!({ "actor": member, "package": shop }));
        edit(&mut h, "element.describe", json!({ "element": member, "text": "Borrows books." }));
        list_still(&mut h);
        let all = archforge_ui_egui::testing::changes(h.state());
        let listed: Vec<(&str, Vec<&str>)> =
            all.iter().map(|r| (r.name.as_deref().unwrap_or_default(), r.path.iter().skip(2).map(String::as_str).collect())).collect();
        assert_eq!(listed, [("Member", vec!["Shop"]), ("Borrows books.", vec!["Shop", "Member"])], "{theme:?}");
        let row = &all[0];
        assert_eq!((row.id.to_string(), row.kind), (member.clone(), archforge_notations::differences::ChangeKind::Changed), "{theme:?}");
        let row = format!("workspace.versions.change.{}.{}", row.id, row.class.0);
        tap(&mut h, &row);
        frames_until(&mut h, |h| !archforge_ui_egui::testing::reading_element(h.state()) && has_id(h, "workspace.change-view.after.name"));
        let shown = painted(&h);
        for text in ["Library", "Shop", "Borrows books."] {
            assert!(shown.iter().any(|t| t.contains(text)), "{theme:?}: {text} in {shown:?}");
        }
        assert!(h.query_all_by_label_contains("Actor, Member").count() > 0, "{theme:?}");
    });
}

#[test]
fn a_comparison_lists_a_moved_figure_under_its_diagram() {
    use serde_json::json;
    in_both_appearances(|theme| {
        let (mut h, host) = versions_panel(theme);
        let library = edit(&mut h, "uml.package.add", json!({ "name": "Library" }));
        let member = edit(&mut h, "uml.actor.add", json!({ "package": library, "name": "Member" }));
        let guest = edit(&mut h, "uml.actor.add", json!({ "package": library, "name": "Guest" }));
        let [lending, _] = ["Lending", "Returns"].map(|name| {
            let d = edit(&mut h, "diagram.add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": library, "name": name }));
            let nodes = [(&member, 100), (&guest, 500)]
                .map(|(actor, x)| edit(&mut h, "diagram.place", json!({ "diagram": d, "element": actor, "x": x, "y": 100 })));
            nodes[0].clone()
        });
        versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions: history(), more: false }));
        h.run_steps(2);
        let rows = rows_now(&h);
        answer_read(&mut h, &host, Ok(rows));
        super::compared(&mut h);
        edit(&mut h, "diagram.move", json!({ "nodes": [lending], "dx": 0, "dy": 300 }));
        list_still(&mut h);
        let all = archforge_ui_egui::testing::changes(h.state());
        let [row] = all else { panic!("{theme:?}: one change: {all:?}") };
        assert_eq!((row.id.to_string(), row.area), (lending.clone(), Area::Diagram), "{theme:?}");
        assert!(row.path.iter().any(|p| p == "Lending"), "{theme:?}: {row:?}");
        let row = format!("workspace.versions.change.{}.{}", row.id, row.class.0);
        tap(&mut h, &row);
        frames_until(&mut h, |h| !archforge_ui_egui::testing::reading_element(h.state()) && has_id(h, BEFORE));
        let sides = ["before", "after"].map(|side| rect_of(&h, &format!("workspace.change-view.{side}")));
        for (side, at) in ["before", "after"].into_iter().zip(sides) {
            let heads = heads_in(&h, at);
            assert_eq!(heads.len(), 2, "{theme:?}: {side} draws both figures: {heads:?}");
            let level = (heads[0].y - heads[1].y).abs() < 0.5;
            assert_eq!(level, side == "before", "{theme:?}: {side}: {heads:?}");
            for name in ["Member", "Guest"] {
                let shown = text_boxes(&h).into_iter().filter(|(t, r)| t == name && at.contains(r.center())).count();
                assert_eq!(shown, 1, "{theme:?}: {side}: {name} below its figure");
            }
        }
    });
}

#[test]
fn a_comparison_marks_a_notes_link_where_it_is_drawn() {
    use serde_json::json;
    in_both_appearances(|theme| {
        let (mut h, host) = versions_panel(theme);
        let library = edit(&mut h, "uml.package.add", json!({ "name": "Library" }));
        let member = edit(&mut h, "uml.actor.add", json!({ "package": library, "name": "Member of the reading club for the children" }));
        let d = edit(&mut h, "diagram.add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": library, "name": "Lending" }));
        let node = edit(&mut h, "diagram.place", json!({ "diagram": d, "element": member, "x": 100, "y": 100, "width": 172, "height": 107 }));
        let note = edit(&mut h, "diagram.note", json!({ "diagram": d, "text": "Asks", "x": 400, "y": 60 }));
        let [beside, below] = [(400, 60), (100, 400)].map(|(x, y)| {
            let other = edit(&mut h, "diagram.note", json!({ "diagram": d, "text": "Pays", "x": x, "y": y + 160 }));
            edit(&mut h, "diagram.connect", json!({ "diagram": d, "source": node, "target": other }))
        });
        let gone = edit(&mut h, "diagram.connect", json!({ "diagram": d, "source": note, "target": node }));
        versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions: history(), more: false }));
        h.run_steps(2);
        let rows = rows_now(&h);
        answer_read(&mut h, &host, Ok(rows));
        super::compared(&mut h);
        edit(&mut h, "uml.actor.rename", json!({ "actor": member, "name": "Member" }));
        edit(&mut h, "diagram.style", json!({ "ids": [beside, below], "stroke": "#cc0000" }));
        edit(&mut h, "diagram.disconnect", json!({ "edge": gone }));
        list_still(&mut h);
        let row = archforge_ui_egui::testing::changes(h.state()).iter().find(|r| r.area == Area::Diagram).cloned().unwrap();
        tap(&mut h, &format!("workspace.versions.change.{}.{}", row.id, row.class.0));
        frames_until(&mut h, |h| !archforge_ui_egui::testing::reading_element(h.state()) && has_id(h, BEFORE));
        for (side, links) in [("before", 3), ("after", 2)] {
            let at = rect_of(&h, &format!("workspace.change-view.{side}"));
            let (dashes, marks) = dashes_and_marks(&h, at);
            assert_eq!(marks.len(), links, "{theme:?}: {side}: a mark on each link: {marks:?}");
            let (head, radius) = head_in(&h, at);
            let name = rect_of(&h, &format!("workspace.change-view.{side}.node.{node}.name"));
            for [from, to] in marks {
                let at_figure = [from, to].iter().any(|p| super::line_ends::off_the_figure(head, radius / 9.0, *p) < 0.5);
                let at_name = [from, to].iter().any(|p| name.expand(0.5).contains(*p) && !name.shrink(2.0).contains(*p));
                assert!(at_figure || at_name, "{theme:?}: {side}: {from:?} to {to:?}, the head {head:?} and the name {name:?}");
                let (along, far) = ((to - from).normalized(), from.distance(to));
                let on = |p: &egui::Pos2| (*p - from - along * (*p - from).dot(along)).length() < 0.3;
                let mine = dashes.iter().filter(|d| d.iter().all(on)).flatten().map(|p| (*p - from).dot(along));
                let (first, last) = mine.fold((f32::MAX, f32::MIN), |(a, b), s| (a.min(s), b.max(s)));
                assert!(
                    first.abs() < 0.3 && last < far + 0.3 && last > far - 4.3,
                    "{theme:?}: {side}: dashes {first} to {last} of a mark {far} long"
                );
            }
        }
    });
}

#[test]
fn a_comparison_draws_an_ellipse_as_it_was_and_as_it_is() {
    use serde_json::json;
    in_both_appearances(|theme| {
        let (mut h, host) = versions_panel(theme);
        let library = edit(&mut h, "uml.package.add", json!({ "name": "Library" }));
        let desk = edit(&mut h, "uml.class.add", json!({ "package": library, "name": "Desk" }));
        let lend = edit(&mut h, "uml.use-case.add", json!({ "owner": desk, "name": "Lend a book" }));
        let d = edit(&mut h, "diagram.add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": library, "name": "Lending" }));
        let node = edit(&mut h, "diagram.place", json!({ "diagram": d, "element": lend, "x": 100, "y": 100 }));
        let note = edit(&mut h, "diagram.note", json!({ "diagram": d, "text": "Asks", "x": 500, "y": 20 }));
        let link = edit(&mut h, "diagram.connect", json!({ "diagram": d, "source": note, "target": node }));
        versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions: history(), more: false }));
        h.run_steps(2);
        let rows = rows_now(&h);
        answer_read(&mut h, &host, Ok(rows));
        super::compared(&mut h);
        edit(&mut h, "uml.use-case.rename", json!({ "use_case": lend, "name": "Reserve a book" }));
        edit(&mut h, "diagram.resize", json!({ "node": node, "width": 300, "height": 200 }));
        edit(&mut h, "diagram.style", json!({ "ids": [node], "fill": "#112233" }));
        edit(&mut h, "diagram.style", json!({ "ids": [link], "stroke": "#cc0000" }));
        list_still(&mut h);
        let changes = archforge_ui_egui::testing::changes(h.state()).to_vec();
        let named = changes.iter().find(|r| r.id.to_string() == lend).unwrap_or_else(|| panic!("{theme:?}: {changes:?}"));
        assert!(named.path.iter().any(|p| p == "Desk"), "{theme:?}: {named:?}");
        let row = changes.iter().find(|r| r.id.to_string() == node).unwrap_or_else(|| panic!("{theme:?}: {changes:?}"));
        tap(&mut h, &format!("workspace.versions.change.{}.{}", row.id, row.class.0));
        frames_until(&mut h, |h| !archforge_ui_egui::testing::reading_element(h.state()) && has_id(h, BEFORE));
        for (side, name, shape) in [("before", "Lend a book", 240.0 / 92.0), ("after", "Reserve a book", 1.5)] {
            let at = rect_of(&h, &format!("workspace.change-view.{side}"));
            let ellipses = ellipses_in(&h, at);
            let [drawn] = ellipses[..] else { panic!("{theme:?}: {side}: one ellipse, {ellipses:?}") };
            assert!((drawn.width() / drawn.height() - shape).abs() < 0.05, "{theme:?}: {side}: {drawn:?}");
            let said = rect_of(&h, &format!("workspace.change-view.{side}.node.{node}.name"));
            assert!(said.center().distance(drawn.center()) < 1.0, "{theme:?}: {side}: {said:?} in {drawn:?}");
            let shown = text_boxes(&h).into_iter().filter(|(t, r)| t == name && drawn.contains(r.center())).count();
            assert_eq!(shown, 1, "{theme:?}: {side}: {name}");
            let marks = dashes_and_marks(&h, at).1;
            let off = |p: egui::Pos2| (((p - drawn.center()) / (drawn.size() / 2.0)).length() - 1.0).abs();
            assert!(marks.iter().any(|[a, b]| off(*a).min(off(*b)) < 0.02), "{theme:?}: {side}: the link ends on {drawn:?}: {marks:?}");
        }
    });
}

fn ellipses_in(h: &Harness<'static, Shell>, at: egui::Rect) -> Vec<egui::Rect> {
    fn walk(s: &egui::Shape, out: &mut Vec<egui::Rect>) {
        match s {
            egui::Shape::Path(p) if p.closed && p.points.len() > 20 => out.push(egui::Rect::from_points(&p.points)),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut found));
    found.retain(|r| at.contains(r.center()));
    found
}

fn dashes_and_marks(h: &Harness<'static, Shell>, at: egui::Rect) -> (Vec<[egui::Pos2; 2]>, Vec<[egui::Pos2; 2]>) {
    type Lines = Vec<[egui::Pos2; 2]>;
    fn walk(s: &egui::Shape, dashes: &mut Lines, marks: &mut Lines) {
        match s {
            egui::Shape::LineSegment { points, .. } if points[0].distance(points[1]) < 5.1 => dashes.push(*points),
            egui::Shape::Path(p) if !p.closed && p.stroke.width >= 2.0 => marks.extend(<[egui::Pos2; 2]>::try_from(p.points.clone())),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, dashes, marks)),
            _ => {}
        }
    }
    let (mut dashes, mut marks) = (Vec::new(), Vec::new());
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut dashes, &mut marks));
    dashes.retain(|d| at.contains(d[0]));
    marks.retain(|m| at.contains(m[0]));
    (dashes, marks)
}

fn head_in(h: &Harness<'static, Shell>, at: egui::Rect) -> (egui::Pos2, f32) {
    let heads = circles_in(h, at);
    let [head] = heads[..] else { panic!("one head in {at:?}: {heads:?}") };
    head
}

fn heads_in(h: &Harness<'static, Shell>, at: egui::Rect) -> Vec<egui::Pos2> {
    circles_in(h, at).into_iter().map(|(middle, _)| middle).collect()
}

fn circles_in(h: &Harness<'static, Shell>, at: egui::Rect) -> Vec<(egui::Pos2, f32)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(egui::Pos2, f32)>) {
        match s {
            egui::Shape::Circle(c) if c.stroke.width > 0.0 => out.push((c.center, c.radius)),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut heads = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut heads));
    heads.retain(|(c, _)| at.contains(*c));
    heads.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    heads
}

fn import(h: &mut Harness<'static, Shell>, importing: &str, imported: &str, visibility: &str) -> String {
    let at = h.state().session.as_ref().unwrap().token();
    let p = serde_json::json!({ "importing_package": importing, "imported_package": imported, "visibility": visibility, "expected_revision": { "history": at.history, "revision": at.revision } });
    edit(h, "uml.package-import.add", p)
}

#[test]
fn a_comparison_words_a_package_import_by_its_visibility_and_a_merge_as_a_merge() {
    use archforge_ui_egui::i18n::{fmt, tr};
    let words = [("en", "Package import", "Package access", "Package merge"), ("de", "Paketimport", "Paketzugriff", "Paketverschmelzung")];
    for (language, public, private, merged) in words {
        in_both_appearances(|theme| {
            let (mut h, host) = versions_panel(theme);
            h.state_mut().state.language = language.into();
            versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions: history(), more: false }));
            h.run_steps(2);
            let rows = rows_now(&h);
            answer_read(&mut h, &host, Ok(rows));
            super::compared(&mut h);
            let sales = edit(&mut h, "uml.package.add", serde_json::json!({ "name": "Sales" }));
            let shared = edit(&mut h, "uml.package.add", serde_json::json!({ "name": "Shared" }));
            let (imports, accesses) = (import(&mut h, &sales, &shared, "public"), import(&mut h, &shared, &sales, "private"));
            let at = h.state().session.as_ref().unwrap().token();
            let p = serde_json::json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": { "history": at.history, "revision": at.revision } });
            let merges = edit(&mut h, "uml.package-merge.add", p);
            list_still(&mut h);
            let open = |h: &mut Harness<'static, Shell>, id: &str| {
                let row = archforge_ui_egui::testing::changes(h.state()).iter().find(|r| r.id.to_string() == id).cloned().expect(id);
                archforge_ui_egui::testing::open_change(h.state_mut(), row);
                h.run_steps(2);
                frames_until(h, |h| !archforge_ui_egui::testing::reading_element(h.state()) && has_id(h, "workspace.change-view.after.name"));
            };
            for (id, kind, name) in
                [(&imports, public, "Sales → Shared"), (&accesses, private, "Shared → Sales"), (&merges, merged, "Sales → Shared")]
            {
                open(&mut h, id);
                assert_eq!(h.query_all_by_label(&format!("{kind}, {name}")).count(), 1, "{language} {theme:?}: the added card");
            }
            open(&mut h, &sales);
            let heading = tr("Relationships");
            for kind in [public, private, merged] {
                let said = format!("{heading}, {}", fmt(&tr("{name} → {to}{note}"), &[("name", kind), ("to", "Shared"), ("note", "")]));
                assert_eq!(h.query_all_by_label(&said).count(), 1, "{language} {theme:?}: {said}");
            }
        });
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn a_double_click_on_a_changed_element_leaves_the_reason_of_a_refused_name() {
    use egui::{Key, Modifiers};
    use serde_json::json;
    let (mut h, host) = versions_panel(ThemeKind::Light);
    let sales = edit(&mut h, "uml.package.add", json!({ "name": "Sales" }));
    let [party, customer] = ["Party", "Customer"].map(|name| edit(&mut h, "uml.class.add", json!({ "package": sales, "name": name })));
    let diagram = edit(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Billing" }));
    let card = edit(&mut h, "diagram.place", json!({ "diagram": diagram, "element": party, "x": 300, "y": 200, "width": 200, "height": 120 }));
    versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions: history(), more: false }));
    h.run_steps(2);
    let rows = rows_now(&h);
    answer_read(&mut h, &host, Ok(rows));
    super::compared(&mut h);
    edit(&mut h, "uml.class.rename", json!({ "class": customer, "name": "Client" }));
    list_still(&mut h);
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&diagram).unwrap());
    h.run_steps(3);
    tap(&mut h, &format!("workspace.canvas.node.{card}"));
    key(&mut h, Key::F2, Modifiers::NONE);
    super::retype(&mut h, "workspace.canvas.rename", "Client");
    let row = archforge_ui_egui::testing::changes(h.state()).iter().find(|r| r.id.to_string() == customer).cloned().expect("changed");
    let row = rect_of(&h, &format!("workspace.versions.change.{}.{}", row.id, row.class.0)).center();
    double_click(&mut h, row);
    h.run_steps(3);
    assert!(has_id(&h, "workspace.change-view.close") && h.state().canvas.rename.is_none(), "the change shows and the field ended");
    let why = h.state().canvas.notice.clone().expect("nothing says why the name is gone");
    assert!(painted(&h).contains(&why), "{why}");
}

#[test]
fn a_line_moved_beside_another_change_says_and_marks_what_it_joins_now() {
    use serde_json::json;
    in_both_appearances(|theme| {
        let (mut h, host) = versions_panel(theme);
        let library = edit(&mut h, "uml.package.add", json!({ "name": "Library" }));
        let [reserve, renew, check, find] = ["Reserve a book", "Renew a loan", "Check availability", "Find a copy"]
            .map(|name| edit(&mut h, "uml.use-case.add", json!({ "owner": library, "name": name })));
        let [loan, entity, desk] = ["Loan", "Entity", "Desk"].map(|name| edit(&mut h, "uml.class.add", json!({ "package": library, "name": name })));
        let include = edit(&mut h, "uml.include.add", json!({ "including": renew, "included": check }));
        let is_a = edit(&mut h, "uml.generalization.add", json!({ "specific": loan, "general": entity }));
        versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions: history(), more: false }));
        h.run_steps(2);
        let rows = rows_now(&h);
        answer_read(&mut h, &host, Ok(rows));
        super::compared(&mut h);
        edit(&mut h, "uml.relationship.reconnect", json!({ "relationship": include, "end": "source", "class": reserve, "other": find }));
        edit(&mut h, "uml.relationship.reconnect", json!({ "relationship": is_a, "end": "target", "class": desk }));
        edit(&mut h, "uml.relationship.reconnect", json!({ "relationship": is_a, "end": "source", "class": entity }));
        list_still(&mut h);
        for (id, was, is) in
            [(&include, "Renew a loan → Check availability", "Reserve a book → Find a copy"), (&is_a, "Loan → Entity", "Entity → Desk")]
        {
            let row = archforge_ui_egui::testing::changes(h.state()).iter().find(|r| r.id.to_string() == *id).cloned().expect(is);
            archforge_ui_egui::testing::open_change(h.state_mut(), row);
            h.run_steps(2);
            frames_until(&mut h, |h| !archforge_ui_egui::testing::reading_element(h.state()) && has_id(h, "workspace.change-view.after.name"));
            let said = format!("What it shows changed from {was} to {is}. The owner changed. Each difference is marked on the cards below.");
            assert!(h.query_all_by_label_contains(&said).count() > 0, "{theme:?} {is}: {:?}", painted(&h));
            for name in [was, is] {
                assert_eq!(h.query_all_by_label_contains(&format!("{name}, Changed")).count(), 1, "{theme:?}: {name} is marked");
            }
        }
    });
}

#[test]
fn a_comparison_calls_every_change_of_an_include_an_include() {
    use archforge_ui_egui::i18n::{fmt, tr};
    use serde_json::json;
    for (language, word, by) in [("en", "Include", "Included by"), ("de", "Include-Beziehung", "Inkludiert von")] {
        in_both_appearances(|theme| {
            let (mut h, host) = versions_panel(theme);
            h.state_mut().state.language = language.into();
            let library = edit(&mut h, "uml.package.add", json!({ "name": "Library" }));
            let goals = ["Reserve a book", "Renew a loan", "Check availability", "Find a copy"]
                .map(|name| edit(&mut h, "uml.use-case.add", json!({ "owner": library, "name": name })));
            let [reserve, renew, check, find] = &goals;
            let include = |h: &mut _, a: &String, b: &String| edit(h, "uml.include.add", json!({ "including": a, "included": b }));
            let [moved, removed] = [(reserve, check), (renew, check)].map(|(a, b)| include(&mut h, a, b));
            versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions: history(), more: false }));
            h.run_steps(2);
            let rows = rows_now(&h);
            answer_read(&mut h, &host, Ok(rows));
            super::compared(&mut h);
            let added = include(&mut h, check, find);
            edit(&mut h, "uml.relationship.reconnect", json!({ "relationship": moved, "end": "target", "class": find }));
            edit(&mut h, "element.remove", json!({ "ids": [removed] }));
            list_still(&mut h);
            let all = archforge_ui_egui::testing::changes(h.state()).to_vec();
            let listed: Vec<_> = all.iter().map(|r| r.id.to_string()).collect();
            assert!(!goals.iter().any(|goal| listed.contains(goal)), "{language} {theme:?}: no use case is listed for its includes");
            let open = |h: &mut Harness<'static, Shell>, id: &str, side: &str| {
                let row = all.iter().find(|r| r.id.to_string() == id).cloned().expect(id);
                archforge_ui_egui::testing::open_change(h.state_mut(), row);
                h.run_steps(2);
                let shown = format!("workspace.change-view.{side}.name");
                frames_until(h, |h| !archforge_ui_egui::testing::reading_element(h.state()) && has_id(h, &shown));
            };
            for (id, side, name) in [
                (&added, "after", "Check availability → Find a copy"),
                (&moved, "after", "Reserve a book → Find a copy"),
                (&moved, "before", "Reserve a book → Check availability"),
                (&removed, "before", "Renew a loan → Check availability"),
            ] {
                open(&mut h, id, side);
                assert!(h.query_all_by_label_contains(&format!("{word}, {name}")).count() > 0, "{language} {theme:?}: {name}");
            }
            include(&mut h, renew, check);
            edit(&mut h, "uml.use-case.rename", json!({ "use_case": check, "name": "Check the shelf" }));
            list_still(&mut h);
            let row = archforge_ui_egui::testing::changes(h.state()).iter().find(|r| r.id.to_string() == *check).cloned().expect("renamed");
            archforge_ui_egui::testing::open_change(h.state_mut(), row);
            h.run_steps(2);
            frames_until(&mut h, |h| !archforge_ui_egui::testing::reading_element(h.state()) && has_id(h, "workspace.change-view.after.name"));
            for (word, to) in [(word, "Find a copy"), (by, "Renew a loan")] {
                let said = format!("{}, {}", tr("Relationships"), fmt(&tr("{name} → {to}{note}"), &[("name", word), ("to", to), ("note", "")]));
                assert!(h.query_all_by_label_contains(&said).count() > 0, "{language} {theme:?}: {said}");
            }
            assert!(!painted(&h).iter().any(|t| *t == fmt(&tr("{name} → {to}{note}"), &[("name", word), ("to", "Renew a loan"), ("note", "")])));
        });
    }
    archforge_ui_egui::i18n::set_language("en");
}
