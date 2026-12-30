use std::collections::{BTreeMap, BTreeSet};

use archforge_diagram::diagram;
use archforge_engine::EngineError;
use archforge_mof::{Obj, Op, Store, Uuid, Value, name_key};
use serde_json::json;

use crate::cx::Session;
use crate::i18n::trn;
use crate::notation_ui::{NotationUi, Removal, before_removal, consequences, label, of, path_names};
use crate::panels::PATH_SEP;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Taken {
    pub objs: Vec<Obj>,
    pub gone: BTreeSet<Obj>,
    pub moved: Vec<(Obj, Obj)>,
    pub passed: BTreeMap<Obj, Obj>,
    pub diagrams: Vec<(Obj, Obj)>,
    pub loses: Vec<(Obj, Obj)>,
}

impl Taken {
    pub fn by(session: &mut Session, objs: &[Obj]) -> Result<Taken, EngineError> {
        let mut seen = BTreeSet::new();
        let objs: Vec<Obj> = objs.iter().copied().filter(|o| seen.insert(*o)).collect();
        let ids: Vec<String> = objs.iter().filter_map(|o| session.doc().uuid(*o).ok()).map(|u| u.to_string()).collect();
        let (gone, held, belong, loses) = session.trial("element.remove", &json!({ "ids": ids }), |after, delta| {
            let ops = delta.map(|d| d.0.as_slice()).unwrap_or_default();
            let destroyed = ops.iter().filter_map(|op| if let Op::Destroy { obj, .. } = op { Some(*obj) } else { None });
            let gone: BTreeSet<Obj> = destroyed.filter(|o| !after.is_alive(*o)).collect();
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

    pub fn along(&self) -> impl Iterator<Item = Obj> + '_ {
        let named: BTreeSet<Obj> = self.objs.iter().copied().collect();
        self.gone.iter().copied().filter(move |o| !named.contains(o))
    }

    pub fn beside<'a>(&'a self, store: &'a Store) -> impl Iterator<Item = Obj> + 'a {
        let last = |o: Obj| self.passed.get(&o).copied().or_else(|| holder(store, o));
        self.along().filter(move |o| last(*o).is_none_or(|h| !self.gone.contains(&h)))
    }

    pub fn one(&self) -> bool {
        self.objs.len() == 1
    }
}

fn holder(store: &Store, o: Obj) -> Option<Obj> {
    store.container(o).ok().flatten().map(|(holder, _)| holder)
}

fn belongs_to(store: &Store, d: Obj) -> Option<Obj> {
    store.get(d, diagram::ELEMENT).ok().as_ref().and_then(Value::as_ref)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Delete {
    pub ids: Vec<Uuid>,
    pub gone: BTreeSet<Uuid>,
    pub changed: BTreeSet<(Uuid, Uuid)>,
    pub name: String,
    pub consequences: Vec<String>,
    pub diagrams: usize,
    pub nodes: Vec<Uuid>,
    pub hands_to: Vec<HandsTo>,
    pub takes: bool,
    pub removal: Removal,
    pub at: (u64, u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandsTo {
    pub name: String,
    pub to_id: Uuid,
    pub to: String,
    pub held: bool,
    pub rest: bool,
}

impl Delete {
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

    pub fn state(session: &Session) -> (u64, u64) {
        (session.history(), session.doc().changes())
    }
}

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

pub fn fresh_name(stem: &str, taken: impl Iterator<Item = String>, snake: bool) -> Option<String> {
    let taken: BTreeSet<String> = taken.map(|n| n.to_lowercase()).collect();
    (1..=10_000u32).map(|n| if snake { format!("{stem}_{n}") } else { format!("{stem} {n}") }).find(|name| !taken.contains(&name.to_lowercase()))
}
