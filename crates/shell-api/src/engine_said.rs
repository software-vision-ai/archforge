use archforge_engine::{EngineError, Reason};

use crate::i18n::{fmt, tr};
use crate::notation_ui::NotationUi;

pub fn disabled(uis: &[&'static dyn NotationUi], reason: &str) -> Option<String> {
    Some(match reason {
        archforge_engine::cmd::edit::NOTHING_TO_UNDO => tr("There is nothing to undo."),
        archforge_engine::cmd::edit::NOTHING_TO_REDO => tr("There is nothing to redo."),
        archforge_core::skills::NO_MODEL => tr("The project has no model root yet."),
        archforge_core::skills::NO_SKILLS => tr("There is no skill yet."),
        archforge_diagram::commands::NO_DIAGRAMS => tr("There is no diagram yet."),
        archforge_diagram::project::NO_ELEMENTS => tr("There is nothing to remove or describe yet."),
        _ => return uis.iter().find_map(|ui| ui.disabled(reason)),
    })
}

pub(crate) fn reason(reason: &Reason) -> Option<String> {
    Some(match reason {
        Reason::StaleRevision { expected: Some(_), .. } => {
            tr("The model has changed since it was read, or another project was read. Read it again and retry. Nothing was changed.")
        }
        Reason::StaleRevision { expected: None, .. } => {
            tr("The change does not name the revision of the model it is for. Read the model and retry. Nothing was changed.")
        }
        Reason::ReplacementIsRemoved => tr("A diagram cannot replace itself as it is removed. Choose another diagram as the replacement."),
        Reason::OneReplacement => tr("Choose either an existing diagram or a new one as the replacement, not both."),
        Reason::NameNotText => tr("A name has to be text."),
        Reason::ReplacementNotNeeded { diagram } => {
            fmt(&tr("{diagram} is not a default diagram, so it is removed without a replacement."), &[("diagram", diagram)])
        }
        Reason::NotReplacement { diagram, package } => fmt(
            &tr("{diagram} is not another diagram of {package} of the same kind, so it cannot replace the diagram being removed."),
            &[("diagram", diagram), ("package", package)],
        ),
        _ => return None,
    })
}

pub(crate) fn said(e: &EngineError) -> String {
    match e {
        EngineError::InteractionRunning => tr("Another change is still under way. Try again once it ends."),
        EngineError::Poisoned { .. } => tr("The model could not be put back as it was after a failure. Reopen the project to go on."),
        EngineError::NotInBatch { .. } => tr("Undo and redo cannot run as part of another change."),
        other => {
            log::warn!("an engine error said as an internal one: {other}");
            tr("This could not be done because of an internal error. Nothing was changed.")
        }
    }
}
