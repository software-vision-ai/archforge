use std::borrow::Cow;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};

use archforge_engine::Revision;
use archforge_mof::{Obj, Store, Uuid, name_key};
use archforge_shell_api::menu_filter::MenuFilter;
use archforge_shell_api::panels::{Filtered, Headed, MenuKept, PATH_SEP, State, menu_held_cx, menu_reach};
use archforge_shell_api::search::starts;
use craft_i18n::Folded;
use egui::Rect;

use crate::Shell;
use crate::home_search::{Typed, fold};
use crate::i18n::{fmt, language, tr};
use crate::kinds::{DiagramKind, Home, OwnerGone};
use crate::notation_ui::{NotationUi, path_up};
use crate::ux::{self, Icon, Palette, icons, types};
use crate::widgets::{egui_id, row_name};

#[derive(Debug, Clone, PartialEq)]
pub enum Of {
    Element(Uuid),
    Home(Option<Uuid>),
    New,
    Gone(OwnerGone),
}

impl Of {
    pub fn element(&self) -> Option<Uuid> {
        match self {
            Of::Element(id) => Some(*id),
            Of::Home(home) => *home,
            Of::New | Of::Gone(_) => None,
        }
    }

    pub(crate) fn is_still(&self, shown: &Of) -> bool {
        !matches!(self, Of::Gone(_)) && known_by(self) == known_by(shown)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Step {
    of: Obj,
    name: String,
    unnamed: bool,
    up: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
struct Offer {
    id: Uuid,
    step: usize,
    face: Option<Face>,
}

impl Offer {
    fn told(&self, step: usize) -> Option<&str> {
        self.face.iter().flat_map(|face| &face.told).find(|(of, _)| *of == step).map(|(_, said)| said.as_str())
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Face {
    icon: &'static Icon,
    word: usize,
    alike: bool,
    told: Vec<(usize, String)>,
}

const NEW: &str = "new";
const HOME: &str = "home";

#[derive(Debug, Clone, Default, PartialEq)]
struct Rows {
    of: Vec<Option<usize>>,
    ids: Vec<String>,
    items: Vec<String>,
    parts: Vec<Vec<String>>,
    words: Vec<String>,
    icons: Vec<&'static Icon>,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Offered {
    steps: Vec<Step>,
    words: Vec<String>,
    offers: Vec<Offer>,
    folded: Vec<Folded>,
    new: String,
    home: Option<Of>,
    told_apart: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Owners {
    read_for: Option<(Revision, &'static str, &'static str)>,
    offered: Offered,
    filter: MenuFilter,
    rows: Rows,
    narrowed: bool,
    pub menu: MenuKept,
}

struct Shown {
    name: String,
    asks: bool,
    word: String,
    holders: Vec<String>,
    whole: Option<String>,
}

impl Shown {
    fn said(&self) -> String {
        row_name([self.name.as_str(), &self.word, &self.holders.join(PATH_SEP)])
    }
}

impl Step {
    fn read(uis: &[&'static dyn NotationUi], store: &Store, of: Obj, up: Option<usize>) -> Step {
        let name = archforge_core::name_of(store, of);
        let unnamed = name.trim().is_empty();
        let without = || crate::notation_ui::of(uis, store, of).and_then(|ui| ui.unnamed(store, of)).unwrap_or_else(|| tr("Unnamed"));
        Step { of, name: if unnamed { without() } else { name }, unnamed, up }
    }

    fn in_full(&self, uis: &[&'static dyn NotationUi], store: &Store) -> Option<String> {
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

fn told_name(name: &str, by: &str) -> String {
    fmt(&tr("{name} ({kind})"), &[("name", name), ("kind", by)])
}

fn end_of(key: &str) -> &str {
    let last = key.rsplit('›').next().unwrap_or_default();
    last.split(['(', '（']).next().unwrap_or_default().trim()
}

fn alike(uis: &[&'static dyn NotationUi], store: &Store, of: Obj, owners: Vec<Obj>) -> Vec<Obj> {
    let step = |o: Obj| Step::read(uis, store, o, None);
    let keys = |o: Obj| {
        let step = step(o);
        [Some(name_key(&step.name)), step.in_full(uis, store).map(|name| name_key(&name))]
    };
    let own = keys(of);
    let own = own.each_ref().map(|key| key.as_deref().map(end_of));
    let ends_alike = |o: &Obj| keys(*o).iter().flatten().any(|key| own.contains(&Some(end_of(key))));
    let alike: Vec<Obj> = owners.iter().copied().filter(ends_alike).collect();
    if alike.iter().flat_map(|o| path_up(store, *o)).any(|o| step(o).in_full(uis, store).is_some()) { owners } else { alike }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Called {
    pub path: Vec<String>,
    pub word: String,
    pub icon: &'static Icon,
}

pub(crate) fn called(uis: &[&'static dyn NotationUi], store: &Store, kind: &dyn DiagramKind, of: Obj) -> Option<Called> {
    kind.owner_face()?;
    let mut owners = kind.owners(store);
    if !owners.contains(&of) {
        owners.push(of);
    }
    let read = Offered::read(uis, store, kind, alike(uis, store, of, owners));
    let offer = read.offers.iter().find(|offer| read.steps.get(offer.step).is_some_and(|step| step.of == of))?;
    let face = offer.face.as_ref()?;
    Some(Called { path: read.path(offer), word: read.word(face).to_string(), icon: face.icon })
}

impl Offered {
    fn read(uis: &[&'static dyn NotationUi], store: &Store, kind: &dyn DiagramKind, owners: Vec<Obj>) -> Offered {
        let home = kind.home(store).and_then(|home| match home {
            Home::ToMake => Some(Of::Home(None)),
            Home::Made(o) => store.uuid(o).ok().map(|id| Of::Home(Some(id))),
        });
        let mut read = Offered { new: kind.new_owner_in(store), home, told_apart: kind.owner_face().is_some(), ..Offered::default() };
        let (mut places, mut words) = (HashMap::new(), HashMap::new());
        for o in owners {
            let Ok(id) = store.uuid(o) else { continue };
            let Some(step) = (match kind.owner_face() {
                Some(_) => step_of(&mut read.steps, &mut places, uis, store, o),
                None => {
                    read.steps.push(Step::read(uis, store, o, None));
                    read.steps.len().checked_sub(1)
                }
            }) else {
                continue;
            };
            let face = kind.owner_face().map(|face| {
                let shown = face(store, o);
                let word = *words.entry(shown.word).or_insert_with_key(|word: &String| {
                    read.words.push(word.clone());
                    read.words.len().saturating_sub(1)
                });
                Face { icon: shown.icon, word, alike: false, told: Vec::new() }
            });
            read.offers.push(Offer { id, step, face });
        }
        if let Some(face) = kind.owner_face() {
            read.name_unnamed_in_full(uis, store);
            let keys: Vec<String> = read.steps.iter().map(|step| name_key(&step.name)).collect();
            read.tell_rows_apart(&keys, |o| face(store, o).word);
            read.find_names_alike(&keys);
        }
        read
    }

    fn name_unnamed_in_full(&mut self, uis: &[&'static dyn NotationUi], store: &Store) {
        let mut same: HashMap<(Option<usize>, &str), Vec<usize>> = HashMap::new();
        for (i, step) in self.steps.iter().enumerate() {
            same.entry((step.up, &step.name)).or_default().push(i);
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
        let mut alike: HashMap<(&str, usize), Vec<usize>> = HashMap::new();
        for (i, offer) in self.offers.iter().enumerate() {
            if let (Some(reads), Some(face)) = (reads.get(offer.step), &offer.face) {
                alike.entry((reads, face.word)).or_default().push(i);
            }
        }
        let mut told: BTreeMap<usize, Vec<(usize, String)>> = BTreeMap::new();
        for same in alike.into_values().filter(|same| same.len() > 1) {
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

    fn path(&self, offer: &Offer) -> Vec<String> {
        let mut path: Vec<String> = self.path_up(offer).map(|(i, _)| self.name(offer, i).to_string()).collect();
        path.reverse();
        path
    }

    fn name<'a>(&'a self, offer: &'a Offer, step: usize) -> &'a str {
        offer.told(step).or_else(|| self.steps.get(step).map(|step| step.name.as_str())).unwrap_or_default()
    }

    fn choice(&self, id: Option<Uuid>) -> Of {
        match (&self.home, id) {
            (Some(home @ Of::Home(of)), _) if *of == id => home.clone(),
            (_, Some(id)) => Of::Element(id),
            (_, None) => Of::New,
        }
    }

    fn named(&self, of: &Of) -> Option<&str> {
        match of {
            Of::New | Of::Home(None) => Some(&self.new),
            Of::Gone(_) => None,
            Of::Element(id) | Of::Home(Some(id)) => {
                let offer = self.offers.iter().find(|o| o.id == *id)?;
                self.steps.get(offer.step).filter(|step| !step.unnamed).map(|step| step.name.as_str())
            }
        }
    }

    fn called(&self, id: Uuid) -> Option<String> {
        let offer = self.offers.iter().find(|o| o.id == id)?;
        let names = |o: &Offer| [self.steps.get(o.step).map(|step| name_key(&step.name)), o.told(o.step).map(name_key)];
        let own = names(offer);
        let mut others = self.offers.iter().filter(|o| o.id != id);
        let namesake = others.any(|o| names(o).iter().flatten().any(|name| own.iter().flatten().any(|own| own == name)));
        match offer.face.as_ref().filter(|_| namesake) {
            Some(face) => Some(row_name([self.path(offer).join(PATH_SEP).as_str(), self.word(face)])),
            None => self.steps.get(offer.step).map(|step| step.name.clone()),
        }
    }

    fn word(&self, face: &Face) -> &str {
        self.words.get(face.word).map_or("", String::as_str)
    }

    fn fold_names(&mut self) {
        if self.told_apart && self.folded.is_empty() {
            self.folded = self.steps.iter().map(|step| fold(&step.name)).collect();
        }
    }

    fn found(&self, wanted: &Typed) -> Vec<usize> {
        let mut tops = self.steps.iter().enumerate().filter(|(_, step)| step.up.is_none()).map(|(i, _)| i);
        let top = tops.next().filter(|_| tops.next().is_none());
        let words: Vec<Folded> = self.words.iter().map(|word| fold(word)).collect();
        let mut found = vec![(true, false); self.offers.len()];
        for word in wanted.each() {
            let holds = |text: &Folded| starts(text, word).next().is_some();
            let in_top = top.and_then(|top| self.folded.get(top)).is_some_and(holds);
            let in_words: Vec<bool> = words.iter().map(holds).collect();
            let mut on_path: Vec<bool> = Vec::with_capacity(self.steps.len());
            for (i, (step, name)) in self.steps.iter().zip(&self.folded).enumerate() {
                let above = step.up.and_then(|up| on_path.get(up)).copied().unwrap_or_default();
                on_path.push(above || (Some(i) != top && holds(name)));
            }
            for (offer, (all, past)) in self.offers.iter().zip(&mut found) {
                let in_face =
                    |face: &Face| in_words.get(face.word).copied().unwrap_or_default() || face.told.iter().any(|(_, said)| holds(&fold(said)));
                let here = on_path.get(offer.step).copied().unwrap_or_default() || offer.face.as_ref().is_some_and(in_face);
                *all &= here || in_top;
                *past |= here;
            }
        }
        let answers = |(i, (offer, (all, past))): (usize, (&Offer, &(bool, bool)))| (*all && (*past || Some(offer.step) == top)).then_some(i);
        self.offers.iter().zip(&found).enumerate().filter_map(answers).collect()
    }
}

pub(crate) struct Before(Offered);

impl Owners {
    pub(crate) fn read(&mut self, uis: &[&'static dyn NotationUi], store: &Store, revision: Revision, kind: &dyn DiagramKind) -> Option<Before> {
        let read_for = Some((revision, language(), kind.kind()));
        if self.read_for == read_for {
            return None;
        }
        let earlier = std::mem::replace(&mut self.read_for, read_for);
        let before = std::mem::replace(&mut self.offered, Offered::read(uis, store, kind, kind.owners(store)));
        self.narrowed = false;
        earlier.map(|_| Before(before))
    }

    pub(crate) fn ready(&mut self) {
        if !self.narrowed {
            self.narrow();
        }
    }

    pub(crate) fn first(&self) -> Option<Uuid> {
        self.offered.offers.first().map(|o| o.id)
    }

    pub(crate) fn choice(&self, id: Option<Uuid>) -> Of {
        self.offered.choice(id)
    }

    pub(crate) fn follow(&self, of: &Of, Before(before): &Before, store: &Store, kind: &dyn DiagramKind) -> (Of, bool) {
        let now = match (of, &self.offered.home) {
            (Of::Gone(_), _) => return (of.clone(), false),
            (Of::Home(_), Some(home)) => home.clone(),
            (Of::New | Of::Home(None), _) => self.choice(None),
            (Of::Element(id) | Of::Home(Some(id)), _) if store.by_uuid(*id).is_some() => self.choice(Some(*id)),
            (Of::Element(id) | Of::Home(Some(id)), _) => {
                let gone = kind.owner_gone(&before.called(*id).unwrap_or_else(|| tr("Unnamed")));
                return (gone.map_or_else(|| self.choice(None), Of::Gone), false);
            }
        };
        let renamed = self.offered.named(&now) != before.named(of);
        (now, renamed)
    }

    fn narrow(&mut self) {
        let wanted = Typed::words(&self.filter.text().replace(['›', '·'], " "));
        let left = if wanted.is_empty() {
            (0..self.offered.offers.len()).collect()
        } else {
            self.offered.fold_names();
            self.offered.found(&wanted)
        };
        let of: Vec<Option<usize>> = left.into_iter().map(Some).chain(wanted.in_any(&[&self.offered.new]).then_some(None)).collect();
        let mut rows = Rows::default();
        for offer in of.iter().map(|i| i.and_then(|i| self.offered.offers.get(i))) {
            let face = offer.and_then(|o| o.face.as_ref());
            let parts = offer.filter(|_| face.is_some()).map(|o| self.offered.path(o)).unwrap_or_default();
            rows.ids.push(known_by(&self.offered.choice(offer.map(|o| o.id))));
            rows.items.push(if parts.is_empty() {
                offer.map_or(self.offered.new.as_str(), |o| self.offered.name(o, o.step)).to_string()
            } else {
                parts.join(PATH_SEP)
            });
            rows.parts.push(parts);
            if self.offered.told_apart {
                rows.words.push(face.map(|f| self.offered.word(f).to_string()).unwrap_or_default());
                rows.icons.push(face.map_or(&icons::PLUS, |f| f.icon));
            }
        }
        rows.of = of;
        self.rows = rows;
        self.narrowed = true;
    }

    fn row_of(&self, chosen: &Of) -> Option<usize> {
        let chosen = known_by(chosen);
        self.rows.ids.iter().position(|row| *row == chosen)
    }

    fn reached(&self, panels: &State, id: &str) -> Option<usize> {
        match panels.menu_reached_rows.as_ref().filter(|drawn| drawn.menu == id) {
            Some(drawn) => self.rows.ids.iter().position(|row| *row == drawn.row.0),
            None => panels.menu_reached.as_ref().filter(|(of, _)| of == id).map(|(_, row)| *row),
        }
    }

    fn shown(&self, chosen: &Of) -> Shown {
        let plain = |name: &str, asks| Shown { name: name.to_string(), asks, word: String::new(), holders: Vec::new(), whole: None };
        if let Of::Gone(gone) = chosen {
            return plain(&gone.ask, true);
        }
        let Some(offer) = chosen.element().and_then(|id| self.offered.offers.iter().find(|o| o.id == id)) else {
            return plain(&self.offered.new, false);
        };
        let (face, mut path) = (offer.face.as_ref(), self.offered.path(offer));
        let whole = face.map(|f| row_name([path.join(PATH_SEP).as_str(), self.offered.word(f)]));
        path.pop();
        Shown {
            name: self.offered.name(offer, offer.step).to_string(),
            asks: false,
            word: face.map(|f| self.offered.word(f).to_string()).unwrap_or_default(),
            holders: if face.is_some_and(|f| f.alike) { path } else { Vec::new() },
            whole,
        }
    }

    pub(crate) fn open(&mut self, shell: &mut Shell, ui: &egui::Ui, id: &str, chosen: &Of) {
        if !self.filter.is_empty() {
            self.filter.clear();
            self.narrowed = false;
        }
        self.ready();
        self.offered.fold_names();
        menu_reach(&mut shell.panels, id, self.row_of(chosen));
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }

    pub(crate) fn take_keys(&mut self, shell: &mut Shell, ui: &egui::Ui, id: &str, chosen: &Of, by: Option<isize>) {
        if self.offered.told_apart {
            if self.filter.take(ui) {
                self.narrow();
                let first = if self.filter.is_empty() { self.row_of(chosen) } else { Some(0).filter(|_| !self.rows.of.is_empty()) };
                menu_reach(&mut shell.panels, id, first);
            }
            ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space));
        } else {
            ui.input_mut(|i| {
                for e in &mut i.events {
                    if let egui::Event::Key { key: key @ egui::Key::Space, pressed: true, modifiers, .. } = e
                        && !modifiers.any()
                    {
                        *key = egui::Key::Enter;
                    }
                }
            });
        }
        if let (Some(by), rows @ 1..) = (by, self.rows.of.len().cast_signed()) {
            let from = self.reached(&shell.panels, id).map(usize::cast_signed);
            let to = from.map_or(if by > 0 { 0 } else { rows - 1 }, |from| (from + by).rem_euclid(rows));
            shell.panels.menu_reached = Some((id.to_string(), to.cast_unsigned()));
            shell.panels.menu_reached_rows = None;
        }
    }

    pub(crate) fn draw(&self, shell: &mut Shell, ui: &egui::Ui, p: &Palette, field: Rect, id: &str) -> Asked {
        let typed = !self.filter.is_empty();
        let line = match (self.offered.told_apart, typed) {
            (false, _) => String::new(),
            (true, false) => tr("Type to filter"),
            (true, true) => fmt(&tr("Filter: {text}"), &[("text", self.filter.text())]),
        };
        let menu = Filtered {
            line: &line,
            typed,
            items: &self.rows.items,
            ids: &self.rows.ids,
            notes: &self.rows.words,
            notes_kept: true,
            icons: &self.rows.icons,
            item_parts: &self.rows.parts,
            none: &tr("No matches"),
            ..Filtered::default()
        };
        match shell.cx(|cx| menu_held_cx(cx, ui, p, field, id, &menu)) {
            Headed::Open => Asked::Nothing,
            Headed::Closed { outside } => Asked::Close { outside },
            Headed::Picked(row) => {
                let of = self.rows.of.get(row).copied().flatten();
                Asked::Pick(self.choice(of.and_then(|i| self.offered.offers.get(i)).map(|o| o.id)))
            }
        }
    }
}

pub(crate) fn known_by(of: &Of) -> String {
    match of {
        Of::Element(id) => id.to_string(),
        Of::Home(_) => HOME.into(),
        Of::New => NEW.into(),
        Of::Gone(_) => String::new(),
    }
}

pub(crate) enum Asked {
    Nothing,
    Close { outside: bool },
    Pick(Of),
}

#[allow(clippy::too_many_arguments, reason = "a select is drawn at its place, from its label and what is chosen")]
pub(crate) fn select(
    shell: &mut Shell,
    ui: &egui::Ui,
    p: &Palette,
    field: Rect,
    id: &str,
    label: &str,
    (owners, chosen): (&Owners, &Of),
    open: bool,
) -> bool {
    let paint = ui.painter();
    ux::text(paint, field.min - egui::vec2(0.0, 17.0), label, types::CAPTION, p.text_secondary, Some(field.width()));
    paint.rect_filled(field, 6.0, p.field);
    ux::icon_mid(paint, egui::pos2(field.right() - 14.0, field.center().y), &icons::CHEVRON_DOWN, p.text_secondary);
    let shown = owners.shown(chosen);
    let resp = crate::home::control(shell, ui, id, "select", field, true).accessible_name(format!("{label}: {}", shown.said()));
    let ring = if open || resp.has_focus() { Some(p.focus) } else { Some(p.amber).filter(|_| shown.asks) };
    if let Some(ink) = ring {
        paint.rect_stroke(field, 6.0, egui::Stroke::new(1.0, ink), egui::StrokeKind::Inside);
    }
    ui.ctx().accesskit_node_builder(resp.id, |node| node.set_expanded(open));
    draw_shown(paint, p, field, &shown);
    let pressed = resp.clicked() && !(open && ui.input(|i| i.key_pressed(egui::Key::Enter)));
    if let Some(whole) = shown.whole.filter(|_| !open) {
        resp.on_hover_text(whole);
    }
    pressed
}

fn draw_shown(paint: &egui::Painter, p: &Palette, field: Rect, shown: &Shown) {
    let (x, y, room) = (field.left() + 8.0, field.center().y, (field.width() - 36.0).max(0.0));
    let wide = |t: &str| ux::galley(paint, t, types::SMALL, p.text, None).size().x;
    let after = |path: &str| row_name([shown.word.as_str(), path]);
    let fits = |path: &str| wide(&row_name([shown.name.as_str(), &after(path)])) <= room || wide(&after(path)) <= room / 2.0;
    let path = if shown.holders.is_empty() { String::new() } else { ux::cut_front(&shown.holders, PATH_SEP, fits).0 };
    let line = row_name([shown.name.as_str(), &after(&path)]);
    if after(&path).is_empty() || wide(&line) <= room {
        ux::text_mid(paint, x, y, &line, types::SMALL, if shown.asks { p.text_muted } else { p.text }, Some(room));
        return;
    }
    let end = format!(" · {}", after(&path));
    let name = ux::text_mid(paint, x, y, &shown.name, types::SMALL, p.text, Some((room - wide(&end)).max(room / 3.0)));
    ux::text_mid(paint, name.right(), y, &end, types::SMALL, p.text, Some((x + room - name.right()).max(0.0)));
}

pub(crate) fn hold_keyboard(ui: &egui::Ui, id: &str) {
    ui.memory_mut(|m| {
        m.move_focus(egui::FocusDirection::None);
        if !m.has_focus(egui_id(id)) {
            m.request_focus(egui_id(id));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_tells_a_row_apart_changes_no_end_of_its_path() {
        for lang in crate::i18n::LANGUAGES {
            crate::i18n::set_language(lang.code);
            for name in ["Rooms", "rooms (1)", "Rooms (Class)", "Services › Rooms", "Desk → Loan (2)", "房间（类）", "(", "›", ""] {
                for by in ["1", "Class", "Association class", "类"] {
                    let told = told_name(name, by);
                    assert_eq!(end_of(&name_key(&told)), end_of(&name_key(name)), "{}: {told:?}", lang.code);
                }
            }
        }
        crate::i18n::set_language("en");
        assert_ne!(end_of("rooms"), end_of("room"));
    }
}
