use std::collections::BTreeMap;

use archforge_engine::Revision;
use archforge_mof::{Obj, Store};
use archforge_notations::Session;

pub use archforge_shell_api::notation_ui::Problem;

use crate::notation_ui::NotationUi;

pub(crate) fn all(uis: &[&'static dyn NotationUi], store: &Store, at: Revision) -> Vec<Problem> {
    let mut out = Vec::new();
    for ui in uis {
        ui.problems(uis, store, at, &mut out);
    }
    out
}

pub(crate) fn by_element(uis: &[&'static dyn NotationUi], store: &Store, at: Revision) -> BTreeMap<Obj, Vec<String>> {
    let mut out: BTreeMap<Obj, Vec<String>> = BTreeMap::new();
    for p in all(uis, store, at) {
        out.entry(p.element).or_default().push(p.text);
    }
    out
}

#[derive(Default)]
pub(crate) struct Kept {
    at: Option<((usize, usize), Revision, u64, &'static str)>,
    by_element: BTreeMap<Obj, Vec<String>>,
}

impl Kept {
    pub(crate) fn by_element(&self) -> &BTreeMap<Obj, Vec<String>> {
        &self.by_element
    }

    pub(crate) fn refresh(&mut self, uis: &[&'static dyn NotationUi], session: &Session) {
        let (store, token) = (session.doc(), session.token());
        let at = Some(((uis.as_ptr().addr(), uis.len()), token, store.changes(), crate::i18n::language()));
        if self.at != at {
            *self = Kept { at, by_element: by_element(uis, store, token) };
        }
    }
}
