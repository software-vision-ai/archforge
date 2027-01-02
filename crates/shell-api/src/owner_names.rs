use std::borrow::Cow;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};

use archforge_mof::{Obj, Store, Uuid, name_key};

use crate::i18n::{fmt, tr};
use crate::kinds::OwnerFace;
use crate::notation_ui::{NotationUi, path_up};
use crate::panels::PATH_SEP;
use crate::ux::Icon;

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub of: Obj,
    pub name: String,
    pub unnamed: bool,
    pub up: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub id: Uuid,
    pub step: usize,
    pub face: Option<Face>,
}

impl Offer {
    pub fn told(&self, step: usize) -> Option<&str> {
        self.face.iter().flat_map(|face| &face.told).find(|(of, _)| *of == step).map(|(_, said)| said.as_str())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    pub icon: &'static Icon,
    pub word: usize,
    pub alike: bool,
    pub told: Vec<(usize, String)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct OwnerNames {
    pub steps: Vec<Step>,
    pub words: Vec<String>,
    pub offers: Vec<Offer>,
}

impl Step {
    pub fn read(uis: &[&'static dyn NotationUi], store: &Store, of: Obj, up: Option<usize>) -> Step {
        let name = archforge_core::name_of(store, of);
        let unnamed = name.trim().is_empty();
        let without = || crate::notation_ui::of(uis, store, of).and_then(|ui| ui.unnamed(store, of)).unwrap_or_else(|| tr("Unnamed"));
        Step { of, name: if unnamed { without() } else { name }, unnamed, up }
    }

    pub fn in_full(&self, uis: &[&'static dyn NotationUi], store: &Store) -> Option<String> {
        crate::notation_ui::of(uis, store, self.of).filter(|_| self.unnamed)?.unnamed_in_full(store, self.of)
    }
}

fn step_of(steps: &mut Vec<Step>, places: &mut HashMap<Obj, usize>, uis: &[&'static dyn NotationUi], store: &Store, o: Obj) -> Option<usize> {
    let added: Vec<Obj> = path_up(store, o).take_while(|x| !places.contains_key(x)).collect();
    let mut up = added.last().map_or(Some(o), |top| store.container(*top).ok().flatten().map(|(c, _)| c)).and_then(|c| places.get(&c).copied());
    for of in added.into_iter().rev() {
        places.insert(of, steps.len());
        steps.push(Step::read(uis, store, of, up));
        up = steps.len().checked_sub(1);
    }
    up
}

pub fn told_name(name: &str, by: &str) -> String {
    fmt(&tr("{name} ({kind})"), &[("name", name), ("kind", by)])
}

impl OwnerNames {
    pub fn read(uis: &[&'static dyn NotationUi], store: &Store, owners: Vec<Obj>, face: Option<fn(&Store, Obj) -> OwnerFace>) -> OwnerNames {
        let (mut read, keys) = OwnerNames::told_apart(uis, store, owners, face);
        read.find_names_alike(&keys);
        read
    }

    pub fn rows(uis: &[&'static dyn NotationUi], store: &Store, owners: Vec<Obj>, face: impl Fn(&Store, Obj) -> OwnerFace) -> OwnerNames {
        OwnerNames::told_apart(uis, store, owners, Some(face)).0
    }

    fn told_apart(
        uis: &[&'static dyn NotationUi],
        store: &Store,
        owners: Vec<Obj>,
        face: Option<impl Fn(&Store, Obj) -> OwnerFace>,
    ) -> (OwnerNames, Vec<String>) {
        let mut read = OwnerNames::default();
        let mut places = HashMap::with_capacity(owners.len());
        for o in owners {
            let Ok(id) = store.uuid(o) else { continue };
            let Some(step) = (match face {
                Some(_) => step_of(&mut read.steps, &mut places, uis, store, o),
                None => {
                    read.steps.push(Step::read(uis, store, o, None));
                    read.steps.len().checked_sub(1)
                }
            }) else {
                continue;
            };
            let face = face.as_ref().map(|face| {
                let shown = face(store, o);
                let word = read.words.iter().position(|word| *word == shown.word).unwrap_or_else(|| {
                    read.words.push(shown.word);
                    read.words.len().saturating_sub(1)
                });
                Face { icon: shown.icon, word, alike: false, told: Vec::new() }
            });
            read.offers.push(Offer { id, step, face });
        }
        let Some(face) = face else { return (read, Vec::new()) };
        read.name_unnamed_in_full(uis, store);
        let keys: Vec<String> = read.steps.iter().map(|step| name_key(&step.name)).collect();
        read.tell_rows_apart(&keys, |o| face(store, o).word);
        (read, keys)
    }

    fn name_unnamed_in_full(&mut self, uis: &[&'static dyn NotationUi], store: &Store) {
        let unnamed = self.steps.iter().filter(|step| step.unnamed);
        let mut same: HashMap<(Option<usize>, &str), Vec<usize>> = unnamed.map(|step| ((step.up, step.name.as_str()), Vec::new())).collect();
        if same.is_empty() {
            return;
        }
        for (i, step) in self.steps.iter().enumerate() {
            same.entry((step.up, &step.name)).and_modify(|steps| steps.push(i));
        }
        let in_full = |i: &usize| Some((*i, self.steps.get(*i)?.in_full(uis, store)?));
        let mut told: Vec<(usize, String)> = Vec::new();
        for alike in same.into_values().filter(|same| same.len() > 1) {
            let full: Vec<(usize, String)> = alike.iter().filter_map(in_full).collect();
            if full.len() < alike.len() || full.iter().any(|(_, name)| full.first().is_some_and(|(_, first)| first != name)) {
                told.extend(full);
            }
        }
        for (i, full) in told {
            if let Some(step) = self.steps.get_mut(i) {
                step.name = full;
            }
        }
    }

    fn find_names_alike(&mut self, keys: &[String]) {
        let called = |offer: &Offer| {
            let word = offer.face.as_ref()?.word;
            let numbered = offer.told(offer.step).map(|said| (Cow::from(name_key(said)), word));
            Some([Some((Cow::from(keys.get(offer.step)?), word)), numbered])
        };
        let called: Vec<_> = self.offers.iter().map(|offer| called(offer).unwrap_or_default()).collect();
        let mut same: HashMap<_, usize> = HashMap::new();
        for name in called.iter().flatten().flatten() {
            *same.entry(name).or_default() += 1;
        }
        for (offer, called) in self.offers.iter_mut().zip(&called) {
            if let Some(face) = &mut offer.face {
                face.alike = called.iter().flatten().any(|name| same.get(name).is_some_and(|n| *n > 1));
            }
        }
    }

    fn tell_rows_apart(&mut self, keys: &[String], kind_of: impl Fn(Obj) -> String) {
        let mut reads: Vec<String> = Vec::with_capacity(self.steps.len());
        for (step, key) in self.steps.iter().zip(keys) {
            let up = step.up.and_then(|up| reads.get(up));
            reads.push(up.map_or_else(|| key.clone(), |up| [up, key.as_str()].join(PATH_SEP)));
        }
        let mut first: HashMap<(&str, usize), usize> = HashMap::with_capacity(self.offers.len());
        let mut alike: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (i, offer) in self.offers.iter().enumerate() {
            if let (Some(reads), Some(face)) = (reads.get(offer.step), &offer.face) {
                match first.entry((reads, face.word)) {
                    Entry::Vacant(row) => drop(row.insert(i)),
                    Entry::Occupied(row) => alike.entry(*row.get()).or_insert_with(|| vec![*row.get()]).push(i),
                }
            }
        }
        let mut told: BTreeMap<usize, Vec<(usize, String)>> = BTreeMap::new();
        for same in alike.into_values() {
            let paths: Vec<Vec<(usize, &Step, String)>> = (same.iter().filter_map(|i| self.offers.get(*i)))
                .map(|offer| self.path_up(offer).map(|(i, step)| (i, step, kind_of(step.of))).collect())
                .collect();
            let one = paths.first().map(Vec::as_slice).unwrap_or_default();
            let differ: Vec<bool> = (one.iter().enumerate())
                .map(|(at, (.., kind))| paths.iter().any(|path| path.get(at).is_some_and(|(.., theirs)| theirs != kind)))
                .collect();
            for (i, path) in same.into_iter().zip(&paths) {
                let holders = path.iter().zip(&differ).filter(|(_, differ)| **differ);
                told.insert(i, holders.map(|((step, of, kind), _)| (*step, told_name(&of.name, kind))).collect());
            }
        }
        if told.is_empty() {
            return;
        }
        let read_with = |offer: &Offer, added: &[(usize, String)]| {
            let name = |i: usize| match added.iter().find(|(step, _)| *step == i) {
                Some((_, said)) => Cow::from(name_key(said)),
                None => Cow::from(keys.get(i).map_or("", String::as_str)),
            };
            let mut path: Vec<Cow<str>> = self.path_up(offer).map(|(i, _)| name(i)).collect();
            path.reverse();
            path.join(PATH_SEP)
        };
        let mut said: HashMap<(Cow<str>, usize), (usize, u64)> = HashMap::new();
        for (i, offer) in self.offers.iter().enumerate() {
            let read = told.get(&i).map(|added| Cow::from(read_with(offer, added)));
            if let (Some(read), Some(face)) = (read.or_else(|| reads.get(offer.step).map(Cow::from)), &offer.face) {
                said.entry((read, face.word)).or_insert((0, 1)).0 += 1;
            }
        }
        for (i, added) in &mut told {
            let Some((offer, face)) = self.offers.get(*i).and_then(|offer| Some((offer, offer.face.as_ref()?))) else { continue };
            let read = (Cow::from(read_with(offer, added)), face.word);
            let Some((_, first)) = said.get(&read).copied().filter(|(rows, _)| *rows > 1) else { continue };
            let name = self.steps.get(offer.step).map_or("", |step| step.name.as_str());
            for n in first.. {
                added.push((offer.step, told_name(name, &n.to_string())));
                let numbered = (Cow::from(read_with(offer, added)), face.word);
                if let Entry::Vacant(free) = said.entry(numbered) {
                    free.insert((1, 1));
                    said.entry(read).and_modify(|(_, next)| *next = n.saturating_add(1));
                    break;
                }
                added.pop();
            }
        }
        for (i, told) in told {
            if let Some(face) = self.offers.get_mut(i).and_then(|o| o.face.as_mut()) {
                face.told = told;
            }
        }
    }

    fn path_up<'a>(&'a self, offer: &Offer) -> impl Iterator<Item = (usize, &'a Step)> {
        let at = |i: Option<usize>| i.and_then(|i| Some((i, self.steps.get(i)?)));
        std::iter::successors(at(Some(offer.step)), move |(_, step)| at(step.up))
    }

    pub fn names_up<'a>(&'a self, offer: &'a Offer) -> impl Iterator<Item = &'a str> {
        self.path_up(offer).map(|(i, _)| self.name(offer, i))
    }

    pub fn path(&self, offer: &Offer) -> Vec<String> {
        let mut path: Vec<String> = self.names_up(offer).map(str::to_string).collect();
        path.reverse();
        path
    }

    pub fn name<'a>(&'a self, offer: &'a Offer, step: usize) -> &'a str {
        offer.told(step).or_else(|| self.steps.get(step).map(|step| step.name.as_str())).unwrap_or_default()
    }

    pub fn word(&self, face: &Face) -> &str {
        self.words.get(face.word).map_or("", String::as_str)
    }
}
