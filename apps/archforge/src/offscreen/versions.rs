//! The Versions screens of the user manual (AR-347): the chapter's example, Customer saved as
//! *Added Customer* and its attribute email as *Added email*, then changed, over a host that answers
//! from those two versions kept in memory. History, Working changes, a version's details and the
//! two sides are then read and compared by the panel's own steps, as the app does. The wiki's two
//! versions pages (AR-351) follow the same example in a project of their own, Versions tryout, at
//! the steps their reader takes: email added since the first version, the version in view, the
//! rename, the Compare page and the moved box.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use archforge_mof::rows::Rows;
use serde_json::json;

use super::Screen;
use archforge_ui_egui::chat_words::Clock;
use archforge_ui_egui::testing;
use archforge_ui_egui::{BranchEntry, Shell, VersionEntry, VersionRead, VersionReadError, VersionsPage};

/// The screens built here.
pub(super) const SCREENS: [Screen; 13] = [
    Screen::WorkspaceVersions,
    Screen::WorkspaceVersionList,
    Screen::WorkspaceVersionDetails,
    Screen::WorkspaceVersionViewing,
    Screen::WorkspaceChangeElement,
    Screen::WorkspaceChangeDiagram,
    Screen::WorkspaceRestoreAsk,
    Screen::WorkspaceBranches,
    Screen::GuideVersionChange,
    Screen::GuideVersionViewing,
    Screen::GuideChangeElement,
    Screen::GuideCompare,
    Screen::GuideChangeDiagram,
];

/// The wiki's screens among them, drawn in the project Versions tryout.
pub(super) const GUIDE: [Screen; 5] =
    [Screen::GuideVersionChange, Screen::GuideVersionViewing, Screen::GuideChangeElement, Screen::GuideCompare, Screen::GuideChangeDiagram];

/// The versions kept, newest first, each with its model, and the project's branches, as a project
/// keeps them: `main` at least.
struct Kept(Vec<(VersionEntry, Arc<Rows>)>, Vec<BranchEntry>);

impl archforge_ui_egui::ProjectHost for Kept {
    /// Makes no project: the screens open theirs.
    fn create(&self, _folder: &Path, _name: &str) -> Receiver<Result<archforge_ui_egui::Opened, archforge_ui_egui::CreateError>> {
        channel().1
    }

    /// Every version on the first page, and nothing after it.
    fn versions(&self, _project: &Path, after: Option<String>, _limit: usize) -> Receiver<Result<VersionsPage, String>> {
        let (tx, rx) = channel();
        let versions = if after.is_none() { self.0.iter().map(|(v, _)| v.clone()).collect() } else { Vec::new() };
        let _ = tx.send(Ok(VersionsPage { versions, more: false }));
        rx
    }

    /// The model kept for `commit`; any other is no version of this branch.
    fn read_version(&self, _project: &Path, commit: String) -> Receiver<VersionRead> {
        let (tx, rx) = channel();
        let _ = tx.send(self.0.iter().find(|(v, _)| v.hash == commit).map(|(_, rows)| rows.clone()).ok_or(VersionReadError::Unavailable));
        rx
    }

    /// The branch marked current, as stored.
    fn current_branch(&self, _project: &Path) -> Option<String> {
        self.1.iter().find(|b| b.current).map(|b| b.name.clone())
    }

    /// The branches kept, all of them.
    fn branches(&self, _project: &Path) -> Receiver<Result<(Vec<BranchEntry>, bool), String>> {
        let (tx, rx) = channel();
        let _ = tx.send(Ok((self.1.clone(), false)));
        rx
    }
}

/// The model of the session open as rows, as a version keeps it.
fn rows(shell: &Shell) -> Result<Arc<Rows>, String> {
    let session = shell.session.as_ref().ok_or("the sample needs a session")?;
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    session.doc().freeze().rows(&tables, &junctions).map(Arc::new).map_err(|e| e.to_string())
}

/// Runs `command` on the session open and gives the id it answers, if any.
fn run(shell: &mut Shell, command: &str, params: serde_json::Value) -> Result<String, String> {
    let session = shell.session.as_mut().ok_or("the sample needs a session")?;
    let out = session.execute(command, &params).map_err(|e| format!("{command}: {e:?}"))?;
    Ok(out.value.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
}

/// The class diagram Commerce with Customer, saved as *Added Customer*, then with email : String,
/// saved as *Added email*; then unsaved, email renamed contact, Customer's box moved, or, for the
/// two sides, only the one of them they show. On the branch Contact details the rename is saved
/// there, the versions before it shared with `main`. The wiki's tutorial saves Added Customer alone
/// and adds email since; its Compare page and moved box save the rename as Renamed email first.
/// Versions is the explorer, the clock Chat's.
pub(super) fn sample(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    testing::adopt_project(shell);
    let root = run(shell, "uml.model.root", json!({}))?;
    let diagram = run(shell, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root, "name": "Commerce" }))?;
    let customer = run(shell, "uml.class.add", json!({ "package": root, "name": "Customer" }))?;
    let node = run(shell, "diagram.place", json!({ "diagram": diagram, "element": customer, "x": 160, "y": 140 }))?;
    let first = rows(shell)?;
    let saved =
        |shell: &mut Shell| shell.session.as_mut().ok_or("the sample needs a session")?.mark_saved().map_err(|e| format!("mark_saved: {e:?}"));
    // The tutorial's first version holds Customer alone, and email is unsaved since.
    let early = matches!(screen, Screen::GuideVersionChange | Screen::GuideVersionViewing);
    let email = run(shell, "uml.attribute.add", json!({ "class": customer, "name": "email", "type": "String" }))?;
    let second = rows(shell)?;
    if !early {
        saved(shell)?;
    }
    if !early && screen != Screen::WorkspaceChangeDiagram {
        run(shell, "uml.attribute.set", json!({ "attribute": email, "name": "contact" }))?;
    }
    let branched = screen == Screen::WorkspaceBranches;
    // The Before and After page saves the rename as Renamed email before it compares or moves.
    let renamed = matches!(screen, Screen::GuideCompare | Screen::GuideChangeDiagram);
    let third = rows(shell)?;
    if renamed {
        saved(shell)?;
    }
    if !early && !matches!(screen, Screen::WorkspaceChangeElement | Screen::GuideChangeElement | Screen::GuideCompare) {
        run(shell, "diagram.move", json!({ "nodes": [node], "dx": 260, "dy": 60 }))?;
    }
    let version = |hash: &str, description: &str, date: &str, previous: Option<&str>| VersionEntry {
        hash: hash.into(),
        description: Some(description.into()),
        author: Some("Robin".into()),
        date: date.into(),
        previous: previous.map(str::to_string),
        shared: branched && hash != "c3",
        ..VersionEntry::default()
    };
    let mut kept = vec![(version("c1", "Added Customer", "2026-11-07T12:40:00Z", None), first)];
    if !early {
        kept.insert(0, (version("c2", "Added email", "2026-11-07T13:02:00Z", Some("c1")), second));
    }
    if renamed {
        kept.insert(0, (version("c3", "Renamed email", "2026-11-07T13:20:00Z", Some("c2")), third.clone()));
    }
    // The current branch holds the unsaved work, if any; main's newest version is the newest kept
    // so far, as the branch's own comes after.
    let dirty = shell.session.as_ref().is_some_and(|s| s.is_dirty());
    let branch = |name: &str, current, latest: Option<String>| BranchEntry {
        name: name.into(),
        shown: name.into(),
        current,
        unsaved: current && dirty,
        latest,
        latest_version: None,
    };
    let mut branches = vec![branch("main", !branched, kept.first().map(|(v, _)| v.date.clone()))];
    if branched {
        kept.insert(0, (version("c3", "Renamed email to contact", "2026-11-07T13:20:00Z", Some("c2")), third));
        branches.push(branch("Contact details", true, Some("2026-11-07T13:20:00Z".into())));
    }
    shell.services.projects = Some(Arc::new(Kept(kept, branches)));
    let now = archforge_ui_egui::chat_fixture::NOW;
    shell.services.clock = Some(Arc::new(move || Clock { now, offset: Some(archforge_ui_egui::chat_fixture::OFFSET) }));
    shell.state.show_explorer(archforge_ui_egui::state::Explorer::SourceControl);
    let diagram = archforge_mof::Uuid::parse(&diagram).ok_or("the sample's diagram")?;
    archforge_ui_egui::canvas::open(shell, diagram);
    Ok(())
}

/// The model open kept as the project's only version, c1, saved on 7 November at 12:40 on `main`,
/// with Chat's clock, for a screen that shows it (399-J).
pub(super) fn keep_as_version(shell: &mut Shell) -> Result<(), String> {
    let version = VersionEntry { hash: "c1".into(), date: "2026-11-07T12:40:00Z".into(), ..VersionEntry::default() };
    let latest = Some(version.date.clone());
    let main = BranchEntry { name: "main".into(), shown: "main".into(), current: true, unsaved: false, latest, latest_version: None };
    shell.services.projects = Some(Arc::new(Kept(vec![(version, rows(shell)?)], vec![main])));
    let now = archforge_ui_egui::chat_fixture::NOW;
    shell.services.clock = Some(Arc::new(move || Clock { now, offset: Some(archforge_ui_egui::chat_fixture::OFFSET) }));
    Ok(())
}

/// Shows the version [`keep_as_version`] kept, named by its date as the chip's list names it, and
/// waits until it shows.
pub(super) fn view_kept(h: &mut egui_kittest::Harness<'static, Shell>) -> Result<(), String> {
    settle(h)?;
    let shell = h.state_mut();
    let label = testing::version_when("2026-11-07T12:40:00Z", archforge_ui_egui::chat_panel::clock(shell));
    if !testing::view_version(shell, "c1".into(), label) {
        return Err("the version could not be shown".into());
    }
    settle(h)?;
    if h.state().viewing() != Some("c1") { Err("the version did not show".into()) } else { Ok(()) }
}

/// Whether nothing the screens read, compare or hold the project for is still on its way.
fn idle(shell: &Shell) -> bool {
    // Current work alone is compared: a version in view never is.
    (shell.viewing().is_some() || testing::changes_settled(shell)) && !testing::reading_versions(shell) && !shell.is_held()
}

/// How long a screen may take to settle. The comparing threads run on the clock, not on frames:
/// a frame costs a tenth of a millisecond here and far more on a loaded machine, so a bound on
/// frames ran out before a starved thread answered.
const SETTLE_WITHIN: std::time::Duration = std::time::Duration::from_secs(60);

/// Draws frames until nothing is on its way twice running. A screen that never settles within
/// [`SETTLE_WITHIN`] fails rather than drawing half read.
fn settle(h: &mut egui_kittest::Harness<'static, Shell>) -> Result<(), String> {
    until_calm(
        || {
            h.run();
            idle(h.state())
        },
        SETTLE_WITHIN,
    )
}

/// Runs `frame`, which draws one and says whether nothing is on its way, until it says so twice
/// running, or fails once `within` has passed. After a frame that finds work on its way the thread
/// sleeps a moment, handing the processor to the threads that do that work.
fn until_calm(mut frame: impl FnMut() -> bool, within: std::time::Duration) -> Result<(), String> {
    let started = std::time::Instant::now();
    let mut calm = 0;
    loop {
        calm = if frame() { calm + 1 } else { 0 };
        if calm == 2 {
            return Ok(());
        }
        if started.elapsed() > within {
            return Err("the versions were still being read".into());
        }
        if calm == 0 {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}

/// The version listed as `hash`.
fn listed(shell: &Shell, hash: &str) -> Result<VersionEntry, String> {
    let page = testing::versions_page(shell).ok_or("the versions were not read")?;
    page.versions.iter().find(|v| v.hash == hash).cloned().ok_or_else(|| format!("no version {hash}"))
}

/// Clicks the middle of the control drawn as `id`, as the pointer does.
pub(super) fn click(h: &mut egui_kittest::Harness<'static, Shell>, id: &str) -> Result<(), String> {
    let w = h.state().widgets().iter().find(|w| w.id == id).cloned().ok_or_else(|| format!("no control {id} was drawn"))?;
    let at = egui::pos2((w.rect[0] + w.rect[2]) / 2.0, (w.rect[1] + w.rect[3]) / 2.0);
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.run();
    Ok(())
}

/// Takes `screen` from the drawn sample to what it shows, through the steps a person takes, and
/// waits for what they read.
pub(super) fn reach(h: &mut egui_kittest::Harness<'static, Shell>, screen: Screen) -> Result<(), String> {
    settle(h)?;
    let shell = h.state_mut();
    let clock = archforge_ui_egui::chat_panel::clock(shell);
    match screen {
        Screen::WorkspaceVersionList => testing::open_version_list(shell),
        Screen::WorkspaceVersionDetails => testing::open_version_details(shell, listed(shell, "c2")?),
        Screen::GuideCompare => {
            testing::open_version_details(shell, listed(shell, "c2")?);
            testing::compare_from_menu(shell);
            if !testing::compare_open(shell) {
                return Err("the Compare page did not open".into());
            }
        }
        Screen::GuideVersionChange => {
            let row = testing::changes(shell).iter().find(|d| d.name.as_deref() == Some("email")).cloned().ok_or("no change to email")?;
            testing::open_change(shell, row);
        }
        Screen::WorkspaceVersionViewing | Screen::GuideVersionViewing => {
            let label = testing::version_when(&listed(shell, "c1")?.date, clock);
            if !testing::view_version(shell, "c1".into(), label) {
                return Err("the version could not be shown".into());
            }
        }
        Screen::WorkspaceChangeElement | Screen::WorkspaceChangeDiagram | Screen::GuideChangeElement | Screen::GuideChangeDiagram => {
            let area = if matches!(screen, Screen::WorkspaceChangeElement | Screen::GuideChangeElement) {
                archforge_notations::differences::Area::Model
            } else {
                archforge_notations::differences::Area::Diagram
            };
            let row = testing::changes(shell).iter().find(|d| d.area == area).cloned().ok_or("no such change")?;
            testing::open_change(shell, row);
        }
        Screen::WorkspaceRestoreAsk => {
            let entry = listed(shell, "c1")?;
            let saved = testing::version_when(&entry.date, clock);
            testing::ask_restore(shell, ("c1".into(), saved, testing::version_dated(&entry, clock)));
        }
        _ => {}
    }
    settle(h)?;
    // The page starts at Added email against current work: Before is set to Added Customer and
    // After to Added email from their selects' lists, current work, Renamed email, Added email and
    // Added Customer in that order.
    if screen == Screen::GuideCompare {
        click(h, "workspace.version-compare.before")?;
        click(h, "workspace.version-compare.list.row.3")?;
        click(h, "workspace.version-compare.after")?;
        click(h, "workspace.version-compare.list.row.2")?;
        // The pointer leaves the page, so no control shows it hovered.
        h.event(egui::Event::PointerGone);
        h.run();
        settle(h)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use archforge_notations::differences::{Area, ChangeKind};

    /// A screen waits for a comparing thread as long as it takes on the clock, however few frames
    /// that is: one that answers only after 300 ms settles, where a bound of 2,000 frames ran out
    /// within milliseconds. One that never answers still fails once the time has passed.
    #[test]
    fn a_screen_settles_when_its_reads_answer_however_late() {
        let answers = std::time::Instant::now() + std::time::Duration::from_millis(300);
        let mut frames = 0;
        let settled = until_calm(
            || {
                frames += 1;
                std::time::Instant::now() >= answers
            },
            SETTLE_WITHIN,
        );
        assert_eq!(settled, Ok(()), "settled after {frames} frames");
        assert!(std::time::Instant::now() >= answers);
        assert!(until_calm(|| false, std::time::Duration::from_millis(50)).is_err(), "a read that never answers fails");
    }

    /// Every Versions screen of the manual builds its versions and reaches what it shows in both
    /// appearances: what is compared, the list, the details, the version in view, the two sides,
    /// the question or the branches, so a step that no longer gets there fails here rather than
    /// when the manual is rendered.
    #[test]
    fn every_versions_screen_reaches_what_it_shows_in_both_appearances() {
        for screen in SCREENS {
            for theme in [archforge_ui_egui::theme::ThemeKind::Light, archforge_ui_egui::theme::ThemeKind::Dark] {
                let h = super::super::drawn(1440.0, 900.0, 1.0, theme, screen).unwrap_or_else(|e| panic!("{screen:?} in {theme:?}: {e}"));
                let s = h.state();
                let (changes, page, branches) = (testing::changes(s), testing::versions_page(s), testing::branches(s));
                let side = |area| testing::opened_change(s).is_some_and(|row| row.area == area);
                // The Compare page's pair and what it found: Added Customer to Added email adds
                // Types, String and email.
                let compared = testing::compare_found(s).is_some_and(|(sides, found)| {
                    let added = found.map(|d| d.iter().filter(|d| d.kind == ChangeKind::Added).count());
                    *sides == (Some("c1".into()), Some("c2".into())) && added == Ok(3)
                });
                let shows = match screen {
                    Screen::WorkspaceVersions => changes.len() == 2 && page.is_some_and(|p| p.versions.len() == 2),
                    Screen::WorkspaceVersionList => s.widgets().iter().any(|w| w.id == "workspace.header.version.row.2"),
                    Screen::WorkspaceVersionDetails => testing::details_open(s) && testing::branch_offered_at(s, "c2"),
                    Screen::WorkspaceVersionViewing => s.viewing() == Some("c1"),
                    Screen::WorkspaceChangeElement => side(Area::Model) && changes.len() == 1,
                    Screen::WorkspaceChangeDiagram => side(Area::Diagram) && changes.len() == 1,
                    Screen::WorkspaceRestoreAsk => s.ask.is_some(),
                    Screen::GuideVersionChange => {
                        let email = testing::opened_change(s).is_some_and(|row| row.name.as_deref() == Some("email"));
                        email && side(Area::Model) && changes.len() == 3 && page.is_some_and(|p| p.versions.len() == 1)
                    }
                    Screen::GuideVersionViewing => s.viewing() == Some("c1") && page.is_some_and(|p| p.versions.len() == 1),
                    Screen::GuideChangeElement => side(Area::Model) && changes.len() == 1,
                    Screen::GuideCompare => {
                        // Renamed email is saved: no changes, and the status bar says Saved.
                        compared
                            && changes.is_empty()
                            && s.session.as_ref().is_some_and(|session| !session.is_dirty())
                            && testing::compare_open(s)
                            && page.is_some_and(|p| p.versions.len() == 3)
                    }
                    Screen::GuideChangeDiagram => side(Area::Diagram) && changes.len() == 1 && page.is_some_and(|p| p.versions.len() == 3),
                    _ => branches.is_some_and(|b| b.len() == 2) && changes.len() == 1,
                };
                assert!(shows, "{screen:?} in {theme:?} shows what it is for");
                // The wiki's pages make a project of their own; the manual's chapter keeps its.
                let project = if GUIDE.contains(&screen) { "Versions tryout" } else { "Commerce platform" };
                assert_eq!(s.project.as_ref().map(|p| p.name.as_str()), Some(project), "{screen:?} in {theme:?}");
                // Their main agrees with History and the status bar: its newest version, and
                // unsaved work only while there is some.
                if GUIDE.contains(&screen) {
                    let main = branches.and_then(|b| b.iter().find(|b| b.name == "main").cloned());
                    let newest = page.and_then(|p| p.versions.first()).map(|e| e.date.clone());
                    assert!(
                        main.is_some_and(|m| m.latest == newest && m.unsaved == testing::shown_unsaved(s)),
                        "{screen:?} in {theme:?}: main as kept"
                    );
                }
                assert_eq!(s.canvas.notice, None, "{screen:?} in {theme:?} draws without a refusal");
            }
        }
    }
}
