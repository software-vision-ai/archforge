use serde::{Deserialize, Serialize};

pub use archforge_shell_api::state::{Explorer, Panel};

use crate::theme::ThemeKind;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiState {
    pub theme: ThemeKind,
    pub language: String,
    pub home_banner_closed: bool,
    pub explorer: Explorer,
    pub panel: Panel,
    pub explorer_width: f32,
    pub panel_width: f32,
    pub explorer_collapsed: bool,
    pub panel_collapsed: bool,
    #[serde(deserialize_with = "lenient_recent")]
    pub recent: Vec<RecentProject>,
    #[serde(deserialize_with = "lenient_pinned")]
    pub pinned: Vec<std::path::PathBuf>,
    pub recent_view: RecentView,
    pub recent_sort: RecentSort,
    pub user_name: String,
    #[serde(deserialize_with = "lenient_agents")]
    pub agents: crate::ai_agents::AgentPrefs,
}

fn lenient_recent<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<RecentProject>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Entry {
        Read(RecentProject),
        Unread(serde::de::IgnoredAny),
    }
    let entries: Vec<Entry> = Vec::deserialize(d)?;
    Ok(entries
        .into_iter()
        .map(|e| match e {
            Entry::Read(r) => r,
            Entry::Unread(_) => RecentProject::default(),
        })
        .collect())
}

fn lenient_agents<'de, D: serde::Deserializer<'de>>(d: D) -> Result<crate::ai_agents::AgentPrefs, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Entry {
        Read(crate::ai_agents::AgentPrefs),
        Unread(serde::de::IgnoredAny),
    }
    Ok(match Entry::deserialize(d)? {
        Entry::Read(prefs) => prefs,
        Entry::Unread(_) => {
            log::warn!("the AI Agents choices in the preferences do not read; the defaults are used");
            crate::ai_agents::AgentPrefs::default()
        }
    })
}

fn lenient_pinned<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<std::path::PathBuf>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Entry {
        Read(std::path::PathBuf),
        Unread(serde::de::IgnoredAny),
    }
    let entries: Vec<Entry> = Vec::deserialize(d)?;
    Ok(entries
        .into_iter()
        .map(|e| match e {
            Entry::Read(p) => p,
            Entry::Unread(_) => std::path::PathBuf::new(),
        })
        .collect())
}

pub const MAX_RECENT: usize = 12;
pub const MAX_PINNED: usize = 8;
const MAX_RECENT_PATH: usize = 4096;

fn recent_ok(name: &str, path: &std::path::Path) -> bool {
    archforge_names::problem(name).is_none() && path.is_absolute() && path.as_os_str().len() <= MAX_RECENT_PATH && path.to_str().is_some()
}

fn pin_ok(path: &std::path::Path) -> bool {
    path.is_absolute() && path.as_os_str().len() <= MAX_RECENT_PATH && path.file_name().is_some() && path.to_str().is_some()
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RecentProject {
    pub name: String,
    pub path: std::path::PathBuf,
    pub opened: u64,
    pub view: Option<SavedView>,
    pub branch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedView {
    pub tabs: Vec<String>,
    pub active: Option<String>,
    pub pan: [f32; 2],
    pub zoom: f32,
    pub label: String,
}

const MAX_BRANCH_BYTES: usize = 1024;
pub const MAX_VIEW_TABS: usize = 64;
const MAX_PAN: f32 = 1.0e7;

impl SavedView {
    fn ok(&self) -> bool {
        let id = |t: &String| archforge_mof::Uuid::parse(t).is_some();
        let (min, max) = (crate::canvas::FIT_LEAST, crate::canvas::ZOOM_RANGE.1);
        self.tabs.len() <= MAX_VIEW_TABS
            && self.tabs.iter().all(id)
            && self.active.as_ref().is_none_or(id)
            && self.pan.iter().all(|v| v.is_finite() && v.abs() <= MAX_PAN)
            && self.zoom.is_finite()
            && (min..=max).contains(&self.zoom)
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            theme: ThemeKind::default(),
            language: "en".to_string(),
            home_banner_closed: false,
            explorer: Explorer::Models,
            panel: Panel::Properties,
            explorer_width: crate::workspace::EXPLORER_DEFAULT,
            panel_width: crate::workspace::PANEL_DEFAULT,
            explorer_collapsed: false,
            panel_collapsed: false,
            recent: Vec::new(),
            pinned: Vec::new(),
            recent_view: RecentView::List,
            recent_sort: RecentSort::LastOpened,
            user_name: String::new(),
            agents: crate::ai_agents::AgentPrefs::default(),
        }
    }
}

impl UiState {
    pub fn remember(&mut self, name: &str, path: &std::path::Path, now: u64) {
        if !recent_ok(name, path) {
            log::warn!("the project {} is not listed on Home: its name or folder does not fit the list", path.display());
            return;
        }
        let (view, branch) = self.recent.iter().find(|r| r.path == path).map(|r| (r.view.clone(), r.branch.clone())).unwrap_or_default();
        self.recent.retain(|r| r.path != path);
        self.recent.insert(0, RecentProject { name: name.to_string(), path: path.to_path_buf(), opened: now, view, branch });
        self.recent.truncate(MAX_RECENT);
    }

    pub fn keep_view(&mut self, path: &std::path::Path, view: SavedView) {
        if let Some(r) = self.recent.iter_mut().find(|r| r.path == path)
            && r.view.as_ref() != Some(&view)
        {
            r.view = Some(view);
        }
    }

    pub fn view_of(&self, path: &std::path::Path) -> Option<&SavedView> {
        self.recent.iter().find(|r| r.path == path).and_then(|r| r.view.as_ref())
    }

    pub fn keep_branch(&mut self, path: &std::path::Path, branch: Option<String>) {
        if let Some(r) = self.recent.iter_mut().find(|r| r.path == path) {
            r.branch = branch.filter(|b| !b.eq_ignore_ascii_case("main"));
        }
    }

    pub fn branch_of(&self, path: &std::path::Path) -> Option<&str> {
        self.recent.iter().find(|r| r.path == path).and_then(|r| r.branch.as_deref())
    }

    pub fn forget(&mut self, path: &std::path::Path) {
        self.recent.retain(|r| r.path != path);
    }

    pub fn pin(&mut self, path: &std::path::Path) {
        if self.pinned.iter().any(|p| p == path) {
            return;
        }
        if !pin_ok(path) {
            log::warn!("{} is not pinned on Home: the folder does not fit the list", path.display());
            return;
        }
        if self.pinned.len() >= MAX_PINNED {
            log::warn!("{} is not pinned: Home pins at most {MAX_PINNED} folders", path.display());
            return;
        }
        self.pinned.push(path.to_path_buf());
    }

    pub fn unpin(&mut self, path: &std::path::Path) {
        self.pinned.retain(|p| p != path);
    }

    pub fn sanitize(&mut self) {
        self.user_name = crate::settings::clean(&self.user_name);
        self.agents.sanitize();
        let pins = self.pinned.len();
        let mut pinned = std::collections::HashSet::new();
        self.pinned.retain(|p| pin_ok(p) && pinned.insert(p.clone()));
        self.pinned.truncate(MAX_PINNED);
        if self.pinned.len() < pins {
            log::warn!("{} of {pins} pinned folders in the preferences were left out", pins - self.pinned.len());
        }
        let before = self.recent.len();
        let mut seen = std::collections::HashSet::new();
        self.recent.retain(|r| recent_ok(&r.name, &r.path) && seen.insert(r.path.clone()));
        self.recent.truncate(MAX_RECENT);
        if self.recent.len() < before {
            log::warn!("{} of {before} recent projects in the preferences were left out", before - self.recent.len());
        }
        for r in &mut self.recent {
            if r.view.as_ref().is_some_and(|v| !v.ok()) {
                log::warn!("the view {} was left in does not read; it opens on no tab", r.path.display());
                r.view = None;
            }
            if let Some(v) = r.view.as_mut() {
                v.label = crate::settings::clean(&v.label);
            }
            r.branch.take_if(|b| b.len() > MAX_BRANCH_BYTES);
        }
    }

    pub fn show_explorer(&mut self, which: Explorer) {
        self.explorer = which;
        self.explorer_collapsed = false;
    }

    pub fn show_panel(&mut self, which: Panel) {
        self.panel = which;
        self.panel_collapsed = false;
    }

    pub fn rail_explorer(&mut self, which: Explorer) {
        if which == self.explorer && !self.explorer_collapsed {
            self.explorer_collapsed = true;
        } else {
            self.show_explorer(which);
        }
    }

    pub fn rail_panel(&mut self, which: Panel) {
        if which == self.panel && !self.panel_collapsed {
            self.panel_collapsed = true;
        } else {
            self.show_panel(which);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RecentView {
    #[default]
    List,
    Gallery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RecentSort {
    #[default]
    LastOpened,
    Name,
}
