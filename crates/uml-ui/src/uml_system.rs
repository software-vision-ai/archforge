use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::tr;
use archforge_shell_api::kinds::DiagramKind;
use archforge_shell_api::notation_ui::NotationUi;

use crate::uml_choose::{self, Choice, Words};
use crate::uml_panel::OwnerRow;
use crate::uml_use_case::UmlUseCaseKind;
use crate::uml_use_cases::owner_rows;

pub(crate) const TOOL: &str = "system-boundary";

#[derive(Debug)]
struct Existing {
    diagram: Uuid,
    at: (f64, f64),
}

impl Choice for Existing {
    fn id(&self) -> &'static str {
        "workspace.choose-system"
    }

    fn words(&self) -> Words {
        Words {
            title: tr("Choose a system"),
            line: tr("Select a class or component from Models."),
            search: tr("Find a system"),
            nothing: tr("The model has no class and no component yet. Choose New class or New component in the menu of System boundary."),
            no_match: tr("No class or component matches. Type another name or package."),
        }
    }

    fn rows(&self, uis: &[&'static dyn NotationUi], store: &Store) -> Vec<OwnerRow> {
        store.by_uuid(self.diagram).map(|d| owner_rows(uis, store, archforge_uml::contexts::systems(store, d))).unwrap_or_default()
    }

    fn over(&self, store: &Store) -> Option<String> {
        store.by_uuid(self.diagram).is_none().then(|| tr("The diagram was removed, so no system was placed."))
    }

    fn chosen(&self, cx: &mut Ctx, id: Uuid) {
        if let Some(d) = cx.session.as_ref().and_then(|s| s.doc().by_uuid(self.diagram)) {
            UmlUseCaseKind.drop(cx, d, id, self.at);
        }
    }
}

pub(crate) fn place(cx: &mut Ctx, d: Obj, at: (f64, f64)) {
    let Some(diagram) = cx.session.as_ref().and_then(|s| s.doc().uuid(d).ok()) else { return };
    uml_choose::open(cx, Box::new(Existing { diagram, at }));
}
