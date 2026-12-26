//! What a new diagram is of, in the last step of New diagram ([`crate::diagrams`]): the elements the
//! kind's diagrams may be of, as its field and its list show them. The list is the shared menu
//! ([`menu_held_cx`]), so it scrolls, opens at the element chosen and is walked by the keys.
//!
//! A kind whose elements are of several kinds tells them apart
//! ([`DiagramKind::owner_face`], AR-992): each row shows the
//! element's icon, its path from the project down, which folds from its front, and its kind's word,
//! and typing narrows the rows, by whatever a row shows. The field says the name and the word, and the
//! path only where another element of that kind has that name too. Every other kind lists names alone.
//!
//! A diagram's Properties call what it is of as its row here does (`called`, AR-994).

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
use crate::kinds::{DiagramKind, Home};
use crate::notation_ui::{NotationUi, path_up};
use crate::ux::{self, Icon, Palette, icons, types};
use crate::widgets::{egui_id, row_name};

/// An element offered or one holding some, once whatever it holds.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    of: Obj,
    name: String,
    /// The place of the one holding it, which comes before it.
    up: Option<usize>,
}

/// An element the diagram may be of.
#[derive(Debug, Clone, PartialEq)]
struct Offer {
    id: Uuid,
    /// Its place among the steps.
    step: usize,
    /// How it is told apart, for a kind that does.
    face: Option<Face>,
}

#[derive(Debug, Clone, PartialEq)]
struct Face {
    icon: &'static Icon,
    /// The place of its kind's word.
    word: usize,
    /// Whether another element of its kind is called the same, by its name or by what its row calls it.
    alike: bool,
    /// What its path calls those holding it by their kind too, by their places, where another whole path
    /// reads the same without; and itself by a number, where its row reads like another one still.
    told: Vec<(usize, String)>,
}

/// What the row for a new one is known by, where an element's is known by its id.
const NEW: &str = "new";
/// And the row for the kind's home, whether it is still to be made or an element by now ([`Home`]).
const HOME: &str = "home";

/// The rows the filter leaves: each its element's place among those offered, none for a new one, with
/// what the menu knows it by ([`Filtered::ids`]) and shows of it.
#[derive(Debug, Clone, Default, PartialEq)]
struct Rows {
    of: Vec<Option<usize>>,
    ids: Vec<String>,
    items: Vec<String>,
    parts: Vec<Vec<String>>,
    words: Vec<String>,
    icons: Vec<&'static Icon>,
}

/// The elements a diagram may be of, as the model has them. Every name on the paths is there once, so a
/// model of ten thousand elements is read, and narrowed by a letter, well within a frame.
#[derive(Debug, Clone, Default, PartialEq)]
struct Offered {
    steps: Vec<Step>,
    /// The kinds' words, each once.
    words: Vec<String>,
    offers: Vec<Offer>,
    /// The names of `steps` as what is typed is looked for in them; read once the list opens.
    folded: Vec<Folded>,
    /// The words for a new one.
    new: String,
    /// The kind's home: the new one while it is still to be made.
    home: Option<Home>,
    /// Whether the kind tells its elements apart, and so its list is typed into.
    told_apart: bool,
}

/// What the dialog keeps of the elements its diagram may be of: what it read of the model, and what the
/// person does in their list. Read again, which happens when the model, the language or the kind is
/// another, only the first is replaced, so no change by an agent takes the second away.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Owners {
    read_for: Option<(Revision, &'static str, &'static str)>,
    offered: Offered,
    filter: MenuFilter,
    /// The rows of the list: of what was read, those the filter leaves.
    rows: Rows,
    /// The row reached and what else its open list keeps, apart from a list that stays open behind the
    /// dialog. The dialog has it in place while it draws.
    pub menu: MenuKept,
}

/// What the field shows of the element chosen.
struct Shown {
    name: String,
    word: String,
    /// The path to what holds it, where its name and its word do not tell it apart.
    holders: Vec<String>,
    /// Its path and its word, for the field's hover text.
    whole: Option<String>,
}

impl Shown {
    fn said(&self) -> String {
        row_name([self.name.as_str(), &self.word, &self.holders.join(PATH_SEP)])
    }
}

/// What `o` is called, as Models calls it: its name, else what its notation calls it without one
/// (an association class by its ends, `Desk → Loan`).
fn named(uis: &[&'static dyn NotationUi], store: &Store, o: Obj) -> String {
    let name = archforge_core::name_of(store, o);
    if !name.trim().is_empty() {
        return name;
    }
    crate::notation_ui::of(uis, store, o).and_then(|ui| ui.unnamed(store, o)).unwrap_or_else(|| tr("Unnamed"))
}

/// The place of `o` among `steps`, and those of the elements holding it, up to the one under the model:
/// each added once, called as the notations `uis` call it.
fn step_of(steps: &mut Vec<Step>, places: &mut HashMap<Obj, usize>, uis: &[&'static dyn NotationUi], store: &Store, o: Obj) -> Option<usize> {
    let added: Vec<Obj> = path_up(store, o).take_while(|x| !places.contains_key(x)).collect();
    let mut up = added.last().map_or(Some(o), |top| store.container(*top).ok().flatten().map(|(c, _)| c)).and_then(|c| places.get(&c).copied());
    for of in added.into_iter().rev() {
        places.insert(of, steps.len());
        steps.push(Step { of, name: named(uis, store, of), up });
        up = steps.len().checked_sub(1);
    }
    up
}

/// What `o`, an element without a name, is called where another beside it is called the same ([`named`]);
/// none for one with a name, and where its notation says no more.
fn named_in_full(uis: &[&'static dyn NotationUi], store: &Store, o: Obj) -> Option<String> {
    if !archforge_core::name_of(store, o).trim().is_empty() {
        return None;
    }
    crate::notation_ui::of(uis, store, o)?.unnamed_in_full(store, o)
}

/// `name` with what tells it apart, a kind's word or a number: `Rooms (Class)`.
fn told_name(name: &str, by: &str) -> String {
    fmt(&tr("{name} ({kind})"), &[("name", name), ("kind", by)])
}

/// How a path ends whose last name has the key `key`, however its row is told apart: what comes after the last
/// sign between names in it and before the first bracket, as [`told_name`] adds nothing else in any language.
/// So two rows whose paths end in another way never read the same.
fn end_of(key: &str) -> &str {
    let last = key.rsplit('›').next().unwrap_or_default();
    last.split(['(', '（']).next().unwrap_or_default().trim()
}

/// Those of `owners` that what the row of `of` says depends on ([`Offered::tell_rows_apart`]), in their order:
/// the ones whose paths end as its own does. Where one of them, or of those holding them, may be called by all
/// that tells it apart, that depends on what stands beside it, so then all of them.
fn alike(uis: &[&'static dyn NotationUi], store: &Store, of: Obj, owners: Vec<Obj>) -> Vec<Obj> {
    // The keys of what an element may be called; one with a name is never called by more ([`named_in_full`]).
    let keys = |o: Obj| {
        let name = archforge_core::name_of(store, o);
        if name.trim().is_empty() {
            [Some(name_key(&named(uis, store, o))), named_in_full(uis, store, o).map(|name| name_key(&name))]
        } else {
            [Some(name_key(&name)), None]
        }
    };
    let own = keys(of);
    let own = own.each_ref().map(|key| key.as_deref().map(end_of));
    let ends_alike = |o: &Obj| keys(*o).iter().flatten().any(|key| own.contains(&Some(end_of(key))));
    let alike: Vec<Obj> = owners.iter().copied().filter(ends_alike).collect();
    if alike.iter().flat_map(|o| path_up(store, *o)).any(|o| named_in_full(uis, store, o).is_some()) { owners } else { alike }
}

/// What the row of an element says in the list of what a diagram may be of, for a kind that tells its
/// elements apart: its path from the project down, its own name last, its kind's word and its icon.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Called {
    pub path: Vec<String>,
    pub word: String,
    pub icon: &'static Icon,
}

/// What the row of `of` says in the list of what a diagram of `kind` may be of, as the notations `uis` call
/// it, whether or not the kind still lists it. None for a kind that lists names alone. It is read as the list
/// is, with the elements listed that may read the same ([`alike`]).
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
    /// Reads `owners`, the elements a diagram of `kind` may be of, called as the notations `uis` call them.
    fn read(uis: &[&'static dyn NotationUi], store: &Store, kind: &dyn DiagramKind, owners: Vec<Obj>) -> Offered {
        let mut read =
            Offered { new: kind.new_owner_in(store), home: kind.home(store), told_apart: kind.owner_face().is_some(), ..Offered::default() };
        let (mut places, mut words) = (HashMap::new(), HashMap::new());
        for o in owners {
            let Ok(id) = store.uuid(o) else { continue };
            let Some(step) = (match kind.owner_face() {
                Some(_) => step_of(&mut read.steps, &mut places, uis, store, o),
                None => {
                    read.steps.push(Step { of: o, name: named(uis, store, o), up: None });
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

    /// Calls the elements without a name by all that tells them apart where what they are called for want
    /// of one another beside them is called too (an association class by its ends with their packages:
    /// `Services::Desk → Shop::Loan`), unless that reads the same of all of them too.
    fn name_unnamed_in_full(&mut self, uis: &[&'static dyn NotationUi], store: &Store) {
        let mut same: HashMap<(Option<usize>, &str), Vec<usize>> = HashMap::new();
        for (i, step) in self.steps.iter().enumerate() {
            same.entry((step.up, &step.name)).or_default().push(i);
        }
        let in_full = |i: &usize| Some((*i, named_in_full(uis, store, self.steps.get(*i)?.of)?));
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

    /// Finds the elements that another one of their kind is called the same as, by its name or by what its row
    /// calls it. `keys` are the names of the steps as names are compared.
    fn find_names_alike(&mut self, keys: &[String]) {
        let called = |offer: &Offer| {
            let word = offer.face.as_ref()?.word;
            let told = offer.face.iter().flat_map(|face| &face.told).find(|(step, _)| *step == offer.step);
            Some([Some((Cow::from(keys.get(offer.step)?), word)), told.map(|(_, said)| (Cow::from(name_key(said)), word))])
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

    /// Has each row say what no other one says, its path and its kind's word taken as a person reads them.
    /// Where the paths of elements of one kind read alike, their holders say their kind if those are of
    /// different kinds, as `kind_of` says it: a package and a class `Rooms` side by side, each with a class
    /// `Chair`. What a row then says is held against all the others: one that reads like another still, as two
    /// association classes without a name between the same classes do, or one whose holder's name and kind
    /// are together another's name, is numbered, in the order of Models, past every number that another row
    /// says already. An element called by its names alone keeps them. `keys` are the names of the steps as
    /// names are compared.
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
        // What the paths of those that read alike say more than the names, by the place of each among those offered.
        let mut told: BTreeMap<usize, Vec<(usize, String)>> = BTreeMap::new();
        for same in alike.into_values().filter(|same| same.len() > 1) {
            let paths: Vec<Vec<(usize, &Step, String)>> = (same.iter().filter_map(|i| self.offers.get(*i)))
                .map(|offer| self.path_up(offer).map(|(i, step)| (i, step, kind_of(step.of))).collect())
                .collect();
            // Of each place on the paths, whether the elements there are of different kinds.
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
        // The path of `offer` as it reads with `added` in it.
        let read_with = |offer: &Offer, added: &[(usize, String)]| {
            let name = |i: usize| match added.iter().find(|(step, _)| *step == i) {
                Some((_, said)) => Cow::from(name_key(said)),
                None => Cow::from(keys.get(i).map_or("", String::as_str)),
            };
            let mut path: Vec<Cow<str>> = self.path_up(offer).map(|(i, _)| name(i)).collect();
            path.reverse();
            path.join(PATH_SEP)
        };
        // What every row says, each with how many say it and the first number not tried for it yet.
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

    /// `offer`'s step and those of the elements holding it, from its own up, each with its place.
    fn path_up<'a>(&'a self, offer: &Offer) -> impl Iterator<Item = (usize, &'a Step)> {
        let at = |i: Option<usize>| i.and_then(|i| Some((i, self.steps.get(i)?)));
        std::iter::successors(at(Some(offer.step)), move |(_, step)| at(step.up))
    }

    /// What the elements from the project down to `offer`'s own are called, a holder with its kind where
    /// that alone tells two whole paths apart, and its own with a number where nothing does.
    fn path(&self, offer: &Offer) -> Vec<String> {
        let mut path: Vec<String> = self.path_up(offer).map(|(i, _)| self.name(offer, i).to_string()).collect();
        path.reverse();
        path
    }

    /// What `offer`'s row calls the element of its path at the place `step`.
    fn name<'a>(&'a self, offer: &'a Offer, step: usize) -> &'a str {
        let told = offer.face.as_ref().and_then(|face| face.told.iter().find(|(of, _)| *of == step));
        told.map(|(_, said)| said).or_else(|| self.steps.get(step).map(|step| &step.name)).map_or("", String::as_str)
    }

    /// What the row of `offer`, none for a new one, is known by, whatever it says and wherever it stands.
    fn known_by(&self, offer: Option<&Offer>) -> String {
        match (offer, self.home) {
            (None, Some(Home::ToMake)) => HOME.into(),
            (None, _) => NEW.into(),
            (Some(o), Some(Home::Made(home))) if self.steps.get(o.step).is_some_and(|step| step.of == home) => HOME.into(),
            (Some(o), _) => o.id.to_string(),
        }
    }

    fn word(&self, face: &Face) -> &str {
        self.words.get(face.word).map_or("", String::as_str)
    }

    /// The names on the paths, as what is typed is looked for in them.
    fn fold_names(&mut self) {
        if self.told_apart && self.folded.is_empty() {
            self.folded = self.steps.iter().map(|step| fold(&step.name)).collect();
        }
    }

    /// The places of the elements `wanted` finds: each word typed is in a name on the element's path or in
    /// its kind's word. The one name every path begins with, the project's, tells none apart: on its own
    /// it finds the project's row alone.
    fn found(&self, wanted: &Typed) -> Vec<usize> {
        let mut tops = self.steps.iter().enumerate().filter(|(_, step)| step.up.is_none()).map(|(i, _)| i);
        let top = tops.next().filter(|_| tops.next().is_none());
        let words: Vec<Folded> = self.words.iter().map(|word| fold(word)).collect();
        // Of each element, whether every word is found, and whether some is past the project's name.
        let mut found = vec![(true, false); self.offers.len()];
        for word in wanted.each() {
            let holds = |text: &Folded| starts(text, word).next().is_some();
            let in_top = top.and_then(|top| self.folded.get(top)).is_some_and(holds);
            let in_words: Vec<bool> = words.iter().map(holds).collect();
            // Of each step, whether its name or one above it has the word, past the project's.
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

impl Owners {
    /// Reads the elements a diagram of `kind` may be of, when they were not read for the model at
    /// `revision` in the language in use, called as the notations `uis` call them.
    pub(crate) fn read(&mut self, uis: &[&'static dyn NotationUi], store: &Store, revision: Revision, kind: &dyn DiagramKind) {
        let read_for = Some((revision, language(), kind.kind()));
        if self.read_for != read_for {
            self.read_for = read_for;
            self.offered = Offered::read(uis, store, kind, kind.owners(store));
            self.narrow();
        }
    }

    /// The rows the filter leaves ([`Offered::found`]), the signs between the names as a row shows them
    /// aside, and a new one last where the words for it have what is typed.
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
            rows.ids.push(self.offered.known_by(offer));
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
    }

    /// The row of `chosen`, an element or a new one.
    fn row_of(&self, chosen: Option<Uuid>) -> Option<usize> {
        self.rows.of.iter().position(|i| i.and_then(|i| self.offered.offers.get(i)).map(|o| o.id) == chosen)
    }

    /// The row reached in the open list `id`: wherever the element it was drawn for is by now, and none
    /// once that has no row.
    fn reached(&self, panels: &State, id: &str) -> Option<usize> {
        match panels.menu_reached_rows.as_ref().filter(|drawn| drawn.menu == id) {
            Some(drawn) => self.rows.ids.iter().position(|row| *row == drawn.row.0),
            None => panels.menu_reached.as_ref().filter(|(of, _)| of == id).map(|(_, row)| *row),
        }
    }

    fn shown(&self, chosen: Option<Uuid>) -> Shown {
        let Some(offer) = chosen.and_then(|id| self.offered.offers.iter().find(|o| o.id == id)) else {
            return Shown { name: self.offered.new.clone(), word: String::new(), holders: Vec::new(), whole: None };
        };
        let (face, mut path) = (offer.face.as_ref(), self.offered.path(offer));
        let whole = face.map(|f| row_name([path.join(PATH_SEP).as_str(), self.offered.word(f)]));
        path.pop();
        Shown {
            name: self.offered.name(offer, offer.step).to_string(),
            word: face.map(|f| self.offered.word(f).to_string()).unwrap_or_default(),
            holders: if face.is_some_and(|f| f.alike) { path } else { Vec::new() },
            whole,
        }
    }

    /// Readies the list for the frame it opens in, at the element `chosen`. The key that opened it
    /// picks nothing from it.
    pub(crate) fn open(&mut self, shell: &mut Shell, ui: &egui::Ui, id: &str, chosen: Option<Uuid>) {
        if !self.filter.is_empty() {
            self.filter.clear();
            self.narrow();
        }
        // Here, and not with the first letter typed, which has the rows to narrow too.
        self.offered.fold_names();
        menu_reach(&mut shell.panels, id, self.row_of(chosen));
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }

    /// Takes the keys of the open list before the dialog's controls see them, the keyboard being its
    /// field's, `id`: `by` rows on or back, round from the last to the first; Enter picks the row
    /// reached, and so does Space where the list is not typed into. Where it is, a space is typed as a
    /// letter is, and what is typed reaches the first row left.
    pub(crate) fn take_keys(&mut self, shell: &mut Shell, ui: &egui::Ui, id: &str, chosen: Option<Uuid>, by: Option<isize>) {
        if self.offered.told_apart {
            // An Enter that an input method uses, as to end what is composed, never arrives as a key.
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
            // Drawn there first, it is brought into sight.
            shell.panels.menu_reached_rows = None;
        }
    }

    /// Draws the open list under `field`, the control `id`. Gives what it did, a row picked as the
    /// element it is, or none for a new one.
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
                Asked::Pick(of.and_then(|i| self.offered.offers.get(i)).map(|o| o.id))
            }
        }
    }
}

/// What the open list was asked.
pub(crate) enum Asked {
    Nothing,
    /// To close with nothing picked, by a press outside it or by Escape.
    Close {
        outside: bool,
    },
    Pick(Option<Uuid>),
}

/// Draws the select `id` at `field`, `label` over it, saying which of `owners` is `chosen`: its name
/// and its kind's word, and the path to it, folded from its front, where they do not tell it apart.
/// The name is cut before the word is. Gives whether it was pressed: by a click, or by Enter or Space
/// while its list is not `open`, whose keys they are then.
#[allow(clippy::too_many_arguments, reason = "a select is drawn at its place, from its label and what is chosen")]
pub(crate) fn select(
    shell: &mut Shell,
    ui: &egui::Ui,
    p: &Palette,
    field: Rect,
    id: &str,
    label: &str,
    (owners, chosen): (&Owners, Option<Uuid>),
    open: bool,
) -> bool {
    let paint = ui.painter();
    ux::text(paint, field.min - egui::vec2(0.0, 17.0), label, types::CAPTION, p.text_secondary, Some(field.width()));
    paint.rect_filled(field, 6.0, p.field);
    ux::icon_mid(paint, egui::pos2(field.right() - 14.0, field.center().y), &icons::CHEVRON_DOWN, p.text_secondary);
    let shown = owners.shown(chosen);
    let resp = crate::home::control(shell, ui, id, "select", field, true).accessible_name(format!("{label}: {}", shown.said()));
    if open || resp.has_focus() {
        paint.rect_stroke(field, 6.0, egui::Stroke::new(1.0, p.focus), egui::StrokeKind::Inside);
    }
    // Open or shut to a screen reader, and a button there, as every select is (AR-1021).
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
        ux::text_mid(paint, x, y, &line, types::SMALL, p.text, Some(room));
        return;
    }
    let end = format!(" · {}", after(&path));
    let name = ux::text_mid(paint, x, y, &shown.name, types::SMALL, p.text, Some((room - wide(&end)).max(room / 3.0)));
    ux::text_mid(paint, name.right(), y, &end, types::SMALL, p.text, Some((x + room - name.right()).max(0.0)));
}

/// Gives the open list's field `id` the keyboard, wherever it is, so that no key reaches a control
/// behind the list, and keeps the toolkit's own walk from taking it on.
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

    /// In every language, what tells a row apart leaves how its path ends as it was: [`alike`] leaves out an
    /// element whose path ends in another way, as no row of the one asked for can read like it.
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
