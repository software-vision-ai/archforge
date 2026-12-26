//! What the Models explorer's delete dialog asks about, as the narrow context asks for it
//! ([`crate::cx::Request::AskDelete`]), and the default name an element added there takes
//! (`fresh_name`).
//!
//! Every way to delete elements from the model, one or several, in Models, on the canvas and in
//! Properties, says what [`Delete::of`] makes of the removal, before it and after it. All of it is read
//! from the removal itself, run and taken back ([`Taken`]): whether it is refused, what goes, what moves
//! and where. Nothing beside the removal works any of that out, so nothing goes unsaid (AR-992).

use std::collections::{BTreeMap, BTreeSet};

use archforge_diagram::diagram;
use archforge_engine::EngineError;
use archforge_mof::{Obj, Op, Store, Uuid, Value, name_key};
use serde_json::json;

use crate::cx::Session;
use crate::i18n::trn;
use crate::notation_ui::{NotationUi, Removal, before_removal, consequences, label, of, path_names};
use crate::panels::PATH_SEP;

/// What removing some elements together does to the model, all of it, found out by removing them and
/// taking that back ([`archforge_engine::Session::trial`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Taken {
    /// The elements removed, each once.
    pub objs: Vec<Obj>,
    /// Everything that goes, `objs` among it, down to the last part and the lines that show it.
    pub gone: BTreeSet<Obj>,
    /// What stays in another holder than before, with the holder that takes it: what an element among
    /// `objs` hands up as it goes.
    pub moved: Vec<(Obj, Obj)>,
    /// What was handed up first and goes all the same, with the holder that took it last: a set in a
    /// package that hands it up, whose last member goes too.
    pub passed: BTreeMap<Obj, Obj>,
    /// The diagrams that stay and belong to another element than before, with that element.
    pub diagrams: Vec<(Obj, Obj)>,
    /// What stays, where it was, and names something that goes no more, with that: a constraint that
    /// constrained it, or a generalization set it was in.
    pub loses: Vec<(Obj, Obj)>,
}

impl Taken {
    /// What `element.remove` does with `objs` in the model of `session`, which is as before
    /// afterwards; its refusal where it refuses them.
    pub fn by(session: &mut Session, objs: &[Obj]) -> Result<Taken, EngineError> {
        let mut seen = BTreeSet::new();
        let objs: Vec<Obj> = objs.iter().copied().filter(|o| seen.insert(*o)).collect();
        let ids: Vec<String> = objs.iter().filter_map(|o| session.doc().uuid(*o).ok()).map(|u| u.to_string()).collect();
        let (gone, held, belong, loses) = session.trial("element.remove", &json!({ "ids": ids }), |after, delta| {
            let ops = delta.map(|d| d.0.as_slice()).unwrap_or_default();
            let destroyed = ops.iter().filter_map(|op| if let Op::Destroy { obj, .. } = op { Some(*obj) } else { None });
            let gone: BTreeSet<Obj> = destroyed.filter(|o| !after.is_alive(*o)).collect();
            // Whatever was put into a holder, with the last one that took it, which only the change still
            // tells of what went after that. A value that merely names something holds nothing.
            let holds = |p| after.universe().prop(p).is_some_and(|p| p.is_composite);
            let put = ops.iter().filter_map(|op| match op {
                Op::Insert { obj, prop, value, .. } | Op::Set { obj, prop, new: value, .. } if holds(*prop) => Some((value.as_ref()?, *obj)),
                _ => None,
            });
            let held: BTreeMap<Obj, Obj> = put.collect();
            let set = ops.iter().filter_map(|op| match op {
                Op::Set { obj, prop, .. } if *prop == diagram::ELEMENT => Some(*obj),
                _ => None,
            });
            let belong: Vec<(Obj, Obj)> = set.filter_map(|d| Some((d, belongs_to(after, d)?))).collect();
            let taken_out = ops.iter().filter_map(|op| match op {
                Op::Remove { obj, prop, value, .. } | Op::Set { obj, prop, old: value, .. } if !holds(*prop) && *prop != diagram::ELEMENT => {
                    Some((*obj, value.as_ref()?))
                }
                _ => None,
            });
            let loses: Vec<(Obj, Obj)> = taken_out.filter(|(o, lost)| after.is_alive(*o) && gone.contains(lost)).collect();
            (gone, held, belong, loses)
        })?;
        let store = session.doc();
        let handed = held.into_iter().filter(|(o, to)| holder(store, *o).is_some_and(|was| was != *to));
        let (passed, moved): (Vec<_>, Vec<_>) = handed.partition(|(o, _)| gone.contains(o));
        let passed = passed.into_iter().collect();
        let mut seen = BTreeSet::new();
        let diagrams = belong.into_iter().filter(|(d, to)| belongs_to(store, *d) != Some(*to) && seen.insert(*d)).collect();
        Ok(Taken { objs, gone, moved, passed, diagrams, loses })
    }

    /// What goes besides the elements removed, in the order it was made.
    pub fn along(&self) -> impl Iterator<Item = Obj> + '_ {
        let named: BTreeSet<Obj> = self.objs.iter().copied().collect();
        self.gone.iter().copied().filter(move |o| !named.contains(o))
    }

    /// What goes besides the elements removed though what holds it stays: what no element removed, and
    /// nothing that goes with one, takes along as its own. What holds it is what did as it went: no longer
    /// the package that handed it up.
    pub fn beside<'a>(&'a self, store: &'a Store) -> impl Iterator<Item = Obj> + 'a {
        let last = |o: Obj| self.passed.get(&o).copied().or_else(|| holder(store, o));
        self.along().filter(move |o| last(*o).is_none_or(|h| !self.gone.contains(&h)))
    }

    /// Whether one element is removed, which "it" then means.
    pub fn one(&self) -> bool {
        self.objs.len() == 1
    }
}

/// What holds `o`.
fn holder(store: &Store, o: Obj) -> Option<Obj> {
    store.container(o).ok().flatten().map(|(holder, _)| holder)
}

/// The element the diagram `d` belongs to.
fn belongs_to(store: &Store, d: Obj) -> Option<Obj> {
    store.get(d, diagram::ELEMENT).ok().as_ref().and_then(Value::as_ref)
}

/// A removal the dialog asks about, with all that is said of it before and after: what goes, named, and
/// what goes with it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Delete {
    pub ids: Vec<Uuid>,
    /// Everything that goes, `ids` among it, however little of it is said: two removals may read the same
    /// and take different things. What only says how something that goes is drawn is not among it: a
    /// line's bends, which each new route makes anew, its labels, and the style of a line, a card or a
    /// diagram, which come and go as they are set and cleared.
    pub gone: BTreeSet<Uuid>,
    /// Everything that stays and is changed, however little of it is said too: what is handed up, the
    /// diagrams among it, with what takes it, and what names something that goes, with that.
    pub changed: BTreeSet<(Uuid, Uuid)>,
    /// What one element is called ([`label`]); of several, how many there are.
    pub name: String,
    /// What goes with them, as their notation counts and words it, one finished sentence each, in the
    /// order the dialog lists them ([`NotationUi::consequences`]). Any of it is a reason to ask.
    pub consequences: Vec<String>,
    /// The diagrams they disappear from: those that show one as a card or a line, each once
    /// ([`crate::editing::diagrams_showing`]), not the diagrams that belong to them.
    pub diagrams: usize,
    /// The cards the canvas asked from, when it did and each element has one there: the dialog then
    /// offers to take them off that diagram alone.
    pub nodes: Vec<Uuid>,
    /// Those of the elements that hand something up as they go.
    pub hands_to: Vec<HandsTo>,
    /// Whether one of the elements takes what it holds along, as every one does that hands nothing up
    /// ([`NotationUi::hands_up`]).
    pub takes: bool,
    /// What else their notation says of the removal, no reason to ask on its own.
    pub removal: Removal,
    /// The state of the model all of it is of ([`Delete::state`]).
    pub at: (u64, u64),
}

/// An element that hands what it holds up as it goes (one nested in another): the dialog and the
/// toast say where that went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandsTo {
    /// What it is called ([`called`]).
    pub name: String,
    /// The element above it that stays, which takes what it hands up.
    pub to_id: Uuid,
    /// What that one is called ([`called`]).
    pub to: String,
    /// Whether anything it holds moves there; its diagrams alone do otherwise.
    pub held: bool,
    /// Whether some of what it holds goes as an element removed with it, so the rest alone moves.
    pub rest: bool,
}

impl Delete {
    /// The removal of `objs` together in the model of `session`, asked from their cards `nodes`, or from
    /// no card; where the model refuses it, why, in the user's words: of one element as its notation
    /// words it ([`NotationUi::remove_refusal`]), else as the command's refusal is said.
    pub fn of(uis: &[&'static dyn NotationUi], session: &mut Session, objs: &[Obj], nodes: Vec<Uuid>) -> Result<Delete, String> {
        let taken = Taken::by(session, objs);
        let store = session.doc();
        let taken = taken.map_err(|e| {
            let own = match (&e, objs) {
                (EngineError::Failed { .. }, [one]) => of(uis, store, *one).and_then(|ui| ui.remove_refusal(uis, store, *one)),
                _ => None,
            };
            own.unwrap_or_else(|| crate::panels::refusal(uis, &e))
        })?;
        let objs = taken.objs.as_slice();
        let changed = taken.moved.iter().chain(&taken.diagrams).chain(&taken.loses);
        let drawing =
            |o: &Obj| store.class_of(*o).is_ok_and(|c| [archforge_diagram::POINT, archforge_diagram::LABEL, archforge_diagram::STYLE].contains(&c));
        Ok(Delete {
            ids: objs.iter().filter_map(|o| store.uuid(*o).ok()).collect(),
            gone: taken.gone.iter().filter(|o| !drawing(o)).filter_map(|o| store.uuid(*o).ok()).collect(),
            changed: changed.filter_map(|(o, by)| Some((store.uuid(*o).ok()?, store.uuid(*by).ok()?))).collect(),
            name: match objs {
                // An unnamed line's element by its ends (AR-216).
                [one] => label(uis, store, *one),
                _ => trn("{n} element", "{n} elements", u64::try_from(objs.len()).unwrap_or(u64::MAX)),
            },
            consequences: consequences(uis, store, &taken),
            diagrams: crate::editing::diagrams_showing(store, objs),
            nodes,
            hands_to: hands_to(uis, store, &taken),
            takes: objs.iter().any(|o| !of(uis, store, *o).is_some_and(|ui| ui.hands_up(store, *o))),
            removal: before_removal(uis, store, &taken),
            at: Delete::state(session),
        })
    }

    /// Which state the model of `session` is in: its undo history and its count of changes
    /// ([`Store::changes`]), as an undo brings an earlier revision back.
    pub fn state(session: &Session) -> (u64, u64) {
        (session.history(), session.doc().changes())
    }
}

/// What each element is called that a removal moves something from or to, elements or diagrams, in all that
/// is said of it: its name ([`label`]), or its path where another of them is called the same.
pub fn called(uis: &[&'static dyn NotationUi], store: &Store, taken: &Taken) -> BTreeMap<Obj, String> {
    let from = taken.moved.iter().filter_map(|(o, _)| holder(store, *o)).chain(taken.diagrams.iter().filter_map(|(d, _)| belongs_to(store, *d)));
    let to = taken.moved.iter().chain(&taken.diagrams).map(|(_, to)| *to);
    let mut called: BTreeMap<Obj, String> = from.chain(to).map(|o| (o, label(uis, store, o))).collect();
    let mut alike: BTreeMap<String, usize> = BTreeMap::new();
    for name in called.values() {
        *alike.entry(name_key(name)).or_default() += 1;
    }
    for (o, name) in &mut called {
        if alike.get(&name_key(name)).is_some_and(|n| *n > 1) {
            let mut path = path_names(store, *o);
            path.pop();
            path.push(std::mem::take(name));
            *name = path.join(PATH_SEP);
        }
    }
    called
}

/// Those of the elements removed that hand something up, each with what takes it.
fn hands_to(uis: &[&'static dyn NotationUi], store: &Store, taken: &Taken) -> Vec<HandsTo> {
    let called = called(uis, store, taken);
    let hands = |o: &Obj| {
        let held = taken.moved.iter().find(|(x, _)| holder(store, *x) == Some(*o));
        let diagram = taken.diagrams.iter().find(|(d, _)| belongs_to(store, *d) == Some(*o));
        let (_, to) = held.or(diagram)?;
        Some(HandsTo {
            name: called.get(o)?.clone(),
            to_id: store.uuid(*to).ok()?,
            to: called.get(to)?.clone(),
            held: held.is_some(),
            rest: taken.objs.iter().any(|x| holder(store, *x) == Some(*o)),
        })
    };
    taken.objs.iter().filter_map(hands).collect()
}

/// A default name no sibling has, its stem and a number: `Note 2`, or `note_2` when `snake`; none
/// past ten thousand.
pub fn fresh_name(stem: &str, taken: impl Iterator<Item = String>, snake: bool) -> Option<String> {
    let taken: BTreeSet<String> = taken.map(|n| n.to_lowercase()).collect();
    (1..=10_000u32).map(|n| if snake { format!("{stem}_{n}") } else { format!("{stem} {n}") }).find(|name| !taken.contains(&name.to_lowercase()))
}
