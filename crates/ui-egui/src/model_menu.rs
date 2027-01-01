use crate::Shell;
use crate::actions::free;
use crate::canvas::Tool;
use crate::home::off_words;
use crate::i18n::tr;
use crate::kinds::{DiagramKind, ModelRow, active_kind, shows_model};
use crate::state::Explorer;

static SHARED: &[ModelRow] = &[
    ModelRow { key: "model.note", word: || tr("Note"), tool: Tool::Note, choice: None },
    ModelRow { key: "model.link", word: || tr("Link note"), tool: Tool::Link, choice: None },
];

pub(crate) fn rows(kinds: &[&'static dyn DiagramKind]) -> impl Iterator<Item = (Option<&'static str>, &'static ModelRow)> {
    let own = kinds.iter().flat_map(|kind| kind.menu_rows().iter().copied().flatten().map(|row| (Some(kind.kind()), row)));
    own.chain(SHARED.iter().map(|row| (None, row)))
}

fn row(shell: &Shell, id: &str) -> Option<(Option<&'static str>, &'static ModelRow)> {
    let shown = active_kind(shell).map(|k| k.kind());
    rows(shell.kinds).filter(|(_, row)| row.key == id).min_by_key(|(kind, _)| *kind != shown)
}

pub(crate) fn label(shell: &Shell, id: &str) -> Option<String> {
    row(shell, id).map(|(_, row)| (row.word)())
}

pub(crate) fn available(shell: &Shell, id: &str) -> bool {
    row(shell, id).is_some_and(|(kind, row)| can_pick(shell, kind, row))
}

pub(crate) fn run(shell: &mut Shell, id: &str) {
    if let Some((kind, row)) = row(shell, id) {
        pick(shell, kind, row);
    }
}

fn sections_of(kind: Option<&dyn DiagramKind>) -> impl Iterator<Item = &'static [ModelRow]> {
    kind.map_or(&[][..], |k| k.menu_rows()).iter().copied().chain([SHARED])
}

pub(crate) fn offered(shell: &Shell, tool: Tool) -> bool {
    tool != Tool::Link || shows_model(shell)
}

pub fn sections(shell: &Shell) -> Vec<Vec<&'static str>> {
    let rows = |section: &'static [ModelRow]| section.iter().filter(|row| offered(shell, row.tool)).map(|row| row.key).collect();
    sections_of(active_kind(shell)).map(rows).collect()
}

#[cfg(any(test, feature = "testing"))]
pub(crate) fn every_menu(kinds: &[&'static dyn DiagramKind]) -> Vec<Vec<&'static str>> {
    kinds.iter().map(|kind| sections_of(Some(*kind)).flatten().map(|row| row.key).collect()).collect()
}

pub(crate) fn covered(shell: &Shell) -> bool {
    shell.state.explorer == Explorer::SourceControl && (shell.versions.details.is_some() || shell.versions.element.is_some())
}

fn can_pick(shell: &Shell, kind: Option<&str>, row: &ModelRow) -> bool {
    let shown = shell.active.is_some() && active_kind(shell).is_some_and(|k| kind.is_none_or(|wanted| k.kind() == wanted));
    let free = !covered(shell) && free(shell) && !shell.canvas.inspecting_effective();
    shown && offered(shell, row.tool) && free && shell.session.as_ref().is_some_and(|s| !s.read_only())
}

pub(crate) fn pick(shell: &mut Shell, kind: Option<&str>, row: &ModelRow) {
    if can_pick(shell, kind, row) {
        if let Some(choose) = row.choice {
            choose(&mut shell.notation_states);
        }
        crate::canvas::arm(shell, row.tool);
        shell.canvas.popover = None;
        shell.canvas.menu_focus = None;
    }
}

pub(crate) fn why_off(shell: &Shell) -> String {
    if shell.session.is_none() || shell.active.is_none() {
        tr("Open or go back to a project first")
    } else if shell.looking_only() {
        off_words(shell)
    } else if shell.session.as_ref().is_some_and(|s| s.read_only()) {
        tr("The project is busy")
    } else if shell.canvas.inspecting_effective() {
        crate::effective_view::read_only_words()
    } else {
        tr("Show a diagram first")
    }
}
