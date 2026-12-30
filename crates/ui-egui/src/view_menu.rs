use egui::{Rect, pos2};

use crate::Shell;
use crate::actions::{Action, FIND, free};
use crate::canvas::{self, ZOOM_STEP};
use crate::i18n::tr;
use crate::kinds::active_kind;
use crate::state::{Explorer, Panel};

pub const ZOOM_IN: &str = "view.zoom-in";
pub const ZOOM_OUT: &str = "view.zoom-out";
pub const WHOLE: &str = "view.whole";
pub const MINIMAP: &str = "view.minimap";
pub const DIAGRAMS: &str = "view.diagrams";
pub const MODELS: &str = "view.models";
pub const VERSIONS: &str = "view.versions";
pub const CHAT: &str = "view.chat";
pub const APPEARANCE: &str = "view.appearance";
pub const PROPERTIES: &str = "view.properties";
pub const SKILLS: &str = "view.skills";

pub static VIEW_MENU: [&[&str]; 4] =
    [&[FIND], &[ZOOM_IN, ZOOM_OUT, WHOLE, MINIMAP], &[DIAGRAMS, MODELS, VERSIONS], &[CHAT, APPEARANCE, PROPERTIES, SKILLS]];

macro_rules! canvas_row {
    ($id:expr, $word:expr, $run:expr) => {
        Action {
            id: $id,
            label: |_| $word,
            available: drawn,
            run: |s| {
                if drawn(s) {
                    $run(s)
                }
            },
            keys: None,
            search: None,
        }
    };
}

macro_rules! show_row {
    ($id:expr, $word:expr, $rail:ident, $which:expr) => {
        Action {
            id: $id,
            label: |_| $word,
            available: open_here,
            run: |s| {
                if open_here(s) {
                    s.state.$rail($which)
                }
            },
            keys: None,
            search: None,
        }
    };
}

pub(crate) static ROWS: &[Action] = &[
    canvas_row!(ZOOM_IN, tr("Zoom in"), |s: &mut Shell| zoom(s, ZOOM_STEP)),
    canvas_row!(ZOOM_OUT, tr("Zoom out"), |s: &mut Shell| zoom(s, 1.0 / ZOOM_STEP)),
    canvas_row!(WHOLE, tr("Whole diagram"), |s: &mut Shell| s.canvas.fit_pending = true),
    Action {
        id: MINIMAP,
        label: |_| tr("Minimap"),
        available: minimap_fits,
        run: |s| s.canvas.minimap_open ^= minimap_fits(s),
        keys: None,
        search: None,
    },
    show_row!(DIAGRAMS, tr("Diagrams"), rail_explorer, Explorer::Diagrams),
    show_row!(MODELS, tr("Models"), rail_explorer, Explorer::Models),
    show_row!(VERSIONS, tr("Versions"), rail_explorer, Explorer::SourceControl),
    show_row!(CHAT, tr("Chat"), rail_panel, Panel::Agent),
    show_row!(APPEARANCE, tr("Appearance"), rail_panel, Panel::Appearance),
    show_row!(PROPERTIES, tr("Properties"), rail_panel, Panel::Properties),
    show_row!(SKILLS, tr("Skills"), rail_panel, Panel::Skills),
];

fn workspace_shows(shell: &Shell) -> bool {
    shell.project.is_some() && shell.active.is_some()
}

fn open_here(shell: &Shell) -> bool {
    free(shell) && workspace_shows(shell)
}

fn diagram_shows(shell: &Shell) -> bool {
    workspace_shows(shell) && active_kind(shell).is_some() && !crate::model_menu::covered(shell)
}

fn drawn(shell: &Shell) -> bool {
    free(shell) && diagram_shows(shell)
}

fn minimap_fits(shell: &Shell) -> bool {
    drawn(shell) && has_room(shell)
}

pub fn ticked(shell: &Shell, id: &str) -> Option<bool> {
    let (state, here) = (&shell.state, workspace_shows(shell));
    let explorer = |which| here && state.explorer == which && !state.explorer_collapsed;
    let panel = |which| here && state.panel == which && !state.panel_collapsed;
    Some(match id {
        MINIMAP => shell.canvas.minimap_open && diagram_shows(shell) && has_room(shell),
        DIAGRAMS => explorer(Explorer::Diagrams),
        MODELS => explorer(Explorer::Models),
        VERSIONS => explorer(Explorer::SourceControl),
        CHAT => panel(Panel::Agent),
        APPEARANCE => panel(Panel::Appearance),
        PROPERTIES => panel(Panel::Properties),
        SKILLS => panel(Panel::Skills),
        _ => return None,
    })
}

fn has_room(shell: &Shell) -> bool {
    canvas::minimap_room(shell, Rect::from_min_size(pos2(0.0, 0.0), shell.canvas.size))
}

fn zoom(shell: &mut Shell, factor: f32) {
    let centre = shell.canvas.size / 2.0;
    canvas::zoom_by(&mut shell.canvas, factor, centre);
}

pub(crate) fn why_off(shell: &Shell, id: &str) -> String {
    let on_canvas = [ZOOM_IN, ZOOM_OUT, WHOLE, MINIMAP].contains(&id);
    if id == FIND && shell.home_search.cramped {
        tr("Widen the window to search")
    } else if id == FIND {
        tr("Leave the text field first")
    } else if !open_here(shell) {
        tr("Open or go back to a project first")
    } else if on_canvas && !drawn(shell) {
        tr("Show a diagram first")
    } else {
        tr("Make the canvas larger to show the minimap")
    }
}
