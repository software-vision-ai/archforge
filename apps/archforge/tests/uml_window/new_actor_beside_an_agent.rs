use std::collections::BTreeMap;
use std::sync::Arc;

use super::actor_figures::{Window, selected, wheel_at};
use super::actor_properties::{begin_hold, end_hold, other_branch};
use super::actors::{added, agent};
use super::actors_at_random::{Actor, Plain};
use super::beside_an_agent::{Did, Numbers, Seed};
use super::new_actor::{CANCEL, CREATE, HELD, NAME, NAME_REFUSED, PACKAGE, PACKAGE_REFUSED, TOOL};
use super::new_actor::{back_on_the_canvas, is_open, name, package, restored, rows, taken};
use super::new_diagram::keyboard;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, at, doc, library, run, tap, typed};
use super::*;
use archforge_mof::Uuid;
use archforge_mof::rows::Rows;
use archforge_ui_egui::testing::said;
use archforge_uml::USE_CASE_DIAGRAM;
use egui::{Event, ImeEvent, Key, Modifiers, vec2};
use serde_json::{Value as Json, json};

const LONGEST: usize = 128;
const ACTORS: [&str; 6] = ["Actor 1", "actor 2", "Actor 3", "Member", "Guest", "会員"];
const PACKAGES: [&str; 5] = ["Services", "Rooms", "Shop", "Archive", "Annex"];

#[derive(Clone)]
struct Model {
    plain: Plain,
    packages: Vec<(String, String)>,
    rows: Arc<Rows>,
    objects: usize,
}

impl Model {
    fn read(h: &mut Window) -> Model {
        let listed = agent(h, "uml.package.list", json!({}));
        let path = |p: &Json| p["path"].as_array().unwrap().iter().chain([&p["name"]]).map(|n| n.as_str().unwrap()).collect::<Vec<_>>().join(" › ");
        let packages = listed["packages"].as_array().unwrap().iter().map(|p| (p["id"].as_str().unwrap().to_string(), path(p))).collect();
        Model { plain: Plain::read(h), packages, rows: rows_now(h), objects: doc(h).alive().count() }
    }

    fn path(&self, package: &str) -> Option<&String> {
        self.packages.iter().find(|(id, _)| id == package).map(|(_, path)| path)
    }

    fn free_name(&self, package: &str) -> String {
        (1..).map(|n| format!("Actor {n}")).find(|name| !self.plain.taken(package, name, "")).unwrap()
    }

    fn why_not(&self, package: &str, name: &str) -> Option<(&'static str, String)> {
        if name.trim().is_empty() {
            return Some(("refused, blank", "A name can't be empty.".into()));
        }
        if name.trim() != name {
            return Some(("refused, spaces around it", "It can't start or end with a space.".into()));
        }
        let has_it = |a: &&Actor| a.package == package && a.name.to_lowercase() == name.to_lowercase();
        self.plain.actors.values().find(has_it).map(|a| ("refused, taken", taken(&a.name)))
    }

    fn narrowed(&self, by: &str) -> Vec<&(String, String)> {
        let words: Vec<String> = by.to_lowercase().replace('›', " ").split_whitespace().map(str::to_string).collect();
        self.packages.iter().filter(|(_, path)| words.iter().all(|word| path.to_lowercase().contains(word))).collect()
    }
}

#[derive(Debug, Clone)]
enum Name {
    Suggested { name: String, selected: bool },
    Typed(String),
}

impl Name {
    fn text(&self) -> &str {
        match self {
            Name::Suggested { name, .. } | Name::Typed(name) => name,
        }
    }
}

#[derive(Debug, Clone)]
enum Package {
    Chosen { id: String, path: String },
    Gone { path: String },
}

#[derive(Debug, Clone, Default)]
struct List {
    typed: String,
    reached: Option<String>,
}

#[derive(Debug, Clone)]
struct Form {
    diagram: String,
    clicked: [f64; 2],
    name: Name,
    package: Package,
    refused: Option<[String; 2]>,
    list: Option<List>,
    keyboard: &'static str,
}

type Met = BTreeMap<&'static str, u32>;

fn in_other_letters(name: &str) -> String {
    let upper = name.to_uppercase();
    if upper == name { name.to_lowercase() } else { upper }
}

struct Walk {
    h: Window,
    host: Arc<SavingHost>,
    n: Numbers,
    now: Model,
    past: Vec<Arc<Rows>>,
    future: Vec<Arc<Rows>>,
    seen: Vec<Model>,
    held: Option<&'static str>,
    form: Option<Form>,
    did: Did,
    met: Met,
    fresh: usize,
}

impl Walk {
    fn new(seed: u64) -> Walk {
        let mut n = Numbers(seed);
        let size = if n.under(2) == 0 { vec2(800.0, 500.0) } else { SIZE };
        let (mut h, made) = library(ThemeKind::Light, size);
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        for of in ["Drawer", "Rooms", "Services"] {
            let d = run(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": made[of], "name": of }));
            archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d).unwrap());
        }
        let seen = vec![Model::read(&mut h)];
        for area in ["Services", "Area 1", "Area 2", "Area 3", "Area 4", "Area 5", "Area 6", "Area 7", "Area 8"] {
            run(&mut h, "uml.package.add", json!({ "name": area, "parent": made["Shop"] }));
        }
        for called in ["Actor 1", "Member"] {
            added(&mut h, &made["Services"], called);
        }
        let host = Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        h.run();
        let (now, did) = (Model::read(&mut h), Did(Vec::new()));
        Walk { h, host, n, now, past: Vec::new(), future: Vec::new(), seen, held: None, form: None, did, met: Met::new(), fresh: 0 }
    }

    fn met(&mut self, what: &'static str) {
        *self.met.entry(what).or_default() += 1;
    }

    fn does(&mut self, what: impl Into<String>) {
        self.did.0.push(what.into());
    }

    fn labels(&self) -> [Option<String>; 2] {
        let session = self.h.state().session.as_ref().unwrap();
        [session.undo_label(), session.redo_label()].map(|label| label.map(str::to_string))
    }

    fn agrees(&self) {
        assert!(rows_now(&self.h) == self.now.rows, "the model is as it was");
        assert_eq!(doc(&self.h).alive().count(), self.now.objects, "no object more or fewer");
        let Some(form) = &self.form else { return assert!(!is_open(&self.h), "the form is closed") };
        assert!(is_open(&self.h), "the form is open");
        assert_eq!(name(&self.h), form.name.text(), "the name, {:?}", form.name);
        let says = |id| said(&self.h, id).map(|(said, ..)| said);
        let refused = form
            .refused
            .as_ref()
            .filter(|[package, name]| matches!(&form.package, Package::Chosen { id, .. } if id == package) && form.name.text() == name);
        let why = refused.and_then(|[package, name]| self.now.why_not(package, name)).map(|(_, why)| why);
        assert_eq!(says(NAME_REFUSED), why, "what is wrong with the name");
        let (shown, gone) = match &form.package {
            Package::Chosen { path, .. } => (path.as_str(), None),
            Package::Gone { path } => ("Choose a package", Some(format!("{path} was removed. Choose another package."))),
        };
        assert_eq!((package(&self.h).as_str(), says(PACKAGE_REFUSED)), (shown, gone), "the package, {:?}", form.package);
        let busy = self.held.is_some();
        let why_off = busy.then(|| "The project is busy".to_string());
        assert_eq!((says(HELD), said(&self.h, CREATE).unwrap().1), (why_off, busy), "whether the project is busy");
        assert_eq!(keyboard(&self.h).as_deref(), Some(form.keyboard), "where the keyboard is");
        let line = form.list.as_ref().map(|list| if list.typed.is_empty() { "Type to filter".into() } else { format!("Filter: {}", list.typed) });
        assert_eq!(says(&format!("{PACKAGE}.filter")), line, "the list's line");
        let offered = form.list.as_ref().map_or(Vec::new(), |list| self.now.narrowed(&list.typed));
        let drawn = rows(&self.h);
        for (id, path) in &drawn {
            let n: usize = id.rsplit('.').next().unwrap().parse().unwrap();
            assert_eq!(offered.get(n).map(|(_, path)| path), Some(path), "row {n} of {offered:?}");
        }
        assert!(drawn.len() == offered.len() || drawn.len() > 3, "{drawn:?} of {offered:?}");
    }

    fn follow(&mut self) -> bool {
        let Some(form) = &mut self.form else { return false };
        if !self.now.plain.diagrams.contains_key(&form.diagram) {
            self.form = None;
            back_on_the_canvas(&self.h, "its diagram is gone");
            read_out(&self.h, "The diagram was removed, so no actor was made.", "workspace.canvas.notice");
            self.met("closed without its diagram");
            return true;
        }
        let mut what = Vec::new();
        if let Package::Chosen { id, path } = &mut form.package {
            match self.now.path(id) {
                Some(now) => {
                    if now != path {
                        what.push("the package has another path");
                    }
                    path.clone_from(now);
                    let taken = self.now.plain.taken(id, form.name.text(), "");
                    match &mut form.name {
                        Name::Suggested { name, .. } if taken => {
                            what.push("the suggestion is taken meanwhile");
                            *name = self.now.free_name(id);
                        }
                        Name::Typed(_) if taken => what.push("the typed name is taken meanwhile"),
                        _ => {}
                    }
                }
                None => {
                    what.push("the package is gone");
                    form.package = Package::Gone { path: std::mem::take(path) };
                }
            }
        }
        if let Some(List { typed, reached }) = &mut form.list {
            let left = self.now.narrowed(typed);
            reached.take_if(|row| !left.iter().any(|(id, _)| id == row));
        }
        what.iter().for_each(|what| self.met(what));
        !what.is_empty()
    }

    fn person(&mut self) {
        match &self.form {
            None => self.opens_the_form(),
            Some(Form { list: Some(_), .. }) => self.in_the_list(),
            Some(_) => self.in_the_form(),
        }
        self.agrees();
    }

    fn form(&mut self) -> &mut Form {
        self.form.as_mut().expect("the form is open")
    }

    fn opens_the_form(&mut self) {
        let open = self.h.state().canvas.active.map(|d| d.to_string()).filter(|d| self.now.plain.diagrams.contains_key(d));
        let Some(diagram) = open.filter(|_| self.n.under(3) > 0) else { return self.opens_a_diagram("person") };
        let zoom = *self.n.one(&[0.5, 1.0, 1.7]).unwrap();
        self.h.state_mut().canvas.zoom = zoom;
        self.h.run();
        press(&mut self.h, TOOL);
        let canvas = rect_of(&self.h, "workspace.canvas");
        let spot = canvas.center() + canvas.size() * vec2(self.n.under(60) as f32 - 30.0, self.n.under(40) as f32 - 20.0) / 100.0;
        let from = (spot - canvas.min - self.h.state().canvas.pan) / zoom;
        let clicked = [from.x, from.y].map(f64::from);
        self.does(format!("person: clicks with the tool at {from:?} of {}", self.called(&diagram)));
        click(&mut self.h, spot);
        let under: Vec<&str> = self.now.plain.on(&diagram).filter(|(_, figure)| figure.covers(clicked)).map(|(actor, _)| actor.as_str()).collect();
        if !under.is_empty() {
            let selected = selected(&self.h);
            assert!(
                matches!(&selected[..], [actor] if under.contains(&actor.as_str())),
                "{selected:?} is selected, and {under:?} are under the click"
            );
            tap(&mut self.h, Key::Escape);
            return self.met("a click on a figure");
        }
        let st = doc(&self.h);
        let mut around =
            std::iter::successors(Some(at(st, &self.now.plain.diagrams[&diagram])), |o| st.container(*o).unwrap().map(|(holder, _)| holder));
        let nearest = around.find(|o| st.class_of(*o).unwrap() == archforge_uml::PACKAGE).unwrap();
        let id = st.uuid(nearest).unwrap().to_string();
        let path = self.now.path(&id).unwrap().clone();
        self.met(match path.matches(" › ").count() {
            _ if self.now.plain.diagrams[&diagram] != id => "opened on a diagram of a class",
            0 | 1 => "opened on a diagram of a package",
            _ => "opened on a diagram of a nested package",
        });
        self.form = Some(Form {
            diagram,
            clicked,
            name: Name::Suggested { name: self.now.free_name(&id), selected: true },
            package: Package::Chosen { id, path },
            refused: None,
            list: None,
            keyboard: NAME,
        });
    }

    fn opens_a_diagram(&mut self, who: &str) {
        let diagrams: Vec<String> = self.now.plain.diagrams.keys().cloned().collect();
        let Some(d) = self.n.one(&diagrams) else { return };
        self.does(format!("{who}: opens {}", self.called(d)));
        let shown = self.h.state().canvas.active;
        archforge_ui_egui::canvas::open(self.h.state_mut(), Uuid::parse(d).unwrap());
        self.h.run_steps(3);
        if self.form.is_some() && self.h.state().canvas.active != shown {
            self.met("another diagram opened over it");
        }
    }

    fn in_the_form(&mut self) {
        let eager = match self.form().keyboard {
            CREATE => 4,
            CANCEL => 1,
            _ => 0,
        };
        if self.n.under(5) < eager {
            return self.key_on_a_control(Key::Enter);
        }
        match self.n.under(27) {
            0..9 => self.gives_a_name(),
            9..12 => self.opens_the_list("the list opened by mouse", |h| press(h, PACKAGE)),
            12..15 => (0..=self.n.under(3)).for_each(|_| {
                self.tabs(Modifiers::NONE);
                self.agrees();
            }),
            15 => self.tabs(Modifiers::SHIFT),
            16..19 => self.key_on_a_control(Key::Enter),
            19 => self.key_on_a_control(Key::Space),
            20 => self.clicks_beside(),
            21 => self.cancels("cancelled by Escape", |h| tap(h, Key::Escape)),
            22 => self.cancels("cancelled by its button", |h| press(h, CANCEL)),
            _ => self.creates("created by its button", |h| press(h, CREATE)),
        }
    }

    fn key_on_a_control(&mut self, key: Key) {
        match (self.form().keyboard, key) {
            (NAME, Key::Enter) => self.creates("created by Enter", |h| tap(h, Key::Enter)),
            (NAME, _) => self.gives_a_name(),
            (PACKAGE, _) => self.opens_the_list("the list opened by key", |h| tap(h, key)),
            (CREATE, _) => self.creates("created by a key on Create", |h| tap(h, key)),
            _ => self.cancels("cancelled by a key on Cancel", |h| tap(h, key)),
        }
    }

    fn tabs(&mut self, modifiers: Modifiers) {
        self.does(format!("person: Tab, {modifiers:?}"));
        let stops: Vec<&str> = [NAME, PACKAGE, CREATE, CANCEL].into_iter().filter(|stop| *stop != CREATE || self.held.is_none()).collect();
        let from = stops.iter().position(|stop| *stop == self.form().keyboard).unwrap();
        let by = if modifiers.shift { stops.len() - 1 } else { 1 };
        key(&mut self.h, Key::Tab, modifiers);
        self.keyboard_on(stops[(from + by) % stops.len()]);
        self.met("Tab");
    }

    fn keyboard_on(&mut self, to: &'static str) {
        let form = self.form();
        if form.keyboard != to
            && let Name::Suggested { selected, .. } = &mut form.name
        {
            *selected = false;
        }
        form.keyboard = to;
    }

    fn gives_a_name(&mut self) {
        if self.form().keyboard != NAME {
            press(&mut self.h, NAME);
            self.keyboard_on(NAME);
        }
        let was = self.form().name.clone();
        let replaced = matches!(was, Name::Suggested { selected: true, .. }) && self.n.under(2) == 0;
        let (what, new) = match self.n.under(12) {
            0 => return self.edits("a letter more", |h| typed(h, "s"), |name| name.push('s')),
            1 => return self.edits("a letter less", |h| tap(h, Key::Backspace), |name| _ = name.pop()),
            2 => ("cleared", String::new()),
            3 => ("a blank name", "  ".into()),
            4 => ("spaces around it", " Member ".into()),
            5 => ("a very long name", "Interlibrary loan ".repeat(8)),
            6 => ("another script", self.n.one(&["会員", "Член", "Κηπουρός"]).unwrap().to_string()),
            7 if matches!(was, Name::Suggested { .. }) => ("the suggested name", was.text().to_string()),
            7..10 => ("a name of its package in other letters", self.a_name_there().unwrap_or("Guest".into())),
            _ => ("a free name", format!("Reader {}", self.fresh)),
        };
        self.fresh += 1;
        if !replaced {
            key(&mut self.h, Key::A, Modifiers::COMMAND);
        }
        let way = if new.is_empty() { "Backspace" } else { *self.n.one(&["typed", "pasted", "composed"]).unwrap() };
        self.does(format!("person: {what}, {way} over the suggestion: {replaced}: {new:?}"));
        match way {
            "Backspace" => tap(&mut self.h, Key::Backspace),
            "typed" => typed(&mut self.h, &new),
            "pasted" => self.h.event(Event::Paste(new.clone())),
            _ => self.h.event(Event::Ime(ImeEvent::Commit(new.clone()))),
        }
        self.h.run();
        self.form().name = Name::Typed(new.chars().take(LONGEST).collect());
        self.met(what);
        self.met(way);
        if replaced {
            self.met("over the suggestion");
        }
    }

    fn a_name_there(&mut self) -> Option<String> {
        let Package::Chosen { id, .. } = &self.form.as_ref()?.package else { return None };
        let there: Vec<&String> = self.now.plain.actors.values().filter(|a| a.package == *id).map(|a| &a.name).collect();
        self.n.one(&there).map(|name| in_other_letters(name))
    }

    fn edits(&mut self, what: &'static str, act: impl FnOnce(&mut Window), edit: impl FnOnce(&mut String)) {
        self.does(format!("person: {what}"));
        tap(&mut self.h, Key::End);
        act(&mut self.h);
        let mut name = self.form().name.text().to_string();
        edit(&mut name);
        self.form().name = Name::Typed(name.chars().take(LONGEST).collect());
        self.met(what);
    }

    fn opens_the_list(&mut self, how: &'static str, act: impl FnOnce(&mut Window)) {
        self.does(format!("person: {how}"));
        act(&mut self.h);
        self.keyboard_on(PACKAGE);
        self.form().list = Some(List::default());
        self.met(how);
    }

    fn clicks_beside(&mut self) {
        let window = self.h.ctx.content_rect();
        let form: Vec<egui::Rect> =
            ids(&self.h).iter().filter(|id| id.starts_with("workspace.new-actor")).map(|id| rect_of(&self.h, id).expand(12.0)).collect();
        let beside = loop {
            let spot = window.min + window.size() * vec2(self.n.under(100) as f32, self.n.under(100) as f32) / 100.0;
            if !form.iter().any(|r| r.contains(spot)) {
                break spot;
            }
        };
        self.does(format!("person: clicks beside the form at {beside:?}"));
        click(&mut self.h, beside);
        let list = self.form().list.take();
        self.met(if list.is_some() { "the list closed by a click beside" } else { "a click beside" });
    }

    fn cancels(&mut self, how: &'static str, act: impl FnOnce(&mut Window)) {
        self.does(format!("person: {how}"));
        let labels = self.labels();
        act(&mut self.h);
        back_on_the_canvas(&self.h, how);
        assert_eq!(self.labels(), labels, "undo and redo are as they were");
        self.form = None;
        self.met(how);
    }

    fn creates(&mut self, how: &'static str, act: impl FnOnce(&mut Window)) {
        self.does(format!("person: {how}"));
        let (labels, form) = (self.labels(), self.form().clone());
        act(&mut self.h);
        let refused = match &form.package {
            _ if self.held.is_some() => "not made, the project is busy",
            Package::Gone { .. } => {
                self.keyboard_on(PACKAGE);
                "not made, no package"
            }
            Package::Chosen { id, .. } => match self.now.why_not(id, form.name.text()) {
                Some((what, _)) => {
                    self.form().refused = Some([id.clone(), form.name.text().to_string()]);
                    self.keyboard_on(NAME);
                    what
                }
                None => {
                    self.made(&form, id);
                    return self.met(how);
                }
            },
        };
        assert_eq!(self.labels(), labels, "undo and redo are as they were");
        self.met(refused);
    }

    fn made(&mut self, form: &Form, package: &str) {
        back_on_the_canvas(&self.h, "an actor is made");
        self.form = None;
        let was = std::mem::replace(&mut self.now, Model::read(&mut self.h));
        let new: Vec<&String> = self.now.plain.actors.keys().filter(|id| !was.plain.actors.contains_key(*id)).collect();
        let [id] = new[..] else { panic!("one actor, not {new:?}") };
        let on = (form.diagram.clone(), id.clone());
        let figure = self.now.plain.figures.get(&on).expect("its figure on the diagram clicked").clone();
        let [x, y, width, height] = figure.at;
        let middle = [x + width / 2.0, y + height / 2.0];
        let off = [middle[0] - form.clicked[0], middle[1] - form.clicked[1]];
        assert!(off.iter().all(|off| off.abs() < 0.6), "in the middle of the click: {middle:?} for {:?}", form.clicked);
        assert_eq!(self.now.objects, was.objects + 2, "the actor, its figure and no other object");
        let mut wanted = was.plain;
        wanted.actors.insert(id.clone(), Actor { name: form.name.text().into(), package: package.into(), says: String::new() });
        wanted.figures.insert(on, figure);
        assert_eq!(self.now.plain, wanted, "one actor with one figure and nothing else");
        assert_eq!(selected(&self.h), [id.as_str()], "it is selected");
        key(&mut self.h, Key::Z, Modifiers::COMMAND);
        assert!(rows_now(&self.h) == was.rows, "one undo gives back exactly what was there");
        if self.n.under(3) == 0 {
            self.future = vec![std::mem::replace(&mut self.now, Model::read(&mut self.h)).rows];
            return self.met("undone");
        }
        key(&mut self.h, Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
        self.past.push(was.rows);
        self.future.clear();
        self.seen.push(self.now.clone());
    }

    fn in_the_list(&mut self) {
        let List { typed: there, reached } = self.form().list.clone().unwrap();
        let on = reached.as_ref().and_then(|id| self.now.path(id)).cloned();
        let out_of_sight = on.is_some() && !rows(&self.h).iter().any(|(_, path)| Some(path) == on.as_ref());
        match self.n.under(24) {
            0..12 if out_of_sight => self.enters(on, "picked by key, out of sight"),
            0..5 => {
                let (_, path) = self.n.one(&self.now.packages).unwrap();
                let words: Vec<&str> = path.split(' ').collect();
                let word: String = self.n.one(&words).unwrap().chars().take(4).collect();
                let text = match self.n.under(6) {
                    0 => "zz".into(),
                    _ if there.is_empty() => word.to_lowercase(),
                    _ => format!(" {word}"),
                };
                self.narrows("narrowed by typing", |h| typed(h, &text), |filter| filter.push_str(&text));
            }
            5 => {
                let (_, path) = self.n.one(&self.now.packages).unwrap().clone();
                let paste = |h: &mut Window| {
                    h.event(Event::Paste(path.clone()));
                    h.run();
                };
                self.narrows("narrowed by a pasted path", paste, |filter| filter.push_str(&path));
            }
            6 | 7 if !there.is_empty() => self.narrows("widened", |h| tap(h, Key::Backspace), |filter| _ = filter.pop()),
            8..12 => self.walks_the_list(Key::ArrowDown),
            12 | 13 => self.walks_the_list(Key::ArrowUp),
            14..16 => self.scrolls(),
            16..19 => {
                let Some((row, path)) = self.n.one(&rows(&self.h)).cloned() else { return };
                self.does(format!("person: presses {path}"));
                press(&mut self.h, &row);
                let (id, _) = self.now.packages.iter().find(|(_, of)| *of == path).unwrap().clone();
                self.picks("picked by mouse", id);
            }
            19..22 => self.enters(on, "picked by key"),
            22 => {
                self.does("person: Escape in the list");
                tap(&mut self.h, Key::Escape);
                self.form().list = None;
                self.met("the list closed by Escape");
            }
            23 => self.clicks_beside(),
            _ => {}
        }
    }

    fn enters(&mut self, on: Option<String>, how: &'static str) {
        self.does(format!("person: Enter in the list, on {on:?}"));
        tap(&mut self.h, Key::Enter);
        match self.form().list.as_mut().unwrap().reached.take() {
            Some(id) => self.picks(how, id),
            None => self.met("Enter on no row"),
        }
    }

    fn narrows(&mut self, what: &'static str, act: impl FnOnce(&mut Window), edit: impl FnOnce(&mut String)) {
        let mut filter = self.form().list.take().unwrap().typed;
        edit(&mut filter);
        self.does(format!("person: {what}, to {filter:?}"));
        act(&mut self.h);
        let first = self.now.narrowed(&filter).first().map(|(id, _)| id.clone());
        self.met(if first.is_some() { what } else { "no package matches" });
        self.form().list = Some(List { reached: first.filter(|_| !filter.is_empty()), typed: filter });
    }

    fn walks_the_list(&mut self, by: Key) {
        self.does(format!("person: {by:?} in the list"));
        tap(&mut self.h, by);
        let List { typed, reached } = self.form().list.clone().unwrap();
        let left = self.now.narrowed(&typed);
        let from = reached.and_then(|row| left.iter().position(|(id, _)| *id == row));
        let to = from.map_or(0, |from| if by == Key::ArrowDown { from + 1 } else { from.saturating_sub(1) }).min(left.len().saturating_sub(1));
        let Some((id, path)) = left.get(to).map(|row| (*row).clone()) else { return };
        assert!(rows(&self.h).iter().any(|(_, said)| *said == path), "{path} is in sight");
        self.form().list = Some(List { typed, reached: Some(id) });
        self.met(if by == Key::ArrowDown { "down the list" } else { "up the list" });
    }

    fn scrolls(&mut self) {
        if self.form().list.as_ref().unwrap().reached.is_none() {
            self.walks_the_list(Key::ArrowDown);
            self.agrees();
        }
        let was = rows(&self.h);
        let Some(over) = was.iter().map(|(id, _)| rect_of(&self.h, id)).reduce(egui::Rect::union) else { return };
        let by = if self.n.under(3) > 0 { -150.0 } else { 150.0 };
        self.does(format!("person: the wheel by {by} over the list"));
        let under = (self.h.state().canvas.pan, self.h.state().canvas.zoom);
        wheel_at(&mut self.h, over.center(), vec2(0.0, by));
        rest(&mut self.h);
        assert_eq!((self.h.state().canvas.pan, self.h.state().canvas.zoom), under, "the canvas stays");
        if rows(&self.h) != was {
            self.met("scrolled");
        }
    }

    fn picks(&mut self, how: &'static str, id: String) {
        let path = self.now.path(&id).unwrap().clone();
        let free = self.now.free_name(&id);
        let form = self.form();
        form.list = None;
        if let Name::Suggested { name, .. } = &mut form.name {
            *name = free;
        }
        form.package = Package::Chosen { id, path };
        self.met(how);
    }

    fn called(&self, id: &str) -> String {
        let st = doc(&self.h);
        self.now.path(id).cloned().unwrap_or_else(|| archforge_core::name_of(st, at(st, id)))
    }

    fn says_no(&self) -> bool {
        said(&self.h, NAME_REFUSED).is_some()
    }

    fn agent(&mut self) {
        let plain = self.now.plain.clone();
        let packages: Vec<String> = self.now.packages.iter().map(|(id, _)| id.clone()).collect();
        let actors: Vec<String> = plain.actors.keys().cloned().collect();
        let diagrams: Vec<String> = plain.diagrams.keys().cloned().collect();
        let st = doc(&self.h);
        let classes: Vec<String> =
            st.alive().filter(|o| st.class_of(*o).unwrap() == archforge_uml::CLASS).map(|o| st.uuid(o).unwrap().to_string()).collect();
        let (chosen, typed) = match &self.form {
            Some(Form { package: Package::Chosen { id, .. }, name, .. }) => (Some(id.clone()), Some(name.text().to_uppercase())),
            _ => (None, None),
        };
        let in_the_way = plain.actors.iter().find(|(_, a)| Some(&a.package) == chosen.as_ref() && Some(a.name.to_uppercase()) == typed);
        let respelled = in_the_way.filter(|_| self.says_no()).map(|(id, a)| json!({ "actor": id, "name": in_other_letters(&a.name) }));
        let actor = in_the_way.map(|(id, _)| id).filter(|_| self.n.under(2) == 0).or_else(|| self.n.one(&actors)).cloned().unwrap_or_default();
        let any = self.n.one(&packages).unwrap().clone();
        let package = chosen.filter(|_| self.n.under(2) == 0).unwrap_or_else(|| any.clone());
        let class = self.n.one(&classes).cloned().unwrap_or_default();
        let name = typed.filter(|_| self.n.under(3) == 0).unwrap_or_else(|| self.n.one(&ACTORS).unwrap().to_string());
        let folder = self.n.one(&PACKAGES).unwrap();
        let (what, command, params) = match self.n.under(46) {
            0..12 if let Some(respelled) = respelled => ("respells the actor in the way", "uml.actor.rename", respelled),
            0..9 => ("adds an actor", "uml.actor.add", json!({ "package": package, "name": name })),
            9..12 => ("renames an actor", "uml.actor.rename", json!({ "actor": actor, "name": name })),
            12..15 => ("moves an actor", "uml.actor.move", json!({ "actor": actor, "package": package })),
            15..18 => ("removes an actor", "element.remove", json!({ "ids": [actor] })),
            18 | 19 if packages.len() < 18 => ("adds a package", "uml.package.add", json!({ "parent": package, "name": folder })),
            20..23 => ("renames a package", "uml.package.rename", json!({ "package": package, "name": folder })),
            23 | 24 => ("moves a package", "uml.package.move", json!({ "package": package, "to": any })),
            25..28 => ("removes a package", "element.remove", json!({ "ids": [package] })),
            28 | 29 => {
                let of = if self.n.under(2) == 0 && !classes.is_empty() { class } else { package };
                ("adds a diagram", "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": of, "name": name }))
            }
            30 => ("renames a diagram", "diagram.rename", json!({ "diagram": self.n.one(&diagrams).cloned().unwrap_or_default(), "name": folder })),
            31 => ("removes a diagram", "diagram.remove", json!({ "diagram": self.n.one(&diagrams).cloned().unwrap_or_default() })),
            32 => ("removes a class", "element.remove", json!({ "ids": [class] })),
            33 => ("moves a class", "uml.class.move", json!({ "class": class, "package": package })),
            34 | 35 => {
                self.opens_a_diagram("agent");
                return self.agrees();
            }
            36..41 if !self.past.is_empty() => ("undoes", "edit.undo", json!({})),
            41..46 if !self.future.is_empty() => ("redoes", "edit.redo", json!({})),
            _ => return,
        };
        let mut said = params.to_string();
        for id in packages.iter().chain(&actors).chain(&diagrams).chain(&classes) {
            said = said.replace(id, &self.called(id));
        }
        self.does(format!("agent: {command} {said}"));
        let refused = self.says_no();
        let answer = archforge_ui_egui::control::answer(self.h.state_mut(), "engine.execute", &json!({ "command": command, "params": params }));
        self.h.run();
        if let Err(why) = answer {
            assert!(!command.starts_with("edit."), "{why}");
            self.met("the agent is refused");
            return self.agrees();
        }
        let was = std::mem::replace(&mut self.now, Model::read(&mut self.h)).rows;
        if self.now.rows == was {
            return self.agrees();
        }
        match command {
            "edit.undo" => {
                assert!(self.past.pop().as_ref() == Some(&self.now.rows), "undo gives back what was there");
                self.future.push(was);
            }
            "edit.redo" => {
                assert!(self.future.pop().as_ref() == Some(&self.now.rows), "redo gives back what was there");
                self.past.push(was);
            }
            _ => {
                self.past.push(was);
                self.future.clear();
                self.seen.push(self.now.clone());
            }
        }
        self.met(what);
        if self.follow() && command.starts_with("edit.") {
            self.met("undone or redone under the form");
        }
        if refused && !self.says_no() && matches!(self.form, Some(Form { package: Package::Chosen { .. }, .. })) {
            self.met("the refused name is free again");
        }
        self.agrees();
    }

    fn begins_a_switch(&mut self) {
        let way = *self.n.one(&["another branch", "a restore"]).unwrap();
        self.does(format!("person: {way} begins"));
        if way == "a restore" {
            self.h.state_mut().restore_version("c1", "2026-11-06T15:05:00Z").unwrap();
            self.h.run_steps(3);
        } else {
            begin_hold(&mut self.h, "a switch refused");
        }
        self.held = Some(way);
        self.the_keyboard_stays_in_the_form();
        self.agrees();
    }

    fn ends_the_switch(&mut self, way: &'static str) {
        self.held = None;
        if self.n.under(4) == 0 {
            self.does(format!("{way} is refused"));
            end_hold(&mut self.h, &self.host, if way == "a restore" { "a version not read" } else { "a switch refused" });
            self.met("a switch refused");
        } else {
            let lacks_what_the_form_stands_on = |there: &&Model| {
                let Some(Form { diagram, package, .. }) = &self.form else { return false };
                let gone = matches!(package, Package::Chosen { id, .. } if there.path(id).is_none());
                gone || !there.plain.diagrams.contains_key(diagram)
            };
            let without: Vec<&Model> = self.seen.iter().filter(lacks_what_the_form_stands_on).collect();
            let from = if without.is_empty() || self.n.under(2) == 0 { self.seen.iter().collect() } else { without };
            let there = self.n.one(&from).unwrap().rows.clone();
            self.does(format!("{way} takes the model's place"));
            if way == "a restore" {
                restored(&mut self.h, &self.host, there.clone());
            } else {
                other_branch(&mut self.h, &self.host, there.clone());
            }
            self.now = Model::read(&mut self.h);
            assert!(self.now.rows == there, "the model that was there");
            self.past.clear();
            self.future.clear();
            self.met(way);
            let (open, chosen) = (self.form.is_some(), matches!(self.form, Some(Form { package: Package::Chosen { .. }, .. })));
            self.follow();
            match &self.form {
                None if open => self.met("another model without its diagram"),
                Some(Form { package: Package::Gone { .. }, .. }) if chosen => self.met("another model without its package"),
                _ => {}
            }
        }
        self.the_keyboard_stays_in_the_form();
        self.agrees();
    }

    fn the_keyboard_stays_in_the_form(&mut self) {
        let Some(form) = &self.form else { return };
        let on = keyboard(&self.h);
        let stops = if form.list.is_some() { vec![PACKAGE] } else { vec![NAME, PACKAGE, CREATE, CANCEL] };
        let to = stops.into_iter().find(|stop| on.as_deref() == Some(*stop)).unwrap_or_else(|| panic!("the keyboard is on {on:?}"));
        self.keyboard_on(to);
    }
}

fn walks(first: u64, rounds: u64) -> Met {
    let mut met = Met::new();
    for seed in first..first + rounds {
        let _again = Seed(seed);
        let mut walk = Walk::new(seed);
        walk.met = met;
        for _ in 0..100 {
            match (walk.held, walk.n.under(30)) {
                (Some(way), 0..8) => walk.ends_the_switch(way),
                (Some(way), _) if walk.form.is_none() => walk.ends_the_switch(way),
                (None, 0) if walk.form.is_some() => walk.begins_a_switch(),
                (None, 1..12) => walk.agent(),
                _ => walk.person(),
            }
        }
        met = walk.met;
    }
    met
}

const STEPS: [&str; 78] = [
    "Backspace",
    "Enter on no row",
    "Tab",
    "a blank name",
    "a click beside",
    "a click on a figure",
    "a free name",
    "a letter less",
    "a letter more",
    "a name of its package in other letters",
    "a restore",
    "a switch refused",
    "a very long name",
    "adds a diagram",
    "adds a package",
    "adds an actor",
    "another branch",
    "another diagram opened over it",
    "another model without its diagram",
    "another model without its package",
    "another script",
    "cancelled by Escape",
    "cancelled by a key on Cancel",
    "cancelled by its button",
    "cleared",
    "closed without its diagram",
    "composed",
    "created by Enter",
    "created by a key on Create",
    "created by its button",
    "down the list",
    "moves a class",
    "moves a package",
    "moves an actor",
    "narrowed by a pasted path",
    "narrowed by typing",
    "no package matches",
    "not made, no package",
    "not made, the project is busy",
    "opened on a diagram of a class",
    "opened on a diagram of a nested package",
    "opened on a diagram of a package",
    "over the suggestion",
    "pasted",
    "picked by key",
    "picked by key, out of sight",
    "picked by mouse",
    "redoes",
    "refused, blank",
    "refused, spaces around it",
    "refused, taken",
    "removes a class",
    "removes a diagram",
    "removes a package",
    "removes an actor",
    "renames a diagram",
    "renames a package",
    "renames an actor",
    "respells the actor in the way",
    "scrolled",
    "spaces around it",
    "the agent is refused",
    "the list closed by Escape",
    "the list closed by a click beside",
    "the list opened by key",
    "the list opened by mouse",
    "the package has another path",
    "the package is gone",
    "the refused name is free again",
    "the suggested name",
    "the suggestion is taken meanwhile",
    "the typed name is taken meanwhile",
    "typed",
    "undoes",
    "undone",
    "undone or redone under the form",
    "up the list",
    "widened",
];

#[test]
fn new_actor_beside_an_agent_makes_what_it_says() {
    let met = walks(763, 12);
    let never: Vec<&str> = STEPS.into_iter().filter(|step| !met.contains_key(step)).collect();
    assert!(never.is_empty(), "never taken: {never:?} of {met:?}");
}

#[test]
#[ignore = "a long run"]
fn long_run_new_actor_beside_an_agent() {
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let met = walks(given("LONG_SEED").unwrap_or(763), given("LONG_ROUNDS").unwrap_or(500));
    println!("{met:?}");
}
