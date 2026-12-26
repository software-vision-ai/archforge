//! New diagram at random beside an agent (AR-1064): a person types a name, opens the list, picks, goes
//! back, takes another kind, cancels and creates, while an agent adds, renames, moves and removes elements
//! and takes its steps back, what the diagram is to be of among them. Whatever they do, Create makes the
//! one diagram that the dialog says, and nothing else does.

use std::collections::{BTreeMap, BTreeSet};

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
/// What Context says once the element chosen was removed.
const ASKS: &str = "Choose a context";

/// Numbers that look random, the same for the same seed.
struct Numbers(u64);

impl Numbers {
    /// The next of them under `n`.
    fn under(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    fn one<'a, T>(&mut self, of: &'a [T]) -> Option<&'a T> {
        if of.is_empty() { None } else { of.get(self.under(of.len())) }
    }
}

/// An element of the model as its place says: its id, its class, its name, and the id of what holds it.
#[derive(Debug, Clone, PartialEq)]
struct Element {
    class: archforge_mof::ClassId,
    name: String,
    holder: Option<String>,
}

/// The model's elements by their ids.
type Model = BTreeMap<String, Element>;

fn model(st: &Store) -> Model {
    let id = |o: Obj| st.uuid(o).unwrap().to_string();
    let of = |o: Obj| Element {
        class: st.class_of(o).unwrap(),
        name: archforge_core::name_of(st, o),
        holder: st.container(o).unwrap().map(|(holder, _)| id(holder)),
    };
    st.alive().map(|o| (id(o), of(o))).collect()
}

/// The word Context has for a kind of element, none for one that is no context.
fn word(class: archforge_mof::ClassId) -> Option<&'static str> {
    Some(match class {
        archforge_uml::PACKAGE => "Package",
        archforge_uml::CLASS => "Class",
        archforge_uml::ASSOCIATION_CLASS => "Association class",
        archforge_uml::INTERFACE => "Interface",
        _ => return None,
    })
}

/// Whether `said` in a path means `element`: its name, with its kind or a number where that tells it apart.
/// One without a name is called by its ends.
fn means(said: &str, element: &Element) -> bool {
    if element.name.is_empty() {
        return said.contains('→');
    }
    let added = said.strip_prefix(&*element.name).and_then(|more| more.strip_prefix(" (")).and_then(|more| more.strip_suffix(')'));
    said == element.name || added.is_some_and(|by| Some(by) == word(element.class) || by.parse::<u32>().is_ok())
}

/// The elements of `model` from the project down to `id`.
fn path<'a>(model: &'a Model, id: &str) -> Vec<&'a Element> {
    let mut path: Vec<&Element> =
        std::iter::successors(model.get(id), |e| model.get(e.holder.as_ref()?)).take_while(|e| word(e.class).is_some()).collect();
    path.reverse();
    path
}

/// The elements that `said` means, as a row of Context says one: `Shop › Desk · Class`.
fn contexts(model: &Model, said: &str) -> BTreeSet<String> {
    let Some((names, kind)) = said.rsplit_once(" · ") else { return BTreeSet::new() };
    let names: Vec<&str> = names.split(" › ").collect();
    let is = |id: &String, e: &Element| {
        let path = path(model, id);
        word(e.class) == Some(kind) && path.len() == names.len() && names.iter().zip(path).all(|(said, e)| means(said, e))
    };
    model.iter().filter(|(id, e)| is(id, e)).map(|(id, _)| id.clone()).collect()
}

/// The kinds of diagram, each with the words before its field and those for a new element.
const KINDS: [(&str, &str, &str); 3] = [
    (STRUCTURE_DIAGRAM, "Package: ", "New package"),
    (USE_CASE_DIAGRAM, "Context: ", "New package"),
    (archforge_er::DIAGRAM_KIND, "Schema: ", "New schema"),
];

/// The elements that the closed field of a `kind` means, saying `said`.
fn of_field(model: &Model, kind: &str, said: &str) -> BTreeSet<String> {
    if kind == USE_CASE_DIAGRAM {
        let mut parts = said.splitn(3, " · ");
        let (name, word, holders) = (parts.next().unwrap(), parts.next().unwrap_or_default(), parts.next());
        if let Some(holders) = holders {
            return contexts(model, &format!("{holders} › {name} · {word}"));
        }
        let is = |e: &Element| self::word(e.class) == Some(word) && means(name, e);
        return model.iter().filter(|(_, e)| is(e)).map(|(id, _)| id.clone()).collect();
    }
    let class = if kind == STRUCTURE_DIAGRAM { archforge_uml::PACKAGE } else { archforge_er::SCHEMA };
    model.iter().filter(|(_, e)| e.class == class && e.name == said).map(|(id, _)| id.clone()).collect()
}

/// What the dialog shows in its last step.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    kind: &'static str,
    field: String,
    name: String,
    notice: Option<String>,
    /// The rows of the open list, each by its id and as a screen reader says it.
    rows: Option<Vec<(String, String)>>,
}

/// What a person does: a click on a control, a key, or a letter.
#[derive(Debug, Clone, PartialEq)]
enum Act {
    Press(String),
    Key(Key, Modifiers),
    Letter(char),
}

/// What a new diagram is to be of, by what was picked and what became of that since.
#[derive(Debug, Clone, PartialEq)]
enum Chosen {
    /// One of these, more than one only where a list shows them alike.
    One(BTreeSet<String>),
    New,
    /// Nothing: it was removed.
    Gone,
}

/// A run of steps.
struct Walk {
    h: Harness<'static, Shell>,
    n: Numbers,
    seed: u64,
    did: Vec<String>,
    chosen: Chosen,
    /// The kind that `chosen` is for, as long as the dialog has shown it and stays at it, also on its cards.
    chosen_for: Option<&'static str>,
    /// The name the dialog gave last, while none was typed.
    given: String,
    typed: bool,
    met: Met,
}

/// How often what is to be checked came about.
#[derive(Debug, Default, Clone, Copy)]
struct Met {
    made: usize,
    made_with_an_owner: usize,
    refused: usize,
    removed: usize,
    asked: usize,
    not_made: usize,
    lists: usize,
}

impl Drop for Walk {
    fn drop(&mut self) {
        if std::thread::panicking() {
            println!("{}\nagain with LONG_SEED={} LONG_ROUNDS=1", self.did.join("\n"), self.seed);
        }
    }
}

impl Walk {
    fn new(seed: u64) -> Walk {
        let mut n = Numbers(seed);
        let h = if n.under(3) == 0 {
            workspace_harness(ThemeKind::Light, SIZE)
        } else {
            let (mut h, _) = library(ThemeKind::Light, SIZE);
            for schema in ["billing", "sales"] {
                super::use_case_contexts::run(&mut h, "er.schema.add", json!({ "name": schema }));
            }
            h
        };
        Walk { h, n, seed, did: Vec::new(), chosen: Chosen::New, chosen_for: None, given: String::new(), typed: false, met: Met::default() }
    }

    fn model(&self) -> Model {
        model(doc(&self.h))
    }

    /// The step the open dialog is at.
    fn at(&self) -> Option<Step> {
        self.h.state().diagrams.new.as_ref().map(|new| new.step)
    }

    /// The kind the open dialog is at.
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
        })
    }

    /// The words for a new element, which name the project where its package is still to be made.
    fn new_one(&self, kind: &str) -> &'static str {
        let packages = self.model().values().any(|e| e.class == archforge_uml::PACKAGE);
        let words = KINDS.into_iter().find(|(k, ..)| *k == kind).unwrap().2;
        if kind == archforge_er::DIAGRAM_KIND || packages { words } else { "Commerce platform" }
    }

    /// What the field says is chosen.
    fn says(&self, shown: &Shown) -> Chosen {
        if shown.field == ASKS {
            return Chosen::Gone;
        }
        if shown.field == self.new_one(shown.kind) {
            return Chosen::New;
        }
        let of = of_field(&self.model(), shown.kind, &shown.field);
        assert!(!of.is_empty(), "nothing is called {:?}", shown.field);
        Chosen::One(of)
    }

    /// What the person does next where the dialog is by now. `shown` is what it shows in its last step.
    fn next(&mut self, shown: Option<&Shown>) -> Act {
        let press = |id: &str| Act::Press(id.into());
        let key = |key| Act::Key(key, Modifiers::NONE);
        let dice = self.n.under(40);
        let Some(step) = self.at() else {
            // On what is selected, or on nothing.
            let model = self.model();
            let some: Vec<&String> = model.iter().filter(|(_, e)| word(e.class).is_some()).map(|(id, _)| id).collect();
            let selected = self.n.one(&some).filter(|_| dice < 20).map(|id| id.as_str());
            select(&mut self.h, selected.as_slice());
            (self.typed, self.chosen_for) = (false, None);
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
                10..14 if step == Step::Kind => press(&format!("workspace.new-diagram.type.{USE_CASE_DIAGRAM}")),
                14 | 15 => key(*self.n.one(&[Key::ArrowDown, Key::ArrowRight, Key::Tab]).unwrap()),
                16 if step == Step::Type => press(BACK),
                17..23 => key(Key::Enter),
                _ => press("workspace.new-diagram.continue"),
            };
        };
        if let Some(rows) = &shown.rows {
            return match dice {
                2..14 if !rows.is_empty() => press(&self.n.one(rows).unwrap().0),
                14..19 => Act::Letter(*self.n.one(&['s', 'd', 'o', 'r', ' ']).unwrap()),
                19..23 => key(Key::Backspace),
                23..27 => key(Key::ArrowDown),
                27..31 => key(Key::ArrowUp),
                31 => press(CREATE),
                _ => key(Key::Enter),
            };
        }
        // Create comes less often where it makes something and ends the dialog.
        let gone = self.chosen == Chosen::Gone;
        match dice {
            2 => press(BACK),
            3..6 => press(NAME),
            6..13 => Act::Letter(*self.n.one(&['x', 'y', ' ']).unwrap()),
            13..17 => key(Key::Backspace),
            17 | 18 => key(Key::Tab),
            19 => Act::Key(Key::Tab, Modifiers::SHIFT),
            20..34 if !gone || dice < 26 => press(OF),
            34 | 35 => key(Key::Enter),
            _ => press(CREATE),
        }
    }

    /// Does `act`, and lets the window draw.
    fn does(&mut self, act: &Act) {
        self.did.push(format!("person: {act:?}"));
        match act {
            Act::Press(id) => press(&mut self.h, id),
            Act::Key(pressed, modifiers) => key(&mut self.h, *pressed, *modifiers),
            Act::Letter(' ') => {
                // As a window sends the space bar: the key, and what it types.
                self.h.key_down(Key::Space);
                self.h.event(Event::Text(" ".into()));
                self.h.key_up(Key::Space);
                self.h.run();
            }
            Act::Letter(letter) => {
                self.h.event(Event::Text(letter.to_string()));
                self.h.run();
            }
        }
    }

    /// A step of the person, and that only Create or Enter make anything, and just what the dialog said.
    fn person(&mut self) {
        let (was, before) = (self.model(), self.shown());
        let kept = rows_now(&self.h);
        let act = self.next(before.as_ref());
        self.does(&act);
        let presses = |id: &str| matches!(&act, Act::Press(pressed) if pressed == id);
        let (now, after) = (self.model(), self.shown());
        if now != was {
            let before = before.unwrap_or_else(|| panic!("{act:?} makes something, and the dialog shows no details"));
            assert!(self.at().is_none(), "{act:?} makes something, and the dialog stays");
            assert!(presses(CREATE) || matches!(act, Act::Key(Key::Enter, _) | Act::Letter(' ')), "{act:?} makes something");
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
        let open = before.as_ref().is_some_and(|before| before.rows.is_some());
        // An open list takes the key, and a click beside it, for itself.
        if !open && (presses(CANCEL) || matches!(act, Act::Key(Key::Escape, _))) {
            assert_eq!(self.at(), None, "{act:?} closes the dialog");
        }
        self.chosen_for = self.chosen_for.filter(|kind| self.kind() == Some(kind));
        let Some(shown) = after else { return };
        if let Some(before) = &before {
            if presses(CREATE) && before.rows.is_none() {
                match &self.chosen {
                    Chosen::Gone => self.met.not_made += 1,
                    // A new one's name may be taken, and a diagram has one.
                    _ if before.name.trim().is_empty() => self.met.refused += 1,
                    Chosen::New if shown.notice.is_some() => self.met.refused += 1,
                    of => panic!("Create makes nothing of {of:?} and says {:?}", shown.notice),
                }
                assert_eq!((&shown.name, &shown.field), (&before.name, &before.field), "what Create refused stays");
            }
            let closed = before.rows.is_some() && shown.rows.is_none();
            let picked = before.rows.iter().flatten().position(|(id, _)| presses(id));
            if let Some(row) = picked.filter(|_| closed) {
                self.chosen = self.of_row(before, row);
                self.agrees(&shown);
            } else if shown.field != before.field || closed && !matches!(act, Act::Key(Key::Escape, _)) {
                // Two packages or schemas of one name read alike in the field, so one taken by a key shows
                // only in that the list closes.
                self.chosen = self.says(&shown);
            }
            self.typed |= matches!(act, Act::Letter(_) | Act::Key(Key::Backspace, _)) && shown.name != before.name;
        } else if self.chosen_for.is_some() {
            // Back from the cards, it is as it was.
            self.agrees(&shown);
        } else {
            self.chosen = self.says(&shown);
            self.chosen_for = Some(shown.kind);
        }
        self.told(&shown);
    }

    /// What the row at the place `row` of the list `shown` is.
    fn of_row(&self, shown: &Shown, row: usize) -> Chosen {
        let said = &shown.rows.as_ref().unwrap()[row].1;
        if *said == self.new_one(shown.kind) {
            return Chosen::New;
        }
        let model = self.model();
        let of = if shown.kind == USE_CASE_DIAGRAM { contexts(&model, said) } else { of_field(&model, shown.kind, said) };
        assert!(!of.is_empty(), "nothing is called {said:?}");
        Chosen::One(of)
    }

    /// Checks that the field says what is chosen.
    fn agrees(&self, shown: &Shown) {
        let agrees = match (&self.chosen, self.says(shown)) {
            (Chosen::One(of), Chosen::One(says)) => of.iter().any(|id| says.contains(id)),
            (chosen, says) => *chosen == says,
        };
        assert!(agrees, "{:?} is chosen, and the field says {:?}", self.chosen, shown.field);
    }

    /// Notes the name given, and checks the rows of the open list: no two of Context's read alike, and each is
    /// an element's.
    fn told(&mut self, shown: &Shown) {
        if !self.typed || shown.name.trim().is_empty() {
            (self.given, self.typed) = (shown.name.clone(), false);
        }
        if let Some(rows) = shown.rows.as_ref().filter(|_| shown.kind == USE_CASE_DIAGRAM) {
            let each: BTreeSet<&String> = rows.iter().map(|(_, said)| said).collect();
            assert_eq!(each.len(), rows.len(), "two rows read alike: {rows:#?}");
            (0..rows.len()).for_each(|row| _ = self.of_row(shown, row));
            self.met.lists += 1;
        }
    }

    /// Checks what Create made: `was` became `now`, with the dialog as in `shown` before.
    fn made(&mut self, was: &Model, now: &Model, shown: &Shown) {
        // What a diagram has of its own: its look, its type, and that it is its element's default.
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
                let said = of_field(was, shown.kind, &shown.field);
                assert!(chosen.contains(&of) && said.contains(&of), "it is of {:?}, the field said {:?}", now[&of], shown.field);
            }
        }
        self.met.made += 1;
    }

    /// One command of the agent, some of them on what is chosen; none when the model refuses it.
    fn agent_does(&mut self, model: &Model) -> Option<String> {
        const NAMES: [&str; 6] = ["Desk", "Loan", "Rooms", "Services", "Shop", "Till"];
        let of = |class| model.iter().filter(|(_, e)| e.class == class).map(|(id, _)| id.clone()).collect::<Vec<_>>();
        let (packages, classes, schemas) = (of(archforge_uml::PACKAGE), of(archforge_uml::CLASS), of(archforge_er::SCHEMA));
        let any: Vec<String> =
            [packages.clone(), classes.clone(), of(archforge_uml::INTERFACE), of(archforge_uml::ASSOCIATION_CLASS), schemas.clone()].concat();
        let chosen: Vec<String> = match &self.chosen {
            Chosen::One(of) if self.at() == Some(Step::Details) => of.iter().filter(|id| model.contains_key(*id)).cloned().collect(),
            _ => Vec::new(),
        };
        let name = NAMES[self.n.under(NAMES.len())];
        let package = self.n.one(&packages).cloned().unwrap_or_default();
        let class = self.n.one(&classes).cloned().unwrap_or_default();
        let target = if self.n.under(2) == 0 && !chosen.is_empty() { &chosen } else { &any };
        let target = self.n.one(target).cloned().unwrap_or_default();
        let kind = model.get(&target).map(|e| e.class);
        // As many as a list shows without scrolling, more or less.
        let full = any.len() > 22;
        let (command, params) = match self.n.under(24) {
            20.. if !chosen.is_empty() => ("element.remove", json!({ "ids": [chosen[0]] })),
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
            _ => ("element.remove", json!({ "ids": [target] })),
        };
        archforge_ui_egui::testing::run(self.h.state_mut(), command, params.clone()).ok()?;
        self.h.run();
        self.did.push(format!("agent: {command} {}", self.in_names(model, &params)));
        Some(command.into())
    }

    /// `params` with the names of the elements it has the ids of.
    fn in_names(&self, model: &Model, params: &Json) -> String {
        let mut said = params.to_string();
        for (id, element) in model.iter().filter(|(id, _)| params.to_string().contains(id.as_str())) {
            let holders = element.holder.iter().flat_map(|holder| path(model, holder)).map(|e| format!("{}/", e.name));
            said = said.replace(id, &(holders.collect::<String>() + &element.name));
        }
        said
    }

    /// What is chosen, now that the agent has made another model of `was`.
    fn follow(&mut self, was: &Model) {
        let Some(kind) = self.chosen_for else { return };
        let now = self.model();
        let is_top = |model: &Model, id: &String| model.get(id).is_some_and(|e| e.class == archforge_uml::PACKAGE) && path(model, id).len() == 1;
        let top = |model: &Model| model.keys().find(|id| is_top(model, id)).cloned();
        match &mut self.chosen {
            Chosen::One(of) => {
                let (alike, project) = (of.len(), of.iter().any(|id| is_top(was, id)));
                of.retain(|id| now.contains_key(id));
                if of.is_empty() {
                    let asks = kind == USE_CASE_DIAGRAM && !project;
                    self.met.removed += usize::from(asks);
                    self.chosen = if asks { Chosen::Gone } else { Chosen::New };
                } else if of.len() < alike {
                    // Of some that the field cannot tell apart, the one chosen may be the one removed.
                    match self.shown() {
                        Some(shown) if self.says(&shown) == Chosen::New => self.chosen = Chosen::New,
                        Some(_) => {}
                        None => self.chosen_for = None,
                    }
                }
            }
            // The project's own package stays chosen, made or not.
            Chosen::New if kind != archforge_er::DIAGRAM_KIND && top(was).is_none() => {
                if let Some(made) = top(&now) {
                    self.chosen = Chosen::One([made].into());
                }
            }
            Chosen::New | Chosen::Gone => {}
        }
    }

    /// A step of the agent, which the window then shows, and that the dialog goes on with what was chosen, or
    /// asks for another where that is gone.
    fn agent(&mut self) {
        let (was, at, before) = (self.model(), self.at(), self.shown());
        let Some(did) = self.agent_does(&was) else { return };
        assert_eq!(self.at(), at, "{did}: the dialog stays at its step");
        self.follow(&was);
        let (Some(before), Some(shown)) = (before, self.shown()) else { return };
        assert_eq!((shown.kind, shown.rows.is_some()), (before.kind, before.rows.is_some()), "{did}: the kind and the list");
        self.agrees(&shown);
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

/// `rounds` walks of 100 steps from the seed `first` on.
fn walks(first: u64, rounds: u64) -> Met {
    let mut met = Met::default();
    for seed in first..first + rounds {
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
    let Met { made, made_with_an_owner, refused, removed, asked, not_made, lists } = met;
    assert!([made, made_with_an_owner, refused, removed, asked, not_made, lists].iter().all(|&times| times > 2), "{met:?}");
}

/// The walks of [`new_diagram_beside_an_agent_makes_what_it_says`], many more of them and others every
/// night.
#[test]
#[ignore = "a long run"]
fn long_run_new_diagram_beside_an_agent() {
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let met = walks(given("LONG_SEED").unwrap_or(1064), given("LONG_ROUNDS").unwrap_or(500));
    println!("{met:?}");
}
