//! A version's details over a UML diagram: its two sides draw the kinds' own figures.

use archforge_notations::differences::Area;
use egui_kittest::kittest::Queryable;

use super::*;

/// Three versions, newest first, each naming the one before it; the last is the first version.
fn history() -> Vec<archforge_ui_egui::VersionEntry> {
    let mut newest = version_row("c3", Some("Payment methods split out"), (Some("Dejan"), false), "2026-11-07T16:15:00Z");
    let mut middle = version_row("c2", Some("First classes"), (None, false), "2026-11-07T08:20:00Z");
    let first = version_row("c1", None, (None, false), "2026-11-06T15:05:00Z");
    (newest.previous, middle.previous) = (Some("c2".into()), Some("c1".into()));
    vec![newest, middle, first]
}

/// Clicks a control.
fn tap(h: &mut Harness<'static, Shell>, id: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
}

/// Frames until `done`; a bound only against a hang.
fn frames_until(h: &mut Harness<'static, Shell>, done: impl Fn(&Harness<'static, Shell>) -> bool) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !done(h) {
        assert!(std::time::Instant::now() < until, "still waiting");
        h.run_steps(1);
    }
    h.run_steps(1);
}

/// Frames until the working changes list has its answer: an edit's answer moves the rows below it.
fn list_still(h: &mut Harness<'static, Shell>) {
    h.run_steps(2);
    frames_until(h, |h| !archforge_ui_egui::testing::comparing(h.state()));
}

const BEFORE: &str = "workspace.change-view.before";

/// Runs the command `cmd` on the session; gives the id it answers with, if any.
fn edit(h: &mut Harness<'static, Shell>, cmd: &str, args: serde_json::Value) -> String {
    h.state_mut().session.as_mut().unwrap().execute(cmd, &args).unwrap().value["id"].as_str().unwrap_or_default().to_string()
}

/// A UML diagram's two sides draw its kind's own figures, as the canvas does (AR-788): with a
/// generalization set in the last version and a class placed since, both sides show the set's line
/// and label across its member's line.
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

/// A comparison calls an actor an actor, whether it was added, renamed or removed since, in English and in
/// German: its row in the list and its card (AR-1071).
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

/// `case:owner-changed`, `case:actor-description`: an actor moved since the last version is listed as itself,
/// changed, with its new place, and none of the two packages is; its description is listed under it. Opened,
/// the actor's two sides have the package it was in and the one it is in (AR-1072).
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

/// `case:move-changes-one-view`: a figure moved since the last version is listed as a change of its diagram
/// alone, neither the actor nor the other diagram, and that diagram's two sides draw the actor as the canvas
/// does, each where it stood then (AR-1073).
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

/// The middles of the heads of the stick figures drawn within `at`, from the left.
fn heads_in(h: &Harness<'static, Shell>, at: egui::Rect) -> Vec<egui::Pos2> {
    fn walk(s: &egui::Shape, out: &mut Vec<egui::Pos2>) {
        match s {
            egui::Shape::Circle(c) if c.stroke.width > 0.0 => out.push(c.center),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut heads = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut heads));
    heads.retain(|c| at.contains(*c));
    heads.sort_by(|a, b| a.x.total_cmp(&b.x));
    heads
}

/// Adds a package import of `importing` to `imported`, `visibility` public or private, at the
/// revision the session is at; gives its id.
fn import(h: &mut Harness<'static, Shell>, importing: &str, imported: &str, visibility: &str) -> String {
    let at = h.state().session.as_ref().unwrap().token();
    let p = serde_json::json!({ "importing_package": importing, "imported_package": imported, "visibility": visibility, "expected_revision": { "history": at.history, "revision": at.revision } });
    edit(h, "uml.package-import.add", p)
}

/// A comparison words a package import by its visibility, in English and in German (AR-593): its
/// card is a package import, public, or a package access, private, named by its packages as its
/// line runs, Sales → Shared; and the card of a package it joins lists it among its relationships
/// in the same words, to the far package. A package merge likewise, as a package merge (AR-612).
/// In light and dark.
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
