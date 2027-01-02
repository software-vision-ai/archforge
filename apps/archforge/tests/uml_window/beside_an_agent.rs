use std::collections::{BTreeMap, BTreeSet};

use super::new_diagram::{keyboard, quick, reached};
use super::toolbars::press;
use super::use_case_contexts::{CREATE, OF, SIZE, doc, library, name, select, undo};
use super::*;
use archforge_mof::{Obj, Store};
use archforge_ui_egui::diagrams::Step;
use archforge_uml::{STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM};
use egui::{Event, Key, Modifiers};
use serde_json::{Value as Json, json};

const NAME: &str = "workspace.new-diagram.name";
const NOTICE: &str = "workspace.new-diagram.notice";
const CANCEL: &str = "workspace.new-diagram.cancel";
const BACK: &str = "workspace.new-diagram.back";
const ASKS: &str = "Choose a context";

pub(super) struct Numbers(pub(super) u64);

impl Numbers {
    pub(super) fn under(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    pub(super) fn one<'a, T>(&mut self, of: &'a [T]) -> Option<&'a T> {
        if of.is_empty() { None } else { of.get(self.under(of.len())) }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Element {
    class: archforge_mof::ClassId,
    name: String,
    holder: Option<String>,
    ends: Option<[String; 2]>,
}

type Model = BTreeMap<String, Element>;

fn model(st: &Store) -> Model {
    let id = |o: Obj| st.uuid(o).unwrap().to_string();
    let of = |o: Obj| Element {
        class: st.class_of(o).unwrap(),
        name: archforge_core::name_of(st, o),
        holder: st.container(o).unwrap().map(|(holder, _)| id(holder)),
        ends: archforge_uml::figures::ends(st, o)
            .filter(|_| st.class_of(o).unwrap() == archforge_uml::ASSOCIATION_CLASS)
            .map(|(a, b)| [id(a), id(b)]),
    };
    st.alive().map(|o| (id(o), of(o))).collect()
}

fn word(class: archforge_mof::ClassId) -> Option<&'static str> {
    Some(match class {
        archforge_uml::PACKAGE => "Package",
        archforge_uml::CLASS => "Class",
        archforge_uml::ASSOCIATION_CLASS => "Association class",
        archforge_uml::INTERFACE => "Interface",
        _ => return None,
    })
}

fn path<'a>(model: &'a Model, id: &str) -> Vec<&'a Element> {
    let mut path: Vec<&Element> =
        std::iter::successors(model.get(id), |e| model.get(e.holder.as_ref()?)).take_while(|e| word(e.class).is_some()).collect();
    path.reverse();
    path
}

fn called(model: &Model, element: &Element) -> String {
    if !element.name.is_empty() {
        return element.name.clone();
    }
    let by_ends = |e: &Element, whole: bool| {
        let end = |id: &String| {
            let names: Vec<&str> = path(model, id).iter().map(|e| e.name.as_str()).collect();
            names[if whole { 1.min(names.len() - 1) } else { names.len() - 1 }..].join("::")
        };
        e.ends.iter().flatten().map(end).collect::<Vec<_>>().join(" → ")
    };
    let short = by_ends(element, false);
    let beside = |e: &&Element| e.holder == element.holder && e.name.is_empty() && e.ends.is_some() && by_ends(e, false) == short;
    let whole: BTreeSet<String> = model.values().filter(beside).map(|e| by_ends(e, true)).collect();
    if whole.len() > 1 { by_ends(element, true) } else { short }
}

const KINDS: [(&str, &str, &str); 3] = [
    (STRUCTURE_DIAGRAM, "Package: ", "New package"),
    (USE_CASE_DIAGRAM, "Context: ", "New package"),
    (archforge_er::DIAGRAM_KIND, "Schema: ", "New schema"),
];

fn numbered(said: &str) -> Option<(&str, usize)> {
    let (name, n) = said.strip_suffix(')')?.rsplit_once(" (")?;
    Some((name, n.parse().ok()?))
}

fn has_number(row: &str) -> bool {
    row.rsplit_once(" · ").is_some_and(|(names, _)| numbered(names).is_some())
}

struct Offered {
    kind: &'static str,
    new: &'static str,
    each: Vec<(String, Vec<(String, &'static str)>)>,
}

impl Offered {
    fn at(&self, place: usize) -> Chosen {
        self.each.get(place).map_or(Chosen::New, |(id, _)| Chosen::One(id.clone()))
    }

    fn context(&self, said: &str) -> Chosen {
        let (names, kind) = said.rsplit_once(" · ").unwrap_or_else(|| panic!("{said:?} says no kind"));
        let (holders, last) = names.rsplit_once(" › ").map_or((None, names), |(holders, last)| (Some(holders), last));
        let holders: Vec<&str> = holders.iter().flat_map(|holders| holders.split(" › ")).collect();
        let numbered = numbered(last);
        let is = |path: &[(String, &str)]| {
            let Some(((name, word), above)) = path.split_last() else { return false };
            let held = |(said, (name, word)): (&&str, &(String, &str))| *said == name || **said == format!("{name} ({word})");
            *word == kind && name == numbered.map_or(last, |(name, _)| name) && above.len() == holders.len() && holders.iter().zip(above).all(held)
        };
        let alike: Vec<&String> = self.each.iter().filter(|(_, path)| is(path)).map(|(id, _)| id).collect();
        let one = match (numbered, &alike[..]) {
            (None, [one]) => Some(*one),
            (Some((_, n)), [_, _, ..]) => alike.get(n.wrapping_sub(1)).copied(),
            _ => None,
        };
        Chosen::One(one.unwrap_or_else(|| panic!("{said:?} says one of {alike:?}")).clone())
    }

    fn row(&self, shown: &Shown, row: usize) -> Chosen {
        let (id, said) = &shown.rows.as_ref().unwrap()[row];
        let by_place = self.at(id.rsplit('.').next().unwrap().parse().unwrap());
        if self.kind != USE_CASE_DIAGRAM {
            assert!(self.says(&by_place, said), "the row {id} says {said:?} for {by_place:?}");
            return by_place;
        }
        let is = if said == self.new { Chosen::New } else { self.context(said) };
        assert!(shown.narrowed || is == by_place, "the row {id} says {said:?} for {by_place:?}");
        is
    }

    fn says(&self, chosen: &Chosen, said: &str) -> bool {
        let id = match chosen {
            Chosen::Gone => return said == ASKS,
            Chosen::New => return said == self.new,
            Chosen::One(id) => id,
        };
        let is = |(of, _): &&(String, Vec<(String, &str)>)| of == id;
        let Some((name, word)) = self.each.iter().find(is).and_then(|(_, path)| path.last()) else { return false };
        if self.kind != USE_CASE_DIAGRAM {
            return said == name;
        }
        if let [name, word, holders] = said.splitn(3, " · ").collect::<Vec<_>>()[..] {
            return self.context(&format!("{holders} › {name} · {word}")) == *chosen;
        }
        let alike: Vec<_> = self.each.iter().filter(|(_, path)| path.last() == Some(&(name.clone(), *word))).collect();
        said == format!("{name} · {word}") && (alike.len() == 1 || alike.iter().any(|(of, path)| of == id && path.len() == 1))
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Shown {
    kind: &'static str,
    field: String,
    name: String,
    notice: Option<String>,
    rows: Option<Vec<(String, String)>>,
    reached: Option<String>,
    narrowed: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Act {
    Press(String),
    Key(Key, Modifiers),
    Letter(char),
}

#[derive(Debug, Clone, PartialEq)]
enum Chosen {
    One(String),
    New,
    Gone,
}

struct Walk {
    h: Harness<'static, Shell>,
    n: Numbers,
    did: Did,
    chosen: Chosen,
    given: String,
    typed: bool,
    met: Met,
}

#[derive(Debug, Default, Clone, Copy)]
struct Met {
    made: usize,
    made_with_an_owner: usize,
    picked: usize,
    picked_by_key: usize,
    picked_by_number: usize,
    refused: usize,
    removed: usize,
    asked: usize,
    not_made: usize,
    lists: usize,
}

pub(super) struct Did(pub(super) Vec<String>);

impl Drop for Did {
    fn drop(&mut self) {
        if std::thread::panicking() {
            println!("{}", self.0.join("\n"));
        }
    }
}

pub(super) struct Seed(pub(super) u64);

impl Drop for Seed {
    fn drop(&mut self) {
        if std::thread::panicking() {
            println!("again with LONG_SEED={} LONG_ROUNDS=1", self.0);
        }
    }
}

impl Walk {
    fn new(seed: u64) -> Walk {
        let mut n = Numbers(seed);
        let h = if n.under(3) == 0 {
            workspace_harness(ThemeKind::Light, SIZE)
        } else {
            let (mut h, made) = library(ThemeKind::Light, SIZE);
            for _ in 0..2 {
                let between = json!({ "from": made["Desk"], "to": made["Loan"], "name": "" });
                super::use_case_contexts::run(&mut h, "uml.association-class.add", between);
            }
            for schema in ["billing", "sales"] {
                super::use_case_contexts::run(&mut h, "er.schema.add", json!({ "name": schema }));
            }
            h
        };
        Walk { h, n, did: Did(Vec::new()), chosen: Chosen::New, given: String::new(), typed: false, met: Met::default() }
    }

    fn model(&self) -> Model {
        model(doc(&self.h))
    }

    fn at(&self) -> Option<Step> {
        self.h.state().diagrams.new.as_ref().map(|new| new.step)
    }

    fn kind(&self) -> Option<&'static str> {
        self.h.state().diagrams.new.as_ref().map(|new| new.kind)
    }

    fn shown(&self) -> Option<Shown> {
        let new = self.h.state().diagrams.new.as_ref().filter(|new| new.step == Step::Details)?;
        let said = |id: &str| archforge_ui_egui::testing::said(&self.h, id).map(|said| said.0);
        let (kind, label, _) = KINDS.into_iter().find(|(kind, ..)| *kind == new.kind).unwrap();
        Some(Shown {
            kind,
            field: said(OF).unwrap().strip_prefix(label).unwrap().to_string(),
            name: name(&self.h),
            notice: said(NOTICE),
            rows: new.menu.is_some().then(|| owner_rows(&self.h)),
            reached: reached(&self.h).map(|row| format!("{OF}.{row}")),
            narrowed: said(&format!("{OF}.filter")).is_some_and(|line| line != "Type to filter"),
        })
    }

    fn under(&self, id: String) -> String {
        if id.starts_with(OF) {
            return id;
        }
        let at = rect_of(&self.h, &id).center();
        let covers = |over: &String| over.starts_with(&format!("{OF}.")) && rect_of(&self.h, over).expand(4.0).contains(at);
        ids(&self.h).into_iter().find(covers).unwrap_or(id)
    }

    fn control(&self, act: &Act, list: bool) -> Option<String> {
        match act {
            Act::Press(id) => return Some(id.clone()),
            _ if list => return None,
            _ => {}
        }
        let control = keyboard(&self.h)?;
        match act {
            Act::Key(Key::Enter, _) if control == NAME => Some(CREATE.into()),
            Act::Key(Key::Enter, _) => Some(control),
            Act::Letter(' ') if control != NAME => Some(control),
            _ => None,
        }
    }

    fn offered(&self, kind: &'static str) -> Offered {
        let (st, model) = (doc(&self.h), self.model());
        let of = archforge_ui_egui::testing::kinds(self.h.state()).iter().find(|k| k.kind() == kind).unwrap().owners(st);
        let named = |id: String| {
            let path = path(&model, &id).into_iter().map(|e| (called(&model, e), word(e.class).unwrap())).collect::<Vec<_>>();
            let path = if path.is_empty() { vec![(model[&id].name.clone(), "")] } else { path };
            (id, path)
        };
        let packages = model.values().any(|e| e.class == archforge_uml::PACKAGE);
        let words = KINDS.into_iter().find(|(k, ..)| *k == kind).unwrap().2;
        let new = if kind == archforge_er::DIAGRAM_KIND || packages { words } else { "Commerce platform" };
        Offered { kind, new, each: of.into_iter().map(|o| named(st.uuid(o).unwrap().to_string())).collect() }
    }

    fn start(&self, kind: &'static str, opens: bool) -> Chosen {
        let (session, model) = (self.h.state().session.as_ref().unwrap(), self.model());
        let takes = |id: &String| match model[id].class {
            archforge_er::SCHEMA => kind == archforge_er::DIAGRAM_KIND,
            archforge_uml::PACKAGE => kind != archforge_er::DIAGRAM_KIND,
            class => kind == USE_CASE_DIAGRAM && word(class).is_some(),
        };
        let selected = session.view().selection.first().and_then(|o| session.doc().uuid(*o).ok()).map(|id| id.to_string());
        let selected = selected.filter(|id| (opens || kind == USE_CASE_DIAGRAM) && model.contains_key(id));
        let holding = std::iter::successors(selected, |id| model[id].holder.clone()).find(takes);
        holding.map_or_else(|| self.offered(kind).at(0), Chosen::One)
    }

    fn next(&mut self, shown: Option<&Shown>) -> Act {
        let press = |id: &str| Act::Press(id.into());
        let key = |key| Act::Key(key, Modifiers::NONE);
        let dice = self.n.under(40);
        let Some(step) = self.at() else {
            let model = self.model();
            let some: Vec<&String> = model.iter().filter(|(_, e)| word(e.class).is_some()).map(|(id, _)| id).collect();
            let selected = self.n.one(&some).filter(|_| dice < 20).map(|id| id.as_str());
            select(&mut self.h, selected.as_slice());
            self.typed = false;
            return press("workspace.tabs.add");
        };
        if dice < 2 {
            return if dice == 0 { key(Key::Escape) } else { press(CANCEL) };
        }
        let Some(shown) = shown else {
            return match dice {
                2..10 => {
                    let ids = ids(&self.h);
                    let card = |id: &&String| id.contains(".new-diagram.type.") || id.contains(".new-diagram.diagram-type.");
                    press(self.n.one(&ids.iter().filter(card).collect::<Vec<_>>()).unwrap())
                }
                10..30 if step == Step::Kind && self.kind() != Some(USE_CASE_DIAGRAM) => {
                    press(&format!("workspace.new-diagram.type.{USE_CASE_DIAGRAM}"))
                }
                14 | 15 => key(*self.n.one(&[Key::ArrowDown, Key::ArrowRight, Key::Tab]).unwrap()),
                16 if step == Step::Type => press(BACK),
                17..23 => key(Key::Enter),
                _ => press("workspace.new-diagram.continue"),
            };
        };
        if let Some(rows) = &shown.rows {
            let by_number: Vec<&(String, String)> = rows.iter().filter(|(_, said)| has_number(said)).collect();
            return match dice {
                2..6 if !by_number.is_empty() => press(&self.n.one(&by_number).unwrap().0),
                2..14 if !rows.is_empty() => press(&self.n.one(rows).unwrap().0),
                14..19 => Act::Letter(*self.n.one(&['s', 'd', 'o', 'r', ' ']).unwrap()),
                19..23 => key(Key::Backspace),
                23..27 => key(Key::ArrowDown),
                27..31 => key(Key::ArrowUp),
                31 => press(CREATE),
                _ => key(Key::Enter),
            };
        }
        let gone = self.chosen == Chosen::Gone;
        match dice {
            2 => press(BACK),
            3..6 => press(NAME),
            6..13 => Act::Letter(*self.n.one(&['x', 'y', ' ']).unwrap()),
            13 | 14 => key(Key::Backspace),
            15 | 16 => Act::Key(Key::Backspace, Modifiers::CTRL),
            17 | 18 => key(Key::Tab),
            19 => Act::Key(Key::Tab, Modifiers::SHIFT),
            20..34 if !gone || dice < 26 => press(OF),
            34 | 35 => key(Key::Enter),
            _ => press(CREATE),
        }
    }

    fn does(&mut self, act: &Act) {
        self.did.0.push(format!("person: {act:?}"));
        a_while_later(&mut self.h);
        match act {
            Act::Press(id) => press(&mut self.h, id),
            Act::Key(pressed, modifiers) => key(&mut self.h, *pressed, *modifiers),
            Act::Letter(' ') => quick(&mut self.h, &[&[(Key::Space, Modifiers::NONE)]]),
            Act::Letter(letter) => {
                self.h.event(Event::Text(letter.to_string()));
                self.h.run();
            }
        }
    }

    fn person(&mut self) {
        let (was, kind, before) = (self.model(), self.kind(), self.shown());
        let kept = rows_now(&self.h);
        let act = match self.next(before.as_ref()) {
            Act::Press(id) => Act::Press(self.under(id)),
            act => act,
        };
        let list = before.as_ref().is_some_and(|before| before.rows.is_some());
        let control = self.control(&act, list);
        let presses = |id: &str| control.as_deref() == Some(id);
        self.does(&act);
        let (now, after) = (self.model(), self.shown());
        if now != was {
            let before = before.unwrap_or_else(|| panic!("{act:?} makes something, and the dialog shows no details"));
            assert!(self.at().is_none(), "{act:?} makes something, and the dialog stays");
            assert!(presses(CREATE), "{act:?} makes something");
            self.made(&was, &now, &before);
            if before.kind == USE_CASE_DIAGRAM {
                undo(&mut self.h);
                assert!(rows_now(&self.h) == kept, "one undo takes back all that Create made");
                if self.n.under(2) == 0 {
                    self.h.state_mut().session.as_mut().unwrap().redo().unwrap();
                    self.h.run();
                    assert_eq!(self.model(), now, "and redo brings it back");
                }
            }
            return;
        }
        assert!(rows_now(&self.h) == kept, "{act:?} changes something");
        let closes = presses(CANCEL) || !list && matches!(act, Act::Key(Key::Escape, _));
        assert_eq!(self.at().is_none(), closes, "{act:?} makes nothing, and only Cancel and Escape close the dialog");
        let Some(at) = self.kind().filter(|_| !closes) else { return };
        if kind != Some(at) {
            assert!(before.is_none(), "{act:?} goes on to another kind, and no card shows");
            self.chosen = self.start(at, kind.is_none());
        }
        if let Some(before) = before.as_ref().filter(|_| list) {
            self.picks(&act, before);
        }
        let Some(shown) = after else { return };
        if let Some(before) = &before {
            if presses(CREATE) {
                match &self.chosen {
                    Chosen::Gone => self.met.not_made += 1,
                    _ if before.name.trim().is_empty() => self.met.refused += 1,
                    Chosen::New if shown.notice.is_some() => self.met.refused += 1,
                    of => panic!("Create makes nothing of {of:?} and says {:?}", shown.notice),
                }
                assert_eq!((&shown.name, &shown.field), (&before.name, &before.field), "what Create refused stays");
            }
            self.typed |= matches!(act, Act::Letter(_) | Act::Key(Key::Backspace, _)) && shown.name != before.name;
        }
        self.told(&shown);
    }

    fn picks(&mut self, act: &Act, before: &Shown) {
        let picked = match act {
            Act::Press(id) => Some(id),
            Act::Key(Key::Enter, _) => before.reached.as_ref(),
            Act::Letter(' ') if before.kind != USE_CASE_DIAGRAM => before.reached.as_ref(),
            _ => None,
        };
        let Some(row) = before.rows.iter().flatten().position(|(row, _)| Some(row) == picked) else { return };
        let (_, said) = &before.rows.as_ref().unwrap()[row];
        self.chosen = self.offered(before.kind).row(before, row);
        self.met.picked += 1;
        self.met.picked_by_key += usize::from(!matches!(act, Act::Press(_)));
        self.met.picked_by_number += usize::from(has_number(said));
        assert!(self.shown().is_some_and(|shown| shown.rows.is_none()), "{act:?} picks a row, and the list closes");
    }

    fn told(&mut self, shown: &Shown) {
        let offered = self.offered(shown.kind);
        assert!(offered.says(&self.chosen, &shown.field), "{:?} is chosen, and the field says {:?}", self.chosen, shown.field);
        if !self.typed || shown.name.trim().is_empty() {
            (self.given, self.typed) = (shown.name.clone(), false);
        }
        if let Some(rows) = &shown.rows {
            let mut each: Vec<Chosen> = Vec::new();
            for row in 0..rows.len() {
                let is = offered.row(shown, row);
                assert!(!each.contains(&is), "two rows are {is:?}: {rows:#?}");
                each.push(is);
            }
            self.met.lists += 1;
        }
    }

    fn made(&mut self, was: &Model, now: &Model, shown: &Shown) {
        let own = [archforge_diagram::STYLE, archforge_core::TAG, archforge_diagram::DEFAULT_DIAGRAM_BINDING];
        let new: Vec<(&String, &Element)> = now.iter().filter(|(id, e)| !was.contains_key(*id) && !own.contains(&e.class)).collect();
        for (id, element) in was {
            assert_eq!(now.get(id), Some(element), "what was there stays as it was");
        }
        let st = doc(&self.h);
        let (diagrams, rest): (Vec<_>, Vec<_>) = new.into_iter().partition(|(_, e)| e.class == archforge_diagram::DIAGRAM);
        let [(id, diagram)] = diagrams[..] else { panic!("Create makes {diagrams:?}") };
        let d = super::use_case_contexts::at(st, id);
        let kind = st.get(d, archforge_diagram::diagram::KIND).unwrap();
        assert_eq!((kind.as_str(), diagram.name.as_str()), (Some(shown.kind), shown.name.trim()), "the diagram's kind and name");
        let of = st.get(d, archforge_diagram::diagram::ELEMENT).unwrap().as_ref().map(|e| st.uuid(e).unwrap().to_string()).unwrap();
        match &self.chosen {
            Chosen::Gone => panic!("Create makes a diagram of {:?}, and nothing is chosen", now[&of]),
            Chosen::New => {
                let class = if shown.kind == archforge_er::DIAGRAM_KIND { archforge_er::SCHEMA } else { archforge_uml::PACKAGE };
                assert_eq!(rest.len(), 1, "one new element: {rest:?}");
                assert_eq!((rest[0].0, rest[0].1.class), (&of, class), "which the diagram is of");
                self.met.made_with_an_owner += 1;
            }
            Chosen::One(chosen) => {
                assert_eq!(rest, [], "nothing but the diagram");
                assert_eq!(&of, chosen, "it is of {:?}, and {:?} is chosen", now[&of], now[chosen]);
            }
        }
        self.met.made += 1;
    }

    fn agent_does(&mut self, model: &Model) -> Option<String> {
        const NAMES: [&str; 6] = ["Desk", "Loan", "Rooms", "Services", "Shop", "Till"];
        let of = |class| model.iter().filter(|(_, e)| e.class == class).map(|(id, _)| id.clone()).collect::<Vec<_>>();
        let (packages, classes, schemas) = (of(archforge_uml::PACKAGE), of(archforge_uml::CLASS), of(archforge_er::SCHEMA));
        let any: Vec<String> =
            [packages.clone(), classes.clone(), of(archforge_uml::INTERFACE), of(archforge_uml::ASSOCIATION_CLASS), schemas.clone()].concat();
        let chosen = match &self.chosen {
            Chosen::One(id) if self.at() == Some(Step::Details) => Some(id.clone()),
            _ => None,
        };
        let name = NAMES[self.n.under(NAMES.len())];
        let package = self.n.one(&packages).cloned().unwrap_or_default();
        let class = self.n.one(&classes).cloned().unwrap_or_default();
        let one = self.n.one(&any).cloned().unwrap_or_default();
        let target = chosen.clone().filter(|_| self.n.under(2) == 0).unwrap_or(one);
        let kind = model.get(&target).map(|e| e.class);
        let all = |id: &str| path(model, id).len() == 1 && model[id].class == archforge_uml::PACKAGE;
        let full = any.len() > 22;
        let (command, params) = match self.n.under(24) {
            20.. if chosen.is_some() => {
                let chosen = chosen.filter(|id| !all(id) || self.n.under(8) == 0)?;
                ("element.remove", json!({ "ids": [chosen] }))
            }
            0 | 1 if !full => ("uml.package.add", json!({ "name": name, "parent": package })),
            2 | 3 if !full => ("uml.class.add", json!({ "package": package, "name": name })),
            4 if !full => ("uml.nested.add", json!({ "owner": class, "kind": "class", "name": name })),
            5 if !full => ("uml.nested.add", json!({ "owner": class, "kind": "interface", "name": name })),
            6 if !full => {
                let to = self.n.one(&classes).cloned().unwrap_or_default();
                let name = if self.n.under(2) == 0 { "" } else { name };
                ("uml.association-class.add", json!({ "from": class, "to": to, "name": name }))
            }
            7 if !full => ("er.schema.add", json!({ "name": name })),
            8..11 => match kind {
                Some(archforge_uml::PACKAGE) => ("uml.package.rename", json!({ "package": target, "name": name })),
                Some(archforge_uml::CLASS) => ("uml.class.rename", json!({ "class": target, "name": name })),
                Some(archforge_er::SCHEMA) => ("er.schema.rename", json!({ "schema": target, "name": name })),
                _ => return None,
            },
            11..14 => match kind {
                Some(archforge_uml::PACKAGE) => ("uml.package.move", json!({ "package": target, "to": package })),
                Some(archforge_uml::CLASS) => ("uml.class.move", json!({ "class": target, "package": package })),
                _ => return None,
            },
            14 | 15 => ("edit.undo", json!({})),
            16 => ("edit.redo", json!({})),
            _ if model.contains_key(&target) && all(&target) && self.n.under(8) > 0 => return None,
            _ => ("element.remove", json!({ "ids": [target] })),
        };
        archforge_ui_egui::testing::run(self.h.state_mut(), command, params.clone()).ok()?;
        self.h.run();
        self.did.0.push(format!("agent: {command} {}", self.in_names(model, &params)));
        Some(command.into())
    }

    fn in_names(&self, model: &Model, params: &Json) -> String {
        let mut said = params.to_string();
        for (id, element) in model.iter().filter(|(id, _)| params.to_string().contains(id.as_str())) {
            let holders = element.holder.iter().flat_map(|holder| path(model, holder)).map(|e| format!("{}/", e.name));
            said = said.replace(id, &(holders.collect::<String>() + &element.name));
        }
        said
    }

    fn follow(&mut self, was: &Model) {
        let Some(kind) = self.kind() else { return };
        let now = self.model();
        let is_top = |model: &Model, id: &str| model[id].class == archforge_uml::PACKAGE && path(model, id).len() == 1;
        let top = |model: &Model| model.keys().find(|id| is_top(model, id)).cloned();
        self.chosen = match &self.chosen {
            Chosen::One(id) if now.contains_key(id) => return,
            Chosen::One(id) if kind == USE_CASE_DIAGRAM && !is_top(was, id) => {
                self.met.removed += 1;
                Chosen::Gone
            }
            Chosen::New if kind != archforge_er::DIAGRAM_KIND && top(was).is_none() => top(&now).map_or(Chosen::New, Chosen::One),
            Chosen::One(_) | Chosen::New => Chosen::New,
            Chosen::Gone => return,
        };
    }

    fn agent(&mut self) {
        let (was, at, before) = (self.model(), (self.at(), self.kind()), self.shown());
        let Some(did) = self.agent_does(&was) else { return };
        assert_eq!((self.at(), self.kind()), at, "{did}: the dialog stays at its step and its kind");
        self.follow(&was);
        let (Some(before), Some(shown)) = (before, self.shown()) else { return };
        assert_eq!(shown.rows.is_some(), before.rows.is_some(), "{did}: the list stays open or closed");
        if self.chosen == Chosen::Gone {
            self.met.asked += 1;
            assert_eq!(shown.name, before.name, "{did}: the name stays");
            assert!(shown.notice.as_ref().is_some_and(|said| said.ends_with(" was removed. Choose another context.")), "{:?}", shown.notice);
        }
        if self.typed && before.name != self.given {
            assert_eq!(shown.name, before.name, "{did}: the name typed stays");
        }
        self.told(&shown);
    }
}

fn walks(first: u64, rounds: u64) -> Met {
    let mut met = Met::default();
    for seed in first..first + rounds {
        let _again = Seed(seed);
        let mut walk = Walk::new(seed);
        walk.met = met;
        for _ in 0..100 {
            if walk.n.under(5) < 3 { walk.person() } else { walk.agent() }
        }
        met = walk.met;
    }
    met
}

#[test]
fn new_diagram_beside_an_agent_makes_what_it_says() {
    let met = walks(1064, 20);
    let Met { made, made_with_an_owner, picked, picked_by_key, picked_by_number, refused, removed, asked, not_made, lists } = met;
    let times = [made, made_with_an_owner, picked, picked_by_key, picked_by_number, refused, removed, asked, not_made, lists];
    assert!(times.iter().all(|&times| times > 2), "{met:?}");
}

#[test]
#[ignore = "a long run"]
fn long_run_new_diagram_beside_an_agent() {
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let met = walks(given("LONG_SEED").unwrap_or(1064), given("LONG_ROUNDS").unwrap_or(500));
    println!("{met:?}");
}
