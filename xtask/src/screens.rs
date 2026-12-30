use std::path::Path;

use crate::util;

const SIZE: (u32, u32) = (1440, 900);
const THEMES: [&str; 2] = ["light", "dark"];

pub const GALLERY: [(&str, &str); 4] =
    [("home", "home"), ("workspace-cross-schema", "er-diagram"), ("workspace-class-members", "class-diagram"), ("workspace-generate", "generate")];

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

pub const LIST: &str = "apps/archforge/src/offscreen.rs";

pub fn screens(offscreen: &str) -> Result<Vec<String>, String> {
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

pub fn listed() -> Result<Vec<String>, String> {
    let list = util::root().join(LIST);
    screens(&std::fs::read_to_string(&list).map_err(|e| format!("{}: {e}", list.display()))?)
}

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

fn resolved(dir: &Path) -> Result<std::path::PathBuf, String> {
    std::path::absolute(dir).map_err(|e| format!("{}: {e}", dir.display()))
}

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

    #[test]
    fn a_relative_gallery_directory_is_taken_from_where_the_command_ran() {
        let dir = resolved(Path::new("pictures")).unwrap();
        assert!(dir.is_absolute());
        assert_eq!(dir, std::env::current_dir().unwrap().join("pictures"));
    }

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

    #[test]
    fn every_screen_of_the_gallery_is_one_the_snapshot_example_names() {
        let named = screens(&std::fs::read_to_string(util::root().join(LIST)).unwrap()).unwrap();
        for (screen, _) in GALLERY {
            assert!(named.iter().any(|n| n == screen), "the gallery's {screen} is no screen of the snapshot example");
        }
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
