use archforge_mof::{Obj, Store};

pub(crate) use archforge_shell_api::kinds::{DiagramKind, DiagramType, Home, MenuRow, ModelRow, OwnerGone, Press, ToolUse, diagram_icon};

use crate::Shell;

pub(crate) fn kind_of(shell: &Shell, store: &Store, d: Obj) -> Option<&'static dyn DiagramKind> {
    archforge_shell_api::kinds::kind_of(shell.kinds, store, d)
}

pub(crate) fn diagram_word(kinds: &[&'static dyn DiagramKind], store: &Store, d: Obj) -> Option<String> {
    let ty = archforge_shell_api::kinds::diagram_type(kinds, store, d).map(|t| (t.word)());
    ty.or_else(|| archforge_shell_api::kinds::kind_of(kinds, store, d).map(|k| k.word()))
}

pub(crate) fn popover_takes_keys(shell: &Shell) -> bool {
    let of_the_shell = shell.canvas.popover.is_some_and(|key| [crate::canvas::MORE, crate::canvas::MORE_TOOLS].contains(&key));
    of_the_shell || archforge_shell_api::kinds::popover_takes_keys(shell.kinds, &shell.canvas)
}

pub(crate) fn active_kind(shell: &Shell) -> Option<&'static dyn DiagramKind> {
    archforge_shell_api::kinds::active_kind(shell.kinds, &shell.canvas, shell.session.as_ref())
}

pub(crate) fn active_type(shell: &Shell) -> Option<&'static DiagramType> {
    archforge_shell_api::kinds::active_type(shell.kinds, &shell.canvas, shell.session.as_ref())
}

pub(crate) fn shows_model(shell: &Shell) -> bool {
    let (Some(kind), Some(session)) = (active_kind(shell).map(|k| k.kind()), shell.session.as_ref()) else { return true };
    let Some(notation) = session.view().of_kind(kind) else { return true };
    session.doc().universe().classes().any(|class| notation.shows(kind, class) || notation.connects(kind, class))
}
