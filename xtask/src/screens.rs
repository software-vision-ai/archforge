//! `cargo xtask screens`: every screen of the application in both appearances, as release
//! evidence.
//!
//! Renders each screen the app's `snapshot` example knows, in the light and the dark
//! appearance, into the ignored `plan/screens/`, and writes beside them one contact sheet per
//! appearance (`light.html`, `dark.html`) with every picture under its screen's name. The names are
//! read from the app's one list of screens (`offscreen::SCREENS`, written as the `screens!`
//! list in `offscreen.rs`), so a screen added there is rendered here too.
//! `--gallery <dir>` renders the README's gallery and the wiki's guide screens alone, as the release
//! workflow does to attach them to every release. The pictures are never committed; a picture is compared by eye, not by pixel, so a font or
//! theme change never breaks the gate.

use std::path::Path;

use crate::util;

const SIZE: (u32, u32) = (1440, 900);
const THEMES: [&str; 2] = ["light", "dark"];

/// The README's gallery, in its order: a screen of the snapshot example and the file stem it is
/// published as (`screenshot-<stem>-<light|dark>.png`, attached to every release). Only screens of
/// what the application does today.
pub const GALLERY: [(&str, &str); 4] =
    [("home", "home"), ("workspace-cross-schema", "er-diagram"), ("workspace-class-members", "class-diagram"), ("workspace-generate", "generate")];

/// The wiki's guide screens: a screen of the snapshot example and the file stem it is published as,
/// beside the README's gallery (`screenshot-<stem>-<light|dark>.png`, attached to every release).
/// The wiki loads them from the latest release; the README shows none of them. The guide's last
/// ten are the manual's UML structure walkthrough's (409-B, 409-C, 409-D, 409-E, 409-F). Then come the
/// chat pages' screens: AI Agents set up and with a program to install, the Chat panel ready, and a
/// turn's changes as one undo step. The next nine are the versions pages' (AR-351): four of the
/// manual's Versions chapter for the overview, and five of the two step-by-step pages' own project.
/// The last five are the manual's walkthrough of object diagrams, UML 2.5.1's Figures 9.28 to 9.32
/// (AR-960).
pub const WIKI_GALLERY: [(&str, &str); 48] = [
    ("workspace-guide-classifier-kinds", "guide-classifier-kinds"),
    ("workspace-guide-relate-kinds", "guide-relate-kinds"),
    ("workspace-guide-literals", "guide-literals"),
    ("workspace-guide-data-type", "guide-data-type"),
    ("workspace-guide-primitive-type", "guide-primitive-type"),
    ("workspace-guide-realization", "guide-realization"),
    ("workspace-guide-association-class", "guide-association-class"),
    ("workspace-guide-modifiers", "guide-modifiers"),
    ("workspace-guide-constraints", "guide-constraints"),
    ("workspace-guide-result", "guide-result"),
    ("workspace-guide-static", "guide-static"),
    ("workspace-guide-qualifier", "guide-qualifier"),
    ("workspace-guide-nary", "guide-nary"),
    ("workspace-guide-generalization-set", "guide-generalization-set"),
    ("workspace-guide-final-leaf", "guide-final-leaf"),
    ("workspace-guide-nested", "guide-nested"),
    ("workspace-guide-template", "guide-template"),
    ("workspace-guide-template-binding", "guide-template-binding"),
    ("workspace-guide-profile", "guide-profile"),
    ("workspace-guide-stereotype", "guide-stereotype"),
    ("workspace-guide-structure-overview", "guide-structure-overview"),
    ("workspace-guide-structure-owner", "guide-structure-owner"),
    ("workspace-guide-default-replacement", "guide-default-replacement"),
    ("workspace-guide-default-missing", "guide-default-missing"),
    ("workspace-guide-dependency-supplier", "guide-dependency-supplier"),
    ("workspace-guide-conversion-review", "guide-conversion-review"),
    ("workspace-guide-import-visibility", "guide-import-visibility"),
    ("workspace-guide-merge-findings", "guide-merge-findings"),
    ("workspace-guide-effective-sources", "guide-effective-sources"),
    ("workspace-guide-effective-stale", "guide-effective-stale"),
    ("settings-ai-agents-ready", "guide-ai-agents"),
    ("settings-ai-agents-missing", "guide-ai-agents-install"),
    ("workspace-chat", "guide-chat"),
    ("workspace-chat-changes", "guide-chat-changes"),
    ("workspace-versions", "guide-versions"),
    ("workspace-version-details", "guide-version-details"),
    ("workspace-restore-ask", "guide-restore-ask"),
    ("workspace-branches", "guide-branches"),
    ("workspace-guide-version-change", "guide-version-change"),
    ("workspace-guide-version-viewing", "guide-version-viewing"),
    ("workspace-guide-change-element", "guide-change-element"),
    ("workspace-guide-compare", "guide-compare"),
    ("workspace-guide-change-diagram", "guide-change-diagram"),
    ("workspace-object-value", "guide-object-value"),
    ("workspace-object-slots", "guide-object-slots"),
    ("workspace-link-figure", "guide-object-link"),
    ("workspace-slot-row-figure", "guide-object-slot-row"),
    ("workspace-slot-path-figure", "guide-object-slot-path"),
];

/// The file of the app that holds its one list of screens, `offscreen::SCREENS`.
pub const LIST: &str = "apps/archforge/src/offscreen.rs";

/// The screens the snapshot example's `--screen` takes, in order: the names of the `screens!` list
/// in `offscreen` (the text of [`LIST`]), one `"<name>" => <Screen>,` row each under its doc
/// comment. The task runner cannot depend on the app, which would build the whole interface
/// before every task, so it reads the list's text; a row in any other shape is refused, never
/// skipped, so no screen is left out unseen.
pub fn screens(offscreen: &str) -> Result<Vec<String>, String> {
    // `lines` ends a line at LF or CRLF, so the list reads the same from a checkout of either.
    let mut lines = offscreen.lines().skip_while(|line| *line != "screens! {");
    if lines.next().is_none() {
        return Err(format!("{LIST} has no `screens! {{ … }}` list"));
    }
    let mut names = Vec::new();
    let mut closed = false;
    for (n, line) in lines.enumerate() {
        if line == "}" {
            closed = true;
            break;
        }
        let row = line.trim();
        if row.is_empty() || row.starts_with("//") {
            continue;
        }
        let name = row.strip_prefix('"').and_then(|rest| rest.split_once("\" => ")).and_then(|(name, screen)| {
            let screen = screen.strip_suffix(',')?;
            let named = !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            let typed = screen.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && screen.chars().all(|c| c.is_ascii_alphanumeric());
            (named && typed).then_some(name)
        });
        let Some(name) = name else {
            return Err(format!("{LIST}: line {} of the `screens!` list is not `\"<name>\" => <Screen>,`: {row:?}", n + 1));
        };
        names.push(name.to_string());
    }
    if !closed {
        return Err(format!("{LIST}: the `screens!` list has no closing `}}`"));
    }
    if names.is_empty() {
        return Err(format!("{LIST}: the `screens!` list names no screen"));
    }
    Ok(names)
}

/// The screens of the app's list, read from [`LIST`] in this checkout ([`screens`]).
pub fn listed() -> Result<Vec<String>, String> {
    let list = util::root().join(LIST);
    screens(&std::fs::read_to_string(&list).map_err(|e| format!("{}: {e}", list.display()))?)
}

/// Renders `screen` in `theme` at the release's size to the PNG `out`, through the app's `snapshot`
/// example.
fn render(screen: &str, theme: &str, out: &Path) -> Result<(), String> {
    let mut cmd = util::cargo();
    cmd.args(["run", "-q", "-p", "archforge", "--features", "snapshot", "--example", "snapshot", "--"]).arg(out).args([
        theme.to_string(),
        SIZE.0.to_string(),
        SIZE.1.to_string(),
        "1".to_string(),
        "--screen".to_string(),
        screen.to_string(),
    ]);
    util::run(cmd).map_err(|e| format!("the screen {screen} in {theme} could not be rendered: {e}"))
}

/// A contact sheet: every screen's picture in `theme`, under its name, in a grid.
fn sheet(screens: &[String], theme: &str) -> String {
    let (page, ink) = if theme == "dark" { ("#12171E", "#E6EBF2") } else { ("#F5F7FA", "#1B2B3C") };
    let figures: String = screens
        .iter()
        .map(|s| format!("<figure><a href=\"{s}-{theme}.png\"><img src=\"{s}-{theme}.png\" alt=\"{s}\" loading=\"lazy\"></a><figcaption>{s}</figcaption></figure>\n"))
        .collect();
    format!(
        "<!doctype html>\n<meta charset=\"utf-8\">\n<title>Archforge screens, {theme}</title>\n<style>\
         body{{margin:24px;background:{page};color:{ink};font:14px system-ui,sans-serif}}\
         main{{display:grid;grid-template-columns:repeat(auto-fill,minmax(360px,1fr));gap:20px}}\
         figure{{margin:0}}img{{width:100%;border:1px solid #8884;border-radius:6px}}\
         figcaption{{margin-top:6px}}</style>\n<h1>Archforge screens, {theme} ({count})</h1>\n<main>\n{figures}</main>\n",
        count = screens.len()
    )
}

/// `dir` as the caller meant it, from where they ran the command: the renderer runs from the
/// repository's root, where a relative path would point elsewhere.
fn resolved(dir: &Path) -> Result<std::path::PathBuf, String> {
    std::path::absolute(dir).map_err(|e| format!("{}: {e}", dir.display()))
}

/// `cargo xtask screens --gallery <dir>`: the README's gallery and the wiki's guide screens in both
/// appearances, into `dir`.
pub fn gallery(out: &Path) -> Result<(), String> {
    let out = &resolved(out)?;
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (screen, stem) in GALLERY.iter().chain(WIKI_GALLERY.iter()) {
        for theme in THEMES {
            render(screen, theme, &out.join(format!("screenshot-{stem}-{theme}.png")))?;
        }
    }
    println!(
        "screens: the README's {} and the wiki's {} screens in {} appearances, under {}",
        GALLERY.len(),
        WIKI_GALLERY.len(),
        THEMES.len(),
        out.display()
    );
    Ok(())
}

/// `cargo xtask screens`: renders every screen of the shell's list in both appearances under
/// `plan/screens`, with a contact sheet for each; `--gallery <dir>` renders the published galleries
/// there instead.
pub fn run(args: &[String]) -> Result<(), String> {
    match args {
        [] => {}
        [flag, dir] if flag == "--gallery" => return gallery(Path::new(dir)),
        _ => return Err(format!("{args:?}: usage: cargo xtask screens [--gallery <dir>]")),
    }
    let screens = listed()?;
    let out = util::root().join("plan/screens");
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    for theme in THEMES {
        for screen in &screens {
            render(screen, theme, &out.join(format!("{screen}-{theme}.png")))?;
        }
        let page = out.join(format!("{theme}.html"));
        craft_atomic::atomic_write(&page, sheet(&screens, theme).as_bytes()).map_err(|e| format!("{}: {e}", page.display()))?;
    }
    println!("screens: {} screens in {} appearances, with light.html and dark.html, under {}", screens.len(), THEMES.len(), out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A gallery directory given as a relative path is taken from where the command ran, not from
    /// the repository root.
    #[test]
    fn a_relative_gallery_directory_is_taken_from_where_the_command_ran() {
        let dir = resolved(Path::new("pictures")).unwrap();
        assert!(dir.is_absolute());
        assert_eq!(dir, std::env::current_dir().unwrap().join("pictures"));
    }

    /// The names are read from the `screens!` list, doc comments between them, and a row in any
    /// other shape is refused with its line, never skipped.
    #[test]
    fn the_screens_are_read_from_the_shells_list_and_an_unread_row_is_refused() {
        let list = |rows: &str| format!("macro_rules! screens {{\n}}\n\nscreens! {{\n{rows}}}\n\nimpl Screen {{}}\n");
        let text = list("    \"home\" => Home,\n    /// The New project dialog.\n    \"new-project\" => NewProject,\n");
        assert_eq!(screens(&text).unwrap(), ["home", "new-project"]);
        for row in [
            "\"new-screen\" => { Screen::NewScreen },",
            "\"new-screen\" => NewScreen",
            "\"New screen\" => NewScreen,",
            "NewScreen,",
            "\"new-screen\" => newScreen,",
        ] {
            let refused = screens(&list(&format!("    \"home\" => Home,\n    {row}\n"))).unwrap_err();
            assert!(refused.contains("line 2 of the `screens!` list") && refused.contains(&format!("{row:?}")), "{row}: {refused}");
        }
        assert!(screens("pub enum Screen { Home }").unwrap_err().contains("has no `screens! { … }` list"));
        assert!(screens("screens! {\n    \"home\" => Home,\n").unwrap_err().contains("has no closing `}`"));
        assert_eq!(screens(&text.replace('\n', "\r\n")).unwrap(), ["home", "new-project"], "a CRLF checkout reads the same");
        assert!(screens(&list("    /// Nothing yet.\n")).unwrap_err().contains("names no screen"));
        let page = sheet(&["home".into()], "dark");
        assert!(page.contains("home-dark.png") && page.contains("<figcaption>home</figcaption>") && page.contains("(1)"));
    }

    /// Every screen the offscreen renderer can draw is one the snapshot example names, so the
    /// command renders them all.
    #[test]
    fn every_screen_of_the_gallery_is_one_the_snapshot_example_names() {
        let named = screens(&std::fs::read_to_string(util::root().join(LIST)).unwrap()).unwrap();
        for (screen, _) in GALLERY {
            assert!(named.iter().any(|n| n == screen), "the gallery's {screen} is no screen of the snapshot example");
        }
        // The README shows each, from the latest release, in both appearances.
        let readme = std::fs::read_to_string(util::root().join("README.md")).unwrap();
        for (_, stem) in GALLERY {
            for theme in THEMES {
                assert!(
                    readme.contains(&format!("releases/latest/download/screenshot-{stem}-{theme}.png")),
                    "README.md shows no screenshot-{stem}-{theme}.png"
                );
            }
        }
    }

    /// Every guide screen the wiki shows is one the snapshot example names, and each is published
    /// under its own name, apart from the README's.
    #[test]
    fn every_screen_of_the_wiki_gallery_is_one_the_snapshot_example_names() {
        let named = screens(&std::fs::read_to_string(util::root().join(LIST)).unwrap()).unwrap();
        for (screen, _) in WIKI_GALLERY {
            assert!(named.iter().any(|n| n == screen), "the wiki gallery's {screen} is no screen of the snapshot example");
        }
        let mut stems: Vec<&str> = GALLERY.iter().chain(WIKI_GALLERY.iter()).map(|(_, stem)| *stem).collect();
        stems.sort_unstable();
        let shared: Vec<&str> = stems.windows(2).filter(|pair| pair[0] == pair[1]).map(|pair| pair[0]).collect();
        assert!(shared.is_empty(), "two published screenshots share a name: {shared:?}");
    }

    /// Every guide picture a chapter of the user manual loads from the latest release is one the
    /// release publishes, in both appearances, so no picture of the manual stays broken.
    #[test]
    fn every_guide_picture_the_manual_loads_is_one_the_release_publishes() {
        let dir = util::root().join("docs/manual");
        let published: Vec<String> = WIKI_GALLERY.iter().flat_map(|(_, stem)| THEMES.map(|t| format!("screenshot-{stem}-{t}.png"))).collect();
        let mut loaded = 0;
        for chapter in crate::manual::chapters(&dir).unwrap() {
            let text = std::fs::read_to_string(&chapter).unwrap();
            for rest in text.split("releases/latest/download/").skip(1) {
                let file: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '.').collect();
                assert!(published.contains(&file), "{} loads {file}, which no release publishes", chapter.display());
                loaded += 1;
            }
        }
        assert!(loaded > 0, "the manual loads its guide pictures from the latest release");
    }

    /// The release guide's numbers of pictures are the galleries' own, so a screen added to either
    /// gallery changes them there too.
    #[test]
    fn the_release_guide_counts_the_pictures_the_galleries_publish() {
        let text = std::fs::read_to_string(util::root().join("docs/releasing.md")).unwrap();
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let (readme, guide) = (GALLERY.len() * THEMES.len(), WIKI_GALLERY.len() * THEMES.len());
        for said in [
            format!("{} screenshots: the README gallery's {readme},", readme + guide),
            format!("the {guide} guide pictures"),
            format!("renders {} guide screens", WIKI_GALLERY.len()),
        ] {
            assert!(text.contains(&said), "docs/releasing.md does not say \"{said}\"");
        }
    }

    /// The wiki's chat pages load the AI Agents and Chat screens from the latest release, so every
    /// release publishes them under the names those pages use.
    #[test]
    fn the_wiki_gallery_publishes_the_chat_pages_screens() {
        for pair in [
            ("settings-ai-agents-ready", "guide-ai-agents"),
            ("settings-ai-agents-missing", "guide-ai-agents-install"),
            ("workspace-chat", "guide-chat"),
            ("workspace-chat-changes", "guide-chat-changes"),
        ] {
            assert!(WIKI_GALLERY.contains(&pair), "the wiki gallery does not publish {} as screenshot-{}", pair.0, pair.1);
        }
    }

    /// The wiki's three versions pages load the Versions chapter's screens and their own
    /// tryout's from the latest release, so every release publishes them under the names those
    /// pages use.
    #[test]
    fn the_wiki_gallery_publishes_the_versions_pages_screens() {
        for pair in [
            ("workspace-versions", "guide-versions"),
            ("workspace-version-details", "guide-version-details"),
            ("workspace-restore-ask", "guide-restore-ask"),
            ("workspace-branches", "guide-branches"),
            ("workspace-guide-version-change", "guide-version-change"),
            ("workspace-guide-version-viewing", "guide-version-viewing"),
            ("workspace-guide-change-element", "guide-change-element"),
            ("workspace-guide-compare", "guide-compare"),
            ("workspace-guide-change-diagram", "guide-change-diagram"),
        ] {
            assert!(WIKI_GALLERY.contains(&pair), "the wiki gallery does not publish {} as screenshot-{}", pair.0, pair.1);
        }
    }

    /// The wiki's guide publishes the picture of each figure that the manual's walkthrough of object
    /// diagrams shows.
    #[test]
    fn the_wiki_gallery_publishes_the_object_diagrams_walkthrough() {
        let chapter = std::fs::read_to_string(util::root().join("docs/manual/05-uml-class-model.md")).unwrap();
        let walkthrough = chapter.split("\n## ").find(|part| part.starts_with("Walk through five object diagrams")).unwrap();
        for pair in [
            ("workspace-object-value", "guide-object-value"),
            ("workspace-object-slots", "guide-object-slots"),
            ("workspace-link-figure", "guide-object-link"),
            ("workspace-slot-row-figure", "guide-object-slot-row"),
            ("workspace-slot-path-figure", "guide-object-slot-path"),
        ] {
            assert!(WIKI_GALLERY.contains(&pair), "the wiki gallery does not publish {} as screenshot-{}", pair.0, pair.1);
            assert!(walkthrough.contains(&format!("<!-- picture: {} light |", pair.0)), "the walkthrough does not show {}", pair.0);
        }
    }

    /// The shell's list of screens reads whole, every row in its one shape, and names every screen
    /// once.
    #[test]
    fn the_shells_list_of_screens_reads_whole() {
        let named = screens(&std::fs::read_to_string(util::root().join(LIST)).unwrap()).unwrap();
        let mut unique = named.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), named.len(), "every screen has a name of its own: {named:?}");
        assert!(named.iter().any(|n| n == "home"), "{named:?}");
    }
}
