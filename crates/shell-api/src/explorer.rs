//! What the Models explorer's delete dialog asks about, as the narrow context asks for it
//! ([`crate::cx::Request::AskDelete`]), and the default name an element added there takes
//! (`fresh_name`).
//!
//! Every way to delete elements from the model, one or several, in Models, on the canvas and in
//! Properties, asks what [`Delete::of`] makes of all that it deletes, so each says the same of the
//! same removal (AR-992).

use std::collections::BTreeSet;

use archforge_mof::{Obj, Store, Uuid};

use crate::i18n::trn;
use crate::notation_ui::{NotationUi, before_removal, consequences, label, of};

/// A removal the dialog asks about: what goes, named, and what goes with it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Delete {
    pub ids: Vec<Uuid>,
    /// What one element is called ([`label`]); of several, how many there are.
    pub name: String,
    /// What goes with them, as their notation counts and words it, one finished sentence each, in the
    /// order the dialog lists them ([`NotationUi::consequences`]).
    pub consequences: Vec<String>,
    /// The diagrams they disappear from: those that show one as a card or a line, each once
    /// ([`crate::editing::diagrams_showing`]), not the diagrams that belong to them.
    pub diagrams: usize,
    /// The cards the canvas asked from, when it did and each element has one there: the dialog then
    /// offers to take them off that diagram alone.
    pub nodes: Vec<Uuid>,
    /// Those of the elements whose contents move up instead of going with them.
    pub hands_to: Vec<HandsTo>,
    /// What the removal hands up, as its notation counts and words it, one finished sentence each
    /// ([`Removal::handed_up`]), listed after what happens to what the elements hold.
    ///
    /// [`Removal::handed_up`]: crate::notation_ui::Removal::handed_up
    pub handed_up: Vec<String>,
}

/// An element that hands what it holds up as it goes (one nested in another): the dialog and the
/// toast say where that went.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HandsTo {
    /// What it is called.
    pub name: String,
    /// The name of the element above it that stays, which takes what it holds.
    pub to: String,
    /// Whether it holds anything.
    pub held: bool,
}

impl Delete {
    /// The removal of `objs` together, asked from their cards `nodes`, or from no card.
    pub fn of(uis: &[&'static dyn NotationUi], store: &Store, objs: &[Obj], nodes: Vec<Uuid>) -> Delete {
        Delete {
            ids: objs.iter().filter_map(|o| store.uuid(*o).ok()).collect(),
            name: match objs {
                // An unnamed line's element by its ends (AR-216).
                [one] => label(uis, store, *one),
                _ => trn("{n} element", "{n} elements", u64::try_from(objs.len()).unwrap_or(u64::MAX)),
            },
            consequences: consequences(uis, store, objs),
            diagrams: crate::editing::diagrams_showing(store, objs),
            nodes,
            hands_to: hands_to(uis, store, objs),
            handed_up: before_removal(uis, store, objs).handed_up,
        }
    }
}

/// Those of `objs` that hand what they hold up, each to the first element above it that stays; one whose
/// topmost holder goes too hands nothing up.
fn hands_to(uis: &[&'static dyn NotationUi], store: &Store, objs: &[Obj]) -> Vec<HandsTo> {
    let going: BTreeSet<Obj> = objs.iter().copied().collect();
    let above = |o: Obj| of(uis, store, o).and_then(|ui| ui.hands_up(store, o));
    let taker = |o: Obj| {
        let (mut to, mut seen) = (above(o)?, BTreeSet::new());
        while going.contains(&to) {
            // A loop of holders, which only a damaged store has, has none that stays.
            if !seen.insert(to) {
                return None;
            }
            to = above(to)?;
        }
        Some(to)
    };
    let hands = |o: &Obj| {
        let held = of(uis, store, *o).is_some_and(|ui| ui.has_children(store, *o));
        Some(HandsTo { name: label(uis, store, *o), to: archforge_core::name_of(store, taker(*o)?), held })
    };
    objs.iter().filter_map(hands).collect()
}

/// A default name no sibling has, its stem and a number: `Note 2`, or `note_2` when `snake`; none
/// past ten thousand.
pub fn fresh_name(stem: &str, taken: impl Iterator<Item = String>, snake: bool) -> Option<String> {
    let taken: BTreeSet<String> = taken.map(|n| n.to_lowercase()).collect();
    (1..=10_000u32).map(|n| if snake { format!("{stem}_{n}") } else { format!("{stem} {n}") }).find(|name| !taken.contains(&name.to_lowercase()))
}
