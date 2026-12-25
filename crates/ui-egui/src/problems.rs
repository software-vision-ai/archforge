//! The problems the shell shows (from the design's cards "ER ·
//! Canvas · Problems and a note" and "ER · Properties · Problems"): what the rules refuse in a
//! notation's elements, or what an element still waits for. Each is named by the element it sits
//! on, so the canvas can badge the node or line and Properties can list and select it. Each
//! notation finds its own (`NotationUi::problems`), asked once a change and never once a frame.
//! The engine's `rules::problems` stays the rule of record for the whole store; this list is the
//! user's view of it, in the user's words. What a selection shows of it is
//! `archforge_shell_api::problems::of`, which the shared Problems section reads.

use std::collections::BTreeMap;

use archforge_engine::Revision;
use archforge_mof::{Obj, Store};
use archforge_notations::Session;

pub use archforge_shell_api::notation_ui::Problem;

use crate::notation_ui::NotationUi;

/// Every problem of the store at the revision `at`, each notation's in turn, on the element the user
/// would fix it on.
pub(crate) fn all(uis: &[&'static dyn NotationUi], store: &Store, at: Revision) -> Vec<Problem> {
    let mut out = Vec::new();
    for ui in uis {
        ui.problems(uis, store, at, &mut out);
    }
    out
}

/// The problems at the revision `at` by the element they sit on.
pub(crate) fn by_element(uis: &[&'static dyn NotationUi], store: &Store, at: Revision) -> BTreeMap<Obj, Vec<String>> {
    let mut out: BTreeMap<Obj, Vec<String>> = BTreeMap::new();
    for p in all(uis, store, at) {
        out.entry(p.element).or_default().push(p.text);
    }
    out
}

/// The problems last found, by the element they sit on, kept with what they were found at: the
/// notations asked, the session's revision with how many changes its store had applied, and the
/// language of their words. A frame over the model as it was looks for none (AR-912).
#[derive(Default)]
pub(crate) struct Kept {
    at: Option<((usize, usize), Revision, u64, &'static str)>,
    by_element: BTreeMap<Obj, Vec<String>>,
}

impl Kept {
    /// The problems, by the element they sit on.
    pub(crate) fn by_element(&self) -> &BTreeMap<Obj, Vec<String>> {
        &self.by_element
    }

    /// Looks for the problems of `session` again when they were last found at anything else than
    /// it is at now.
    pub(crate) fn refresh(&mut self, uis: &[&'static dyn NotationUi], session: &Session) {
        let (store, token) = (session.doc(), session.token());
        let at = Some(((uis.as_ptr().addr(), uis.len()), token, store.changes(), crate::i18n::language()));
        if self.at != at {
            *self = Kept { at, by_element: by_element(uis, store, token) };
        }
    }
}
