use std::collections::BTreeMap;
use std::sync::Arc;

use super::actor_figures::{Window, selected, wheel_at};
use super::actor_properties::{begin_hold, end_hold, other_branch};
use super::actors::agent;
use super::actors_at_random::{self, Actor, Figure, Plain};
use super::beside_an_agent::{Did, Numbers, Seed};
use super::new_actor::{closed, restored, rows_under, value};
use super::new_diagram::keyboard;
use super::new_use_case_subject::SUBJECT;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, at, doc, library, run, tap, typed};
use super::*;
use super::{new_actor, new_system, new_use_case};
use archforge_mof::Uuid;
use archforge_mof::rows::Rows;
use archforge_ui_egui::testing::said;
use archforge_uml::USE_CASE_DIAGRAM;
use egui::{Event, ImeEvent, Key, Modifiers, vec2};
use serde_json::{Value as Json, json};
use uml_system::System;

const LONGEST: usize = 128;
const PACKAGES: [&str; 5] = ["Services", "Rooms", "Shop", "Archive", "Annex"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Name,
    Owner,
    Create,
    Cancel,
    Subject,
}

use Stop::{Cancel, Create, Name as NameField, Owner as OwnerField, Subject as SubjectField};

struct Kind {
    plain: actors_at_random::Kind,
    tool: &'static str,
    form: &'static str,
    ids: [&'static str; 4],
    name_refused: &'static str,
    owner_refused: &'static str,
    held: &'static str,
    owner: &'static str,
    choose: &'static str,
    another: &'static str,
    no_diagram: &'static str,
    numbered: &'static str,
    names: [&'static str; 6],
    taken: fn(&str) -> String,
    system: Option<System>,
}

impl Kind {
    fn id(&self, stop: Stop) -> &'static str {
        self.ids.get(stop as usize).copied().unwrap_or(SUBJECT)
    }

    fn stops(&self) -> Vec<Stop> {
        let subject = self.of_goals().then_some(SubjectField);
        [NameField, OwnerField].into_iter().chain(subject).chain([Create, Cancel]).collect()
    }

    fn of_goals(&self) -> bool {
        self.owner == "Owner"
    }
}

static ACTOR: Kind = Kind {
    plain: actors_at_random::ACTOR,
    tool: new_actor::TOOL,
    form: "workspace.new-actor",
    ids: [new_actor::NAME, new_actor::PACKAGE, new_actor::CREATE, new_actor::CANCEL],
    name_refused: new_actor::NAME_REFUSED,
    owner_refused: new_actor::PACKAGE_REFUSED,
    held: new_actor::HELD,
    owner: "Package",
    choose: "Choose a package",
    another: "Choose another package.",
    no_diagram: "The diagram was removed, so no actor was made.",
    numbered: "Actor",
    names: ["Actor 1", "actor 2", "Actor 3", "Member", "Guest", "会員"],
    taken: new_actor::taken,
    system: None,
};

static USE_CASE: Kind = Kind {
    plain: actors_at_random::USE_CASE,
    tool: new_use_case::TOOL,
    form: "workspace.new-use-case",
    ids: [new_use_case::NAME, new_use_case::OWNER, new_use_case::CREATE, new_use_case::CANCEL],
    name_refused: new_use_case::NAME_REFUSED,
    owner_refused: new_use_case::OWNER_REFUSED,
    held: new_use_case::HELD,
    owner: "Owner",
    choose: "Choose an owner",
    another: "Choose another owner.",
    no_diagram: "The diagram was removed, so no use case was made.",
    numbered: "Use case",
    names: ["Use case 1", "use case 2", "Use case 3", "Return a book", "Renew a card", "貸出"],
    taken: new_use_case::taken,
    system: None,
};

static CLASS: Kind = Kind {
    plain: actors_at_random::CLASS,
    tool: new_system::TOOL,
    form: "workspace.new-class",
    ids: ["workspace.new-class.name", "workspace.new-class.package", "workspace.new-class.create", "workspace.new-class.cancel"],
    name_refused: "workspace.new-class.name.refused",
    owner_refused: "workspace.new-class.package.refused",
    held: "workspace.new-class.held",
    owner: "Package",
    choose: "Choose a package",
    another: "Choose another package.",
    no_diagram: "The diagram was removed, so no class was made.",
    numbered: "Class",
    names: ["Class 1", "class 2", "Class 3", "Kiosk", "Catalogue", "会員"],
    taken: |name| format!("There is a class named {name} already. Choose Existing system to place it."),
    system: Some(System::NewClass),
};

static COMPONENT: Kind = Kind {
    plain: actors_at_random::COMPONENT,
    tool: new_system::TOOL,
    form: "workspace.new-component",
    ids: ["workspace.new-component.name", "workspace.new-component.package", "workspace.new-component.create", "workspace.new-component.cancel"],
    name_refused: "workspace.new-component.name.refused",
    owner_refused: "workspace.new-component.package.refused",
    held: "workspace.new-component.held",
    owner: "Package",
    choose: "Choose a package",
    another: "Choose another package.",
    no_diagram: "The diagram was removed, so no component was made.",
    numbered: "Component",
    names: ["Component 1", "component 2", "Component 3", "Kiosk", "Desk", "会員"],
    taken: |name| format!("There is a component named {name} already. Choose Existing system to place it."),
    system: Some(System::NewComponent),
};

type Holder = (String, String, fn(&str) -> String);

fn holders(h: &Window) -> Vec<Holder> {
    let st = doc(h);
    let why = |class| -> Option<fn(&str) -> String> {
        Some(match class {
            archforge_uml::CLASS => CLASS.taken,
            archforge_uml::COMPONENT => COMPONENT.taken,
            archforge_uml::INTERFACE => |name| format!("There is an interface named {name} already."),
            archforge_uml::ASSOCIATION_CLASS => |name| format!("There is an association class named {name} already."),
            _ => return None,
        })
    };
    let holder = |o| {
        let (package, _) = st.container(o).unwrap()?;
        Some((st.uuid(package).unwrap().to_string(), archforge_core::name_of(st, o), why(st.class_of(o).unwrap())?))
    };
    st.alive().filter_map(holder).collect()
}

fn kind_word(class: archforge_mof::ClassId) -> Option<&'static str> {
    Some(match class {
        archforge_uml::PACKAGE => "Package",
        archforge_uml::CLASS => "Class",
        archforge_uml::ASSOCIATION_CLASS => "Association class",
        archforge_uml::INTERFACE => "Interface",
        archforge_uml::USE_CASE => "Use case",
        _ => return None,
    })
}

fn owners(st: &archforge_mof::Store) -> Vec<(String, String)> {
    let steps = |o| {
        let holders = std::iter::successors(Some(o), |o| st.container(*o).unwrap().map(|(holder, _)| holder));
        let mut steps: Vec<(String, &str)> =
            holders.map_while(|o| Some((archforge_core::name_of(st, o), kind_word(st.class_of(o).unwrap())?))).collect();
        steps.reverse();
        steps
    };
    let all: Vec<_> = archforge_uml::use_cases::possible_owners(st).into_iter().map(|o| (st.uuid(o).unwrap().to_string(), steps(o))).collect();
    let reads = |path: &[(String, &str)]| path.iter().map(|(name, _)| name.to_lowercase()).collect::<Vec<_>>();
    let said = all.iter().map(|(id, path)| {
        let kind = path.last().unwrap().1;
        let alike: Vec<_> = all.iter().filter(|(_, other)| reads(other) == reads(path) && other.last().unwrap().1 == kind).collect();
        let told = path.iter().enumerate().map(|(i, (name, word))| {
            let differs = alike.iter().any(|(_, other)| other[i].1 != *word);
            if differs { format!("{name} ({word})") } else { name.clone() }
        });
        (id.clone(), format!("{} · {kind}", told.collect::<Vec<_>>().join(" › ")))
    });
    said.collect()
}

#[derive(Clone)]
struct Model {
    kind: &'static Kind,
    plain: Plain,
    packages: Vec<String>,
    owners: Vec<(String, String)>,
    holders: Vec<Holder>,
    rows: Arc<Rows>,
    objects: usize,
}

impl Model {
    fn read(h: &mut Window, kind: &'static Kind) -> Model {
        let listed = agent(h, "uml.package.list", json!({}));
        let path = |p: &Json| p["path"].as_array().unwrap().iter().chain([&p["name"]]).map(|n| n.as_str().unwrap()).collect::<Vec<_>>().join(" › ");
        let listed: Vec<(String, String)> =
            listed["packages"].as_array().unwrap().iter().map(|p| (p["id"].as_str().unwrap().to_string(), path(p))).collect();
        let packages = listed.iter().map(|(id, _)| id.clone()).collect();
        let owners = if kind.of_goals() { owners(doc(h)) } else { listed };
        let plain = Plain::of(h, kind.plain);
        let holders = match kind.system {
            Some(_) => holders(h),
            None => plain.actors.values().map(|a| (a.package.clone(), a.name.clone(), kind.taken)).collect(),
        };
        Model { kind, plain, packages, owners, holders, rows: rows_now(h), objects: doc(h).alive().count() }
    }

    fn said(&self, owner: &str) -> Option<&String> {
        self.owners.iter().find(|(id, _)| id == owner).map(|(_, said)| said)
    }

    fn free_name(&self, owner: &str) -> String {
        (1..).map(|n| format!("{} {n}", self.kind.numbered)).find(|name| self.taken(owner, name).is_none()).unwrap()
    }

    fn taken(&self, owner: &str, name: &str) -> Option<String> {
        let has_it = |(package, called, _): &&Holder| package == owner && called.to_lowercase() == name.to_lowercase();
        self.holders.iter().find(has_it).map(|(_, called, why)| why(called))
    }

    fn why_not(&self, owner: &str, name: &str) -> Option<(&'static str, String)> {
        if name.trim().is_empty() {
            return Some(("refused, blank", "A name can't be empty.".into()));
        }
        if name.trim() != name {
            return Some(("refused, spaces around it", "It can't start or end with a space.".into()));
        }
        self.taken(owner, name).map(|why| ("refused, taken", why))
    }

    fn narrowed(&self, by: &str) -> Vec<&(String, String)> {
        let words: Vec<String> = by.to_lowercase().replace(['›', '·'], " ").split_whitespace().map(str::to_string).collect();
        self.owners.iter().filter(|(_, said)| words.iter().all(|word| said.to_lowercase().contains(word))).collect()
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
enum Owner {
    Chosen { id: String, said: String },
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
    owner: Owner,
    refused: Option<[String; 2]>,
    list: Option<List>,
    keyboard: Stop,
}

type Met = BTreeMap<&'static str, u32>;

fn in_other_letters(name: &str) -> String {
    let upper = name.to_uppercase();
    if upper == name { name.to_lowercase() } else { upper }
}

struct Walk {
    k: &'static Kind,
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
    fn new(k: &'static Kind, seed: u64) -> Walk {
        let mut n = Numbers(seed);
        let size = if n.under(2) == 0 { vec2(800.0, 500.0) } else { SIZE };
        let (mut h, made) = library(ThemeKind::Light, size);
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        for of in ["Drawer", "Rooms", "Services"] {
            let d = run(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": made[of], "name": of }));
            archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d).unwrap());
        }
        let seen = vec![Model::read(&mut h, k)];
        for area in ["Services", "Area 1", "Area 2", "Area 3", "Area 4", "Area 5", "Area 6", "Area 7", "Area 8"] {
            run(&mut h, "uml.package.add", json!({ "name": area, "parent": made["Shop"] }));
        }
        for called in [k.names[0], k.names[3]] {
            agent(&mut h, &format!("uml.{}.add", k.plain.word), json!({ k.plain.owner: made["Services"], "name": called }));
        }
        if k.of_goals() {
            let package = run(&mut h, "uml.package.add", json!({ "parent": made["Shop"], "name": "Annex" }));
            run(&mut h, "uml.class.add", json!({ "package": package, "name": "Rooms" }));
            let class = run(&mut h, "uml.class.add", json!({ "package": made["Shop"], "name": "Annex" }));
            run(&mut h, "uml.nested.add", json!({ "owner": class, "name": "Rooms" }));
        }
        if let Some(system) = k.system {
            uml_of_mut(h.state_mut()).system = system;
        }
        let host = Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        h.run();
        let (now, did) = (Model::read(&mut h, k), Did(Vec::new()));
        Walk { k, h, host, n, now, past: Vec::new(), future: Vec::new(), seen, held: None, form: None, did, met: Met::new(), fresh: 0 }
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

    fn is_open(&self) -> bool {
        ids(&self.h).iter().any(|id| id == self.k.id(NameField))
    }

    fn rows(&self) -> Vec<(String, String)> {
        rows_under(&self.h, self.k.id(OwnerField))
    }

    fn agrees(&self) {
        assert!(rows_now(&self.h) == self.now.rows, "the model is as it was");
        assert_eq!(doc(&self.h).alive().count(), self.now.objects, "no object more or fewer");
        let k = self.k;
        let Some(form) = &self.form else { return assert!(!self.is_open(), "the form is closed") };
        assert!(self.is_open(), "the form is open");
        assert_eq!(value(&self.h, k.id(NameField)), form.name.text(), "the name, {:?}", form.name);
        let says = |id| said(&self.h, id).map(|(said, ..)| said);
        let refused =
            form.refused.as_ref().filter(|[owner, name]| matches!(&form.owner, Owner::Chosen { id, .. } if id == owner) && form.name.text() == name);
        let why = refused.and_then(|[owner, name]| self.now.why_not(owner, name)).map(|(_, why)| why);
        assert_eq!(says(k.name_refused), why, "what is wrong with the name");
        let (shown, gone) = match &form.owner {
            Owner::Chosen { said, .. } => (said.as_str(), None),
            Owner::Gone { path } => (k.choose, Some(format!("{path} was removed. {}", k.another))),
        };
        let field = says(k.id(OwnerField)).unwrap();
        assert_eq!((field, says(k.owner_refused)), (format!("{}: {shown}", k.owner), gone), "the owner, {:?}", form.owner);
        let busy = self.held.is_some();
        let why_off = busy.then(|| "The project is busy".to_string());
        assert_eq!((says(k.held), said(&self.h, k.id(Create)).unwrap().1), (why_off, busy), "whether the project is busy");
        assert_eq!(keyboard(&self.h).as_deref(), Some(k.id(form.keyboard)), "where the keyboard is");
        let line = form.list.as_ref().map(|list| if list.typed.is_empty() { "Type to filter".into() } else { format!("Filter: {}", list.typed) });
        assert_eq!(says(&format!("{}.filter", k.id(OwnerField))), line, "the list's line");
        let offered = form.list.as_ref().map_or(Vec::new(), |list| self.now.narrowed(&list.typed));
        let drawn = self.rows();
        for (id, said) in &drawn {
            let n: usize = id.rsplit('.').next().unwrap().parse().unwrap();
            assert_eq!(offered.get(n).map(|(_, said)| said), Some(said), "row {n} of {offered:?}");
        }
        assert!(drawn.len() == offered.len() || drawn.len() > 3, "{drawn:?} of {offered:?}");
    }

    fn follow(&mut self) -> bool {
        let Some(form) = &mut self.form else { return false };
        if !self.now.plain.diagrams.contains_key(&form.diagram) {
            self.form = None;
            closed(&self.h, self.k.id(NameField), "its diagram is gone");
            read_out(&self.h, self.k.no_diagram, "workspace.canvas.notice");
            self.met("closed without its diagram");
            return true;
        }
        let mut what = Vec::new();
        if let Owner::Chosen { id, said } = &mut form.owner {
            match self.now.said(id) {
                Some(now) => {
                    if now != said {
                        what.push("the owner has another path");
                    }
                    said.clone_from(now);
                    let taken = self.now.taken(id, form.name.text()).is_some();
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
                    what.push("the owner is gone");
                    let (path, kind) = said.rsplit_once(" · ").unwrap_or((said, "Package"));
                    if kind != "Package" {
                        what.push("a classifier chosen is gone");
                    }
                    form.owner = Owner::Gone { path: path.to_string() };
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
        a_while_later(&mut self.h);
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
        press(&mut self.h, self.k.tool);
        let canvas = rect_of(&self.h, "workspace.canvas");
        let spot = canvas.center() + canvas.size() * vec2(self.n.under(60) as f32 - 30.0, self.n.under(40) as f32 - 20.0) / 100.0;
        let from = (spot - canvas.min - self.h.state().canvas.pan) / zoom;
        let clicked = [from.x, from.y].map(f64::from);
        self.does(format!("person: clicks with the tool at {from:?} of {}", self.called(&diagram)));
        click(&mut self.h, spot);
        let (goals, system) = (self.k.of_goals(), self.k.system.is_some());
        let covers = |figure: &Figure| if goals { figure.covers_in_its_curve(clicked) } else { !system && figure.covers(clicked) };
        let under: Vec<&str> = self.now.plain.on(&diagram).filter(|(_, figure)| covers(figure)).map(|(actor, _)| actor.as_str()).collect();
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
        let said = self.now.said(&id).unwrap().clone();
        self.met(match said.matches(" › ").count() {
            _ if self.now.plain.diagrams[&diagram] != id => "opened on a diagram of a class",
            0 | 1 => "opened on a diagram of a package",
            _ => "opened on a diagram of a nested package",
        });
        self.form = Some(Form {
            diagram,
            clicked,
            name: Name::Suggested { name: self.now.free_name(&id), selected: true },
            owner: Owner::Chosen { id, said },
            refused: None,
            list: None,
            keyboard: NameField,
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
            Create => 4,
            Cancel => 1,
            _ => 0,
        };
        if self.n.under(5) < eager {
            return self.key_on_a_control(Key::Enter);
        }
        let k = self.k;
        match self.n.under(27) {
            0..9 => self.gives_a_name(),
            9..12 => self.opens_the_list("the list opened by mouse", |h| press(h, k.id(OwnerField))),
            12..15 => (0..=self.n.under(3)).for_each(|_| {
                self.tabs(Modifiers::NONE);
                self.agrees();
            }),
            15 => self.tabs(Modifiers::SHIFT),
            16..19 => self.key_on_a_control(Key::Enter),
            19 => self.key_on_a_control(Key::Space),
            20 => self.clicks_beside(),
            21 => self.cancels("cancelled by Escape", |h| tap(h, Key::Escape)),
            22 => self.cancels("cancelled by its button", |h| press(h, k.id(Cancel))),
            _ => self.creates("created by its button", |h| press(h, k.id(Create))),
        }
    }

    fn key_on_a_control(&mut self, key: Key) {
        match (self.form().keyboard, key) {
            (NameField, Key::Enter) => self.creates("created by Enter", |h| tap(h, Key::Enter)),
            (NameField, _) => self.gives_a_name(),
            (OwnerField, _) => self.opens_the_list("the list opened by key", |h| tap(h, key)),
            (SubjectField, _) => self.tabs(Modifiers::NONE),
            (Create, _) => self.creates("created by a key on Create", |h| tap(h, key)),
            _ => self.cancels("cancelled by a key on Cancel", |h| tap(h, key)),
        }
    }

    fn tabs(&mut self, modifiers: Modifiers) {
        self.does(format!("person: Tab, {modifiers:?}"));
        let stops: Vec<Stop> = self.k.stops().into_iter().filter(|stop| *stop != Create || self.held.is_none()).collect();
        let from = stops.iter().position(|stop| *stop == self.form().keyboard).unwrap();
        let by = if modifiers.shift { stops.len() - 1 } else { 1 };
        key(&mut self.h, Key::Tab, modifiers);
        self.keyboard_on(stops[(from + by) % stops.len()]);
        self.met("Tab");
    }

    fn keyboard_on(&mut self, to: Stop) {
        let form = self.form();
        if form.keyboard != to
            && let Name::Suggested { selected, .. } = &mut form.name
        {
            *selected = false;
        }
        form.keyboard = to;
    }

    fn gives_a_name(&mut self) {
        if self.form().keyboard != NameField {
            press(&mut self.h, self.k.id(NameField));
            self.keyboard_on(NameField);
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
            7..10 => ("a name of its owner in other letters", self.a_name_there().unwrap_or(self.k.names[4].into())),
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
        let Owner::Chosen { id, .. } = &self.form.as_ref()?.owner else { return None };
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
        self.keyboard_on(OwnerField);
        self.form().list = Some(List::default());
        self.met(how);
    }

    fn clicks_beside(&mut self) {
        let window = self.h.ctx.content_rect();
        let form: Vec<egui::Rect> =
            ids(&self.h).iter().filter(|id| id.starts_with(self.k.form)).map(|id| rect_of(&self.h, id).expand(12.0)).collect();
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
        closed(&self.h, self.k.id(NameField), how);
        assert_eq!(self.labels(), labels, "undo and redo are as they were");
        self.form = None;
        self.met(how);
    }

    fn creates(&mut self, how: &'static str, act: impl FnOnce(&mut Window)) {
        self.does(format!("person: {how}"));
        let (labels, form) = (self.labels(), self.form().clone());
        act(&mut self.h);
        let refused = match &form.owner {
            _ if self.held.is_some() => "not made, the project is busy",
            Owner::Gone { .. } => {
                self.keyboard_on(OwnerField);
                "not made, no owner"
            }
            Owner::Chosen { id, .. } => match self.now.why_not(id, form.name.text()) {
                Some((what, _)) => {
                    self.form().refused = Some([id.clone(), form.name.text().to_string()]);
                    self.keyboard_on(NameField);
                    what
                }
                None => {
                    if !self.now.packages.contains(id) {
                        self.met("made in a classifier");
                    }
                    self.made(&form, id);
                    return self.met(how);
                }
            },
        };
        assert_eq!(self.labels(), labels, "undo and redo are as they were");
        self.met(refused);
    }

    fn made(&mut self, form: &Form, owner: &str) {
        closed(&self.h, self.k.id(NameField), "one is made");
        self.form = None;
        let was = std::mem::replace(&mut self.now, Model::read(&mut self.h, self.k));
        let new: Vec<&String> = self.now.plain.actors.keys().filter(|id| !was.plain.actors.contains_key(*id)).collect();
        let [id] = new[..] else { panic!("one element, not {new:?}") };
        let on = (form.diagram.clone(), id.clone());
        let figure = self.now.plain.figures.get(&on).expect("its figure on the diagram clicked").clone();
        let [x, y, width, height] = figure.at;
        let middle = [x + width / 2.0, y + height / 2.0];
        let off = [middle[0] - form.clicked[0], middle[1] - form.clicked[1]];
        assert!(off.iter().all(|off| off.abs() < 0.6), "in the middle of the click: {middle:?} for {:?}", form.clicked);
        assert_eq!(self.now.objects, was.objects + 2, "the element, its figure and no other object");
        let mut wanted = was.plain;
        wanted.actors.insert(id.clone(), Actor { name: form.name.text().into(), package: owner.into(), says: String::new() });
        wanted.figures.insert(on, figure);
        assert_eq!(self.now.plain, wanted, "one element with one figure and nothing else");
        assert_eq!(selected(&self.h), [id.as_str()], "it is selected");
        key(&mut self.h, Key::Z, Modifiers::COMMAND);
        assert!(rows_now(&self.h) == was.rows, "one undo gives back exactly what was there");
        if self.n.under(3) == 0 {
            self.future = vec![std::mem::replace(&mut self.now, Model::read(&mut self.h, self.k)).rows];
            return self.met("undone");
        }
        key(&mut self.h, Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
        self.past.push(was.rows);
        self.future.clear();
        self.seen.push(self.now.clone());
    }

    fn in_the_list(&mut self) {
        let List { typed: there, reached } = self.form().list.clone().unwrap();
        let on = reached.as_ref().and_then(|id| self.now.said(id)).cloned();
        let out_of_sight = on.is_some() && !self.rows().iter().any(|(_, said)| Some(said) == on.as_ref());
        match self.n.under(24) {
            0..12 if out_of_sight => self.enters(on, "picked by key, out of sight"),
            0..5 => {
                let (_, path) = self.n.one(&self.now.owners).unwrap();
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
                let (_, path) = self.n.one(&self.now.owners).unwrap().clone();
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
                let Some((row, path)) = self.n.one(&self.rows()).cloned() else { return };
                self.does(format!("person: presses {path}"));
                press(&mut self.h, &row);
                let (id, _) = self.now.owners.iter().find(|(_, of)| *of == path).unwrap().clone();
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
        self.met(if first.is_some() { what } else { "no owner matches" });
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
        assert!(self.rows().iter().any(|(_, said)| *said == path), "{path} is in sight");
        self.form().list = Some(List { typed, reached: Some(id) });
        self.met(if by == Key::ArrowDown { "down the list" } else { "up the list" });
    }

    fn scrolls(&mut self) {
        if self.form().list.as_ref().unwrap().reached.is_none() {
            self.walks_the_list(Key::ArrowDown);
            self.agrees();
        }
        let was = self.rows();
        let Some(over) = was.iter().map(|(id, _)| rect_of(&self.h, id)).reduce(egui::Rect::union) else { return };
        let by = if self.n.under(3) > 0 { -150.0 } else { 150.0 };
        self.does(format!("person: the wheel by {by} over the list"));
        let under = (self.h.state().canvas.pan, self.h.state().canvas.zoom);
        wheel_at(&mut self.h, over.center(), vec2(0.0, by));
        rest(&mut self.h);
        assert_eq!((self.h.state().canvas.pan, self.h.state().canvas.zoom), under, "the canvas stays");
        if self.rows() != was {
            self.met("scrolled");
        }
    }

    fn picks(&mut self, how: &'static str, id: String) {
        let said = self.now.said(&id).unwrap().clone();
        if said.contains('(') {
            self.met("one of two of one path picked");
        }
        let free = self.now.free_name(&id);
        let form = self.form();
        form.list = None;
        if let Name::Suggested { name, .. } = &mut form.name {
            *name = free;
        }
        form.owner = Owner::Chosen { id, said };
        self.met(how);
    }

    fn called(&self, id: &str) -> String {
        let st = doc(&self.h);
        self.now.said(id).cloned().unwrap_or_else(|| archforge_core::name_of(st, at(st, id)))
    }

    fn says_no(&self) -> bool {
        said(&self.h, self.k.name_refused).is_some()
    }

    fn agent(&mut self) {
        let plain = self.now.plain.clone();
        let packages = self.now.packages.clone();
        let owners: Vec<String> = self.now.owners.iter().map(|(id, _)| id.clone()).collect();
        let actors: Vec<String> = plain.actors.keys().cloned().collect();
        let diagrams: Vec<String> = plain.diagrams.keys().cloned().collect();
        let st = doc(&self.h);
        let classes: Vec<String> =
            st.alive().filter(|o| st.class_of(*o).unwrap() == archforge_uml::CLASS).map(|o| st.uuid(o).unwrap().to_string()).collect();
        let (chosen, typed) = match &self.form {
            Some(Form { owner: Owner::Chosen { id, .. }, name, .. }) => (Some(id.clone()), Some(name.text().to_uppercase())),
            _ => (None, None),
        };
        let in_the_way = plain.actors.iter().find(|(_, a)| Some(&a.package) == chosen.as_ref() && Some(a.name.to_uppercase()) == typed);
        let actors_at_random::Kind { word, key, owner: held_in, .. } = self.k.plain;
        let respelled = in_the_way.filter(|_| self.says_no()).map(|(id, a)| json!({ key: id, "name": in_other_letters(&a.name) }));
        let actor = in_the_way.map(|(id, _)| id).filter(|_| self.n.under(2) == 0).or_else(|| self.n.one(&actors)).cloned().unwrap_or_default();
        let any = self.n.one(&packages).unwrap().clone();
        let chosen = chosen.filter(|_| self.n.under(2) == 0);
        let package = chosen.clone().filter(|id| packages.contains(id)).unwrap_or_else(|| any.clone());
        let class = self.n.one(&classes).cloned().unwrap_or_default();
        let class = chosen.clone().filter(|id| classes.contains(id)).unwrap_or(class);
        let owner = if self.k.of_goals() { chosen.or_else(|| self.n.one(&owners).cloned()).unwrap_or_default() } else { package.clone() };
        let name = typed.filter(|_| self.n.under(3) == 0).unwrap_or_else(|| self.n.one(&self.k.names).unwrap().to_string());
        let folder = self.n.one(&PACKAGES).unwrap();
        let its = |verb: &str| format!("uml.{word}.{verb}");
        let rows = if self.k.of_goals() || self.k.system.is_some() { 62 } else { 46 };
        let (what, command, params) = match self.n.under(rows) {
            0..12 if let Some(respelled) = respelled => ("respells the one in the way", its("rename"), respelled),
            0..9 => ("adds one", its("add"), json!({ held_in: owner, "name": name })),
            9..12 => ("renames one", its("rename"), json!({ key: actor, "name": name })),
            12..15 => ("moves one", its("move"), json!({ key: actor, held_in: owner })),
            15..18 => ("removes one", "element.remove".into(), json!({ "ids": [actor] })),
            18 | 19 if packages.len() < 18 => ("adds a package", "uml.package.add".into(), json!({ "parent": package, "name": folder })),
            20..23 => ("renames a package", "uml.package.rename".into(), json!({ "package": package, "name": folder })),
            23 | 24 => ("moves a package", "uml.package.move".into(), json!({ "package": package, "to": any })),
            25..28 => ("removes a package", "element.remove".into(), json!({ "ids": [package] })),
            28 | 29 => {
                let of = if self.n.under(2) == 0 && !classes.is_empty() { class } else { package };
                ("adds a diagram", "diagram.add".into(), json!({ "kind": USE_CASE_DIAGRAM, "element": of, "name": name }))
            }
            30 => (
                "renames a diagram",
                "diagram.rename".into(),
                json!({ "diagram": self.n.one(&diagrams).cloned().unwrap_or_default(), "name": folder }),
            ),
            31 => ("removes a diagram", "diagram.remove".into(), json!({ "diagram": self.n.one(&diagrams).cloned().unwrap_or_default() })),
            32 => ("removes a class", "element.remove".into(), json!({ "ids": [class] })),
            33 => ("moves a class", "uml.class.move".into(), json!({ "class": class, "package": package })),
            34 | 35 => {
                self.opens_a_diagram("agent");
                return self.agrees();
            }
            36..41 if !self.past.is_empty() => ("undoes", "edit.undo".into(), json!({})),
            41..46 if !self.future.is_empty() => ("redoes", "edit.redo".into(), json!({})),
            46..50 => ("renames a class", "uml.class.rename".into(), json!({ "class": class, "name": folder })),
            50..54 => ("nests a class", "uml.classifier.set-owner".into(), json!({ "classifier": class, "owner": self.n.one(&classes) })),
            54..58 if classes.len() < 16 => ("adds a class", "uml.class.add".into(), json!({ "package": package, "name": folder })),
            58..62 => ("moves a class", "uml.class.move".into(), json!({ "class": class, "package": any })),
            _ => return,
        };
        let mut said = params.to_string();
        for id in owners.iter().chain(&actors).chain(&diagrams).chain(&classes) {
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
        let was = std::mem::replace(&mut self.now, Model::read(&mut self.h, self.k)).rows;
        if self.now.rows == was {
            return self.agrees();
        }
        match command.as_str() {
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
        if refused && !self.says_no() && matches!(self.form, Some(Form { owner: Owner::Chosen { .. }, .. })) {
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
                let Some(Form { diagram, owner, .. }) = &self.form else { return false };
                let gone = matches!(owner, Owner::Chosen { id, .. } if there.said(id).is_none());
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
            self.now = Model::read(&mut self.h, self.k);
            assert!(self.now.rows == there, "the model that was there");
            self.past.clear();
            self.future.clear();
            self.met(way);
            let (open, chosen) = (self.form.is_some(), matches!(self.form, Some(Form { owner: Owner::Chosen { .. }, .. })));
            self.follow();
            match &self.form {
                None if open => self.met("another model without its diagram"),
                Some(Form { owner: Owner::Gone { .. }, .. }) if chosen => self.met("another model without its owner"),
                _ => {}
            }
        }
        self.the_keyboard_stays_in_the_form();
        self.agrees();
    }

    fn the_keyboard_stays_in_the_form(&mut self) {
        let Some(form) = &self.form else { return };
        let on = keyboard(&self.h);
        let stops = if form.list.is_some() { vec![OwnerField] } else { self.k.stops() };
        let to = stops.into_iter().find(|stop| on.as_deref() == Some(self.k.id(*stop))).unwrap_or_else(|| panic!("the keyboard is on {on:?}"));
        self.keyboard_on(to);
    }
}

fn walks(kind: &'static Kind, first: u64, rounds: u64) -> Met {
    let mut met = Met::new();
    for seed in first..first + rounds {
        let _again = Seed(seed);
        let mut walk = Walk::new(kind, seed);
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
    "a name of its owner in other letters",
    "a restore",
    "a switch refused",
    "a very long name",
    "adds a diagram",
    "adds a package",
    "adds one",
    "another branch",
    "another diagram opened over it",
    "another model without its diagram",
    "another model without its owner",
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
    "moves one",
    "narrowed by a pasted path",
    "narrowed by typing",
    "no owner matches",
    "not made, no owner",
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
    "removes one",
    "renames a diagram",
    "renames a package",
    "renames one",
    "respells the one in the way",
    "scrolled",
    "spaces around it",
    "the agent is refused",
    "the list closed by Escape",
    "the list closed by a click beside",
    "the list opened by key",
    "the list opened by mouse",
    "the owner has another path",
    "the owner is gone",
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

const GOAL_STEPS: [&str; 6] =
    ["a classifier chosen is gone", "adds a class", "made in a classifier", "nests a class", "one of two of one path picked", "renames a class"];

#[test]
fn new_actor_beside_an_agent_makes_what_it_says() {
    let met = walks(&ACTOR, 763, 12);
    let never: Vec<&str> = STEPS.into_iter().filter(|step| !met.contains_key(step)).collect();
    assert!(never.is_empty(), "never taken: {never:?} of {met:?}");
}

#[test]
fn new_use_case_beside_an_agent_makes_what_it_says() {
    let met = walks(&USE_CASE, 763, 24);
    let never: Vec<&str> = STEPS.into_iter().chain(GOAL_STEPS).filter(|step| !met.contains_key(step)).collect();
    assert!(never.is_empty(), "never taken: {never:?} of {met:?}");
}

#[test]
fn new_class_and_new_component_beside_an_agent_make_what_they_say() {
    for kind in [&CLASS, &COMPONENT] {
        let met = walks(kind, 1, 24);
        let never: Vec<&str> = STEPS.into_iter().filter(|step| *step != "a click on a figure" && !met.contains_key(step)).collect();
        assert!(never.is_empty(), "{}: never taken: {never:?} of {met:?}", kind.numbered);
    }
}

fn long_run(kind: &'static Kind) {
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let met = walks(kind, given("LONG_SEED").unwrap_or(763), given("LONG_ROUNDS").unwrap_or(500));
    println!("{met:?}");
}

#[test]
#[ignore = "a long run"]
fn long_run_new_actor_beside_an_agent() {
    long_run(&ACTOR);
}

#[test]
#[ignore = "a long run"]
fn long_run_new_use_case_beside_an_agent() {
    long_run(&USE_CASE);
}

#[test]
#[ignore = "a long run"]
fn long_run_new_class_and_new_component_beside_an_agent() {
    [&CLASS, &COMPONENT].into_iter().for_each(long_run);
}
