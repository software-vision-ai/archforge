use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::actor_figures::{selected, wheel_at};
use super::actor_properties::{begin_hold, end_hold, focus, other_branch};
use super::actors::row;
use super::beside_an_agent::{Did, Numbers, Seed};
use super::move_use_case::{
    CANCEL, CHOOSE, CURRENT, HELD, IN_PROPERTIES, MOVE, NOTE, OWNER, REFUSED, Window, held_over, in_sight, is_open, let_go_at, listed,
    places_in_models, title, undo_label, words,
};
use super::new_actor::restored;
use super::new_diagram::keyboard;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, doc, library, run, select, tap, typed};
use super::*;
use archforge_mof::rows::Rows;
use archforge_mof::{ClassId, Obj, Uuid};
use archforge_shell_api::state::{Explorer, Panel};
use archforge_uml as u;
use egui::{Key, Modifiers, vec2};
use serde_json::json;

const PACKAGES: [&str; 4] = ["Services", "Rooms", "Shop", "Archive"];
const CLASSES: [&str; 3] = ["Desk", "desk", "Kiosk"];
const ACTORS: [&str; 2] = ["Member", "Guest"];
const GOALS: [&str; 5] = ["Reserve a book", "RESERVE A BOOK", "Lend a book", "Ask", "Выдать книгу"];
const RENAMING: &str = "workspace.explorer.rename";
const GONE: &str = "The use case was removed, so nothing was moved.";
const OUTSIDE: &str = "Choose a package or another classifier outside this use case.";

#[derive(Debug, Clone, PartialEq)]
struct Thing {
    class: ClassId,
    name: String,
    owner: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct Plain {
    things: BTreeMap<String, Thing>,
    subjects: BTreeMap<String, Vec<String>>,
    shown: BTreeMap<String, BTreeSet<String>>,
    diagrams: Vec<String>,
    others: usize,
}

#[derive(Debug, Clone, PartialEq)]
enum Deleted {
    Never,
    TakesItAlong,
    MovesItUp(String),
    Clashes(String),
}

fn word(class: ClassId) -> Option<&'static str> {
    Some(match class {
        u::PACKAGE => "Package",
        u::CLASS => "Class",
        u::ASSOCIATION_CLASS => "Association class",
        u::INTERFACE => "Interface",
        u::ENUMERATION => "Enumeration",
        u::ACTOR => "Actor",
        u::USE_CASE => "Use case",
        _ => return None,
    })
}

impl Plain {
    fn read(h: &Window) -> Plain {
        let st = doc(h);
        let id = |o: Obj| st.uuid(o).unwrap().to_string();
        let of = |class: ClassId| st.alive().filter(move |o| st.class_of(*o) == Ok(class));
        let refs = |o: Obj, prop| st.list(o, prop).unwrap().iter().map(|v| id(v.as_ref().unwrap())).collect::<Vec<_>>();
        let holder = |o: Obj| st.container(o).unwrap().map(|(holder, _)| holder);
        let thing = |o: Obj| {
            let owner = holder(o).filter(|holder| word(st.class_of(*holder).unwrap()).is_some()).map(id);
            Thing { class: st.class_of(o).unwrap(), name: archforge_core::name_of(st, o), owner }
        };
        let inside_the_library = |o: Obj| std::iter::successors(Some(o), |o| holder(*o)).any(|o| archforge_core::name_of(st, o) == "Types");
        let kinds = |o: &Obj| word(st.class_of(*o).unwrap()).is_some() && !inside_the_library(*o);
        let mut shown: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for node in of(archforge_diagram::NODE) {
            let element = st.get(node, archforge_diagram::node::ELEMENT).unwrap().as_ref();
            if let (Some(element), Some(diagram)) = (element, archforge_diagram::diagram_of(st, node)) {
                shown.entry(id(element)).or_default().insert(id(diagram));
            }
        }
        Plain {
            things: st.alive().filter(kinds).map(|o| (id(o), thing(o))).collect(),
            subjects: of(u::USE_CASE).map(|goal| (id(goal), refs(goal, u::use_case::SUBJECT))).collect(),
            shown,
            diagrams: of(archforge_diagram::DIAGRAM).map(id).collect(),
            others: st.alive().count(),
        }
    }

    fn up(&self, id: &str) -> Vec<&str> {
        let owner = |id: &&str| self.things.get(*id)?.owner.as_deref();
        std::iter::successors(self.things.get_key_value(id).map(|(id, _)| id.as_str()), owner).collect()
    }

    fn path(&self, id: &str) -> String {
        let mut names: Vec<&str> = self.up(id).into_iter().map(|id| self.things[id].name.as_str()).collect();
        names.reverse();
        names.join(" › ")
    }

    fn says(&self, id: &str) -> String {
        format!("{} · {}", self.path(id), word(self.things[id].class).unwrap())
    }

    fn goals(&self) -> Vec<&String> {
        self.things.iter().filter(|(_, thing)| thing.class == u::USE_CASE).map(|(id, _)| id).collect()
    }

    fn of(&self, class: ClassId) -> Vec<&String> {
        self.things.iter().filter(|(_, thing)| thing.class == class).map(|(id, _)| id).collect()
    }

    fn owner(&self, id: &str) -> &str {
        self.things[id].owner.as_deref().unwrap()
    }

    fn inside(&self, goal: &str) -> Vec<&String> {
        self.things.keys().filter(|id| *id != goal && self.up(id).contains(&goal)).collect()
    }

    fn of_that_name(&self, goal: &str, owner: &str) -> Option<&Thing> {
        let name = self.things[goal].name.to_lowercase();
        let same = |(id, thing): &(&String, &Thing)| {
            *id != goal && thing.class == u::USE_CASE && thing.owner.as_deref() == Some(owner) && thing.name.to_lowercase() == name
        };
        self.things.iter().find(same).map(|(_, thing)| thing)
    }

    fn why_not(&self, goal: &str, owner: &str) -> Option<(&'static str, String)> {
        let name = &self.things[owner].name;
        if self.owner(goal) == owner {
            return Some(("the owner it has", format!("{name} owns this use case already. Choose another owner.")));
        }
        if goal == owner {
            return Some(("itself", format!("A use case cannot own itself. {OUTSIDE}")));
        }
        if self.up(owner).contains(&goal) {
            return Some(("inside it", format!("{name} is inside this use case, so it cannot own it. {OUTSIDE}")));
        }
        let taken = self.of_that_name(goal, owner)?;
        Some(("name taken", format!("{name} already has a use case named {}. Choose another owner.", taken.name)))
    }

    fn deleted(&self, goal: &str, owner: &str) -> Deleted {
        let thing = &self.things[owner];
        match &thing.owner {
            None => Deleted::Never,
            Some(_) if thing.class != u::PACKAGE => Deleted::TakesItAlong,
            Some(up) if self.of_that_name(goal, up).is_some() => Deleted::Clashes(up.clone()),
            Some(up) => Deleted::MovesItUp(up.clone()),
        }
    }

    fn kept_by_others(&self, goal: &str, owner: &str) -> bool {
        let Deleted::MovesItUp(up) = self.deleted(goal, owner) else { return false };
        let clashes = |(id, thing): (&String, &Thing)| {
            let same = |other: &Thing| other.class == thing.class && other.name.to_lowercase() == thing.name.to_lowercase();
            let there = |(id, other): (&String, &Thing)| id != owner && id != goal && other.owner.as_ref() == Some(&up) && same(other);
            id != goal && thing.owner.as_deref() == Some(owner) && self.things.iter().any(there)
        };
        self.things.iter().any(clashes)
    }

    fn note(&self, goal: &str, owner: &str) -> String {
        let key = |id: &String| self.things[id].name.to_lowercase();
        let mut subjects = self.subjects[goal].clone();
        subjects.sort_by_key(|id| (key(id), id.clone()));
        let called = |id: &String| match subjects.iter().filter(|other| key(other) == key(id)).count() {
            1 => self.things[id].name.clone(),
            _ => self.says(id),
        };
        let names: Vec<String> = subjects.iter().map(called).collect();
        let subjects = match &names[..] {
            [] => String::new(),
            [one] => format!("{one} will remain a subject. "),
            [one, two] => format!("{one} and {two} will remain subjects. "),
            [one, two, three] => format!("{one}, {two} and {three} will remain subjects. "),
            all => format!("Its {} subjects will remain subjects. ", all.len()),
        };
        let name = &self.things[owner].name;
        let both = |up: &String| match self.things[up].name.to_lowercase() == name.to_lowercase() {
            true => (self.path(owner), self.path(up)),
            false => (name.clone(), self.things[up].name.clone()),
        };
        let deletion = match self.deleted(goal, owner) {
            Deleted::Never => format!("{name} can never be deleted."),
            Deleted::MovesItUp(up) => {
                let (owner, up) = both(&up);
                format!("Deleting {owner} will move this use case up to {up}.")
            }
            Deleted::Clashes(up) => {
                let (owner, up) = both(&up);
                format!("{owner} cannot be deleted while {up} also has a use case named {}.", self.things[goal].name)
            }
            Deleted::TakesItAlong => {
                let from = match self.shown.get(goal).map_or(0, BTreeSet::len) {
                    0 => String::new(),
                    1 => " from 1 diagram".into(),
                    n => format!(" from {n} diagrams"),
                };
                let inside = match self.inside(goal).len() {
                    0 => String::new(),
                    1 => " 1 use case inside this one will be deleted with it.".into(),
                    n => format!(" {n} use cases inside this one will be deleted with it."),
                };
                format!("Deleting {name} will also delete this use case{from}.{inside}")
            }
        };
        let kept =
            if self.kept_by_others(goal, owner) { format!(" For now, something else keeps {name} from being deleted.") } else { String::new() };
        format!("{subjects}{deletion}{kept}")
    }

    fn in_the_list(&self, goal: &str, typed: &str) -> BTreeMap<String, String> {
        let wanted: Vec<String> = typed.replace(['›', '·'], " ").to_lowercase().split_whitespace().map(str::to_string).collect();
        let left = self.things.keys().filter(|id| {
            let said = self.says(id).to_lowercase();
            wanted.iter().all(|word| said.contains(word))
        });
        let refused = |id: &str| self.why_not(goal, id).map(|(why, _)| why).filter(|why| *why != "the owner it has");
        left.map(|id| (refused(id).map_or_else(|| self.says(id), |why| format!("{} · {why}", self.says(id))), id.clone())).collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
enum To {
    Chosen(String),
    Gone(String),
}

#[derive(Debug, Clone)]
struct Dialog {
    goal: String,
    to: To,
    keyboard: &'static str,
    list: Option<String>,
    back: Option<String>,
}

#[derive(Clone)]
struct Model {
    plain: Plain,
    rows: Arc<Rows>,
}

impl Model {
    fn read(h: &Window) -> Model {
        Model { plain: Plain::read(h), rows: rows_now(h) }
    }
}

type Met = BTreeMap<&'static str, u32>;

struct Walk {
    h: Window,
    host: Arc<SavingHost>,
    n: Numbers,
    now: Model,
    seen: Vec<Model>,
    past: Vec<Arc<Rows>>,
    future: Vec<Arc<Rows>>,
    dialog: Option<Dialog>,
    held: Option<&'static str>,
    did: Did,
    met: Met,
}

fn marked(h: &Window, of: &str) -> Option<String> {
    use egui_kittest::kittest::NodeT as _;
    let id = archforge_ui_egui::widgets::egui_id(of).accesskit_id();
    let node = h.root().children_recursive().map(|n| n.accesskit_node()).find(|n| n.locate().0 == id)?;
    node.active_descendant().and_then(|row| row.label())
}

impl Walk {
    fn new(seed: u64) -> Walk {
        let (mut h, made) = library(ThemeKind::Light, SIZE);
        let host = Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let clerk = made["Rooms.Services"].clone();
        run(&mut h, "uml.class.rename", json!({ "class": clerk, "name": "Clerk" }));
        run(&mut h, "uml.enumeration.add", json!({ "package": made["Services"], "name": "Kinds" }));
        let member = run(&mut h, "uml.actor.add", json!({ "package": made["Services"], "name": "Member" }));
        let mut goal = |owner: &str, name: &str| run(&mut h, "uml.use-case.add", json!({ "owner": owner, "name": name }));
        let reserve = goal(&made["Services"], "Reserve a book");
        let scan = goal(&reserve, "Ask");
        goal(&scan, "Lend a book");
        goal(&member, "Reserve a book");
        for subject in ["Desk", "Shop.Desk"] {
            run(&mut h, "uml.use-case.subject.add", json!({ "use_case": reserve, "subject": made[subject] }));
        }
        for of in ["Services", "Desk", "Rooms"] {
            let d = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made[of], "name": format!("Goals of {of}") }));
            run(&mut h, "diagram.place", json!({ "diagram": d, "element": reserve, "x": 60, "y": 60 }));
        }
        h.state_mut().state.show_explorer(Explorer::Models);
        h.state_mut().state.show_panel(Panel::Properties);
        h.run();
        let now = Model::read(&h);
        let walk = Walk {
            h,
            host,
            n: Numbers(seed),
            seen: vec![now.clone()],
            now,
            past: Vec::new(),
            future: Vec::new(),
            dialog: None,
            held: None,
            did: Did(Vec::new()),
            met: Met::new(),
        };
        walk.agrees();
        walk
    }

    fn met(&mut self, what: &'static str) {
        *self.met.entry(what).or_default() += 1;
    }

    fn does(&mut self, what: impl Into<String>) {
        self.did.0.push(what.into());
    }

    fn dialog(&mut self) -> &mut Dialog {
        self.dialog.as_mut().expect("the dialog is open")
    }

    fn allowed(&self) -> bool {
        self.dialog.as_ref().is_some_and(|d| matches!(&d.to, To::Chosen(owner) if self.now.plain.why_not(&d.goal, owner).is_none()))
    }

    fn primary(&self) -> &'static str {
        if self.allowed() { MOVE } else { CHOOSE }
    }

    fn agrees(&self) {
        let plain = Plain::read(&self.h);
        assert_eq!(plain, self.now.plain, "nothing changed the model unasked");
        let says = |id: &str| words(&self.h, id);
        let Some(dialog) = &self.dialog else {
            assert!(!is_open(&self.h), "no dialog is open");
            return;
        };
        assert!(is_open(&self.h), "the dialog is open");
        let (goal, now) = (&dialog.goal, &self.now.plain);
        let name = &now.things[goal].name;
        let (shown, refused) = match &dialog.to {
            To::Chosen(owner) => (now.says(owner), now.why_not(goal, owner).map(|(_, words)| words)),
            To::Gone(called) => ("Choose an owner".to_string(), Some(format!("{called} was removed. Choose another owner."))),
        };
        let note = match (&dialog.to, &refused) {
            (To::Chosen(owner), None) => Some(now.note(goal, owner)),
            _ => None,
        };
        let allowed = refused.is_none();
        assert_eq!(title(&self.h), if allowed { format!("Move {name}") } else { format!("Cannot move {name}") });
        let here = if allowed { format!("Current owner · {}", now.path(now.owner(goal))) } else { now.path(goal) };
        assert_eq!(says(CURRENT), Some(here), "where it is");
        let label = if allowed { "New owner" } else { "Proposed owner" };
        assert_eq!(says(OWNER), Some(format!("{label}: {shown}")), "the owner proposed, {:?}", dialog.to);
        assert_eq!((says(NOTE), says(REFUSED)), (note, refused), "what is said of it");
        assert_eq!((says(MOVE).is_some(), says(CHOOSE).is_some()), (allowed, !allowed), "one of the two buttons");
        let busy = self.held.map(|_| "The project is busy".to_string());
        assert_eq!((says(HELD), said_off(&self.h, self.primary())), (busy.clone(), busy.is_some()), "whether the project is busy");
        assert_eq!(keyboard(&self.h).as_deref(), Some(dialog.keyboard), "where the keyboard is");
        let line = dialog.list.as_ref().map(|typed| if typed.is_empty() { "Type to filter".into() } else { format!("Filter: {typed}") });
        assert_eq!(says(&format!("{OWNER}.filter")), line, "the list's line");
        let wanted = dialog.list.as_ref().map(|typed| now.in_the_list(goal, typed)).unwrap_or_default();
        let drawn: Vec<String> = listed(&self.h, OWNER).into_iter().map(|(_, says)| says).collect();
        assert!(drawn.iter().all(|says| wanted.contains_key(says)), "{drawn:?} of {wanted:?}");
        assert!(drawn.len() == wanted.len() || drawn.len() > 3, "{drawn:?} of {wanted:?}");
        let off = |says: &String| now.why_not(goal, &wanted[says]).is_some_and(|(why, _)| why != "the owner it has");
        assert!(drawn.windows(2).all(|two| !off(&two[0]) || off(&two[1])), "those refused come last: {drawn:?}");
    }

    fn follow(&mut self, was: &Plain) {
        let Some(mut dialog) = self.dialog.take() else { return };
        let could = matches!(&dialog.to, To::Chosen(owner) if was.why_not(&dialog.goal, owner).is_none());
        if !self.now.plain.things.contains_key(&dialog.goal) {
            assert_eq!(self.h.state().canvas.notice.as_deref(), Some(GONE));
            assert!(self.h.state().panels.menu.is_none() && !is_open(&self.h), "nothing of it stays");
            return self.met("closed without its use case");
        }
        if let To::Chosen(owner) = &dialog.to
            && !self.now.plain.things.contains_key(owner)
        {
            dialog.to = To::Gone(was.things[owner].name.clone());
            self.met("the owner proposed is gone");
        }
        let (goal, now) = (dialog.goal.clone(), &self.now.plain);
        let moved = now.owner(&goal) != was.owner(&goal);
        let renamed = now.things[&goal].name != was.things[&goal].name;
        let other = matches!(&dialog.to, To::Chosen(owner) if now.says(owner) != was.says(owner));
        let words = matches!(&dialog.to, To::Chosen(owner) if could && now.why_not(&goal, owner).is_none() && now.note(&goal, owner) != was.note(&goal, owner));
        self.dialog = Some(dialog);
        for (what, so) in [
            ("the use case is moved meanwhile", moved),
            ("the use case is renamed meanwhile", renamed),
            ("the owner proposed has another path", other),
            ("the explanation follows", words),
            ("refused meanwhile", could && !self.allowed()),
            ("allowed meanwhile", !could && self.allowed()),
        ] {
            if so {
                self.met(what);
            }
        }
        self.keyboard_follows();
    }

    fn keyboard_follows(&mut self) {
        let (allowed, held) = (self.allowed(), self.held.is_some());
        let dialog = self.dialog();
        dialog.keyboard = match dialog.keyboard {
            _ if dialog.list.is_some() => OWNER,
            MOVE | CHOOSE if held => OWNER,
            MOVE if !allowed => CHOOSE,
            CHOOSE if allowed => OWNER,
            there => there,
        };
    }

    fn person(&mut self) {
        match &self.dialog {
            None => match self.n.under(8) {
                0..4 => self.opens_from_properties(),
                4..7 => self.drops_a_row(),
                _ => self.undoes_by_hand(),
            },
            Some(Dialog { list: Some(_), .. }) => self.in_the_list(),
            Some(_) => self.in_the_dialog(),
        }
        self.agrees();
    }

    fn a_goal(&mut self) -> Option<String> {
        let goals = self.now.plain.goals();
        self.n.one(&goals).map(|goal| goal.to_string())
    }

    fn opened(&mut self, goal: String, owner: String, back: Option<String>) {
        self.dialog = Some(Dialog { goal, to: To::Chosen(owner), keyboard: MOVE, list: None, back });
        let primary = self.primary();
        self.dialog().keyboard = if self.held.is_some() { OWNER } else { primary };
    }

    fn opens_from_properties(&mut self) {
        let Some(goal) = self.a_goal() else { return };
        let any: Vec<String> = self.now.plain.things.keys().cloned().collect();
        let owner = self.n.one(&any).unwrap().clone();
        let by_key = self.n.under(2) == 0;
        self.does(format!("person: picks {} for {} in Properties, by key {by_key}", self.now.plain.says(&owner), self.now.plain.says(&goal)));
        select(&mut self.h, &[&goal]);
        if by_key {
            focus(&mut self.h, IN_PROPERTIES);
            tap(&mut self.h, Key::Enter);
        } else {
            press(&mut self.h, IN_PROPERTIES);
        }
        typed(&mut self.h, &self.now.plain.path(&owner).clone());
        let wanted = self.now.plain.says(&owner);
        let is_it = |says: &String| *says == wanted || says.starts_with(&format!("{wanted} · "));
        let current = self.now.plain.owner(&goal) == owner;
        if by_key {
            for _ in 0..40 {
                if marked(&self.h, IN_PROPERTIES).as_ref().is_some_and(is_it) {
                    break;
                }
                tap(&mut self.h, Key::ArrowDown);
            }
            assert!(marked(&self.h, IN_PROPERTIES).as_ref().is_some_and(is_it), "{:?}", marked(&self.h, IN_PROPERTIES));
            tap(&mut self.h, Key::Enter);
        } else {
            let shown = |h: &Window| listed(h, IN_PROPERTIES).into_iter().find(|(_, says)| is_it(says));
            for _ in 0..40 {
                if shown(&self.h).is_some() {
                    break;
                }
                let over = rect_of(&self.h, &listed(&self.h, IN_PROPERTIES)[0].0).center();
                wheel_at(&mut self.h, over, vec2(0.0, -30.0));
            }
            let (id, _) = shown(&self.h).unwrap_or_else(|| panic!("{wanted} in {:?}", listed(&self.h, IN_PROPERTIES)));
            press(&mut self.h, &id);
        }
        if current {
            return self.met("the owner it has, picked");
        }
        self.opened(goal, owner, by_key.then(|| IN_PROPERTIES.to_string()));
        self.met(if by_key { "opened by key" } else { "opened by mouse" });
        self.meets_the_look();
    }

    fn meets_the_look(&mut self) {
        let Some(Dialog { goal, to: To::Chosen(owner), .. }) = &self.dialog else { return };
        let what = match self.now.plain.why_not(goal, owner) {
            Some((why, _)) => why,
            None => match self.now.plain.deleted(goal, owner) {
                Deleted::Never => "an owner never deleted",
                Deleted::TakesItAlong => "an owner that takes it along",
                Deleted::MovesItUp(_) => "a package that hands it up",
                Deleted::Clashes(_) => "a package that cannot hand it up",
            },
        };
        self.met(what);
    }

    fn drops_a_row(&mut self) {
        let Some(goal) = self.a_goal() else { return };
        let all: Vec<Uuid> = self.now.plain.things.keys().map(|id| Uuid::parse(id).unwrap()).collect();
        self.h.state_mut().explorer.expanded.extend(all);
        self.h.run();
        let onto: Vec<String> = self.now.plain.things.keys().cloned().collect();
        let onto = self.n.one(&onto).unwrap().clone();
        if ![&goal, &onto].iter().all(|id| in_sight(&self.h, id)) {
            return self.met("a row out of sight");
        }
        let [from, to] = [&goal, &onto].map(|id| rect_of(&self.h, &row(id)).center());
        self.does(format!("person: holds {} over {}", self.now.plain.says(&goal), self.now.plain.says(&onto)));
        held_over(&mut self.h, from, to);
        if self.n.under(3) == 0 {
            self.agent();
            self.met("the agent acts during the drag");
        }
        let under = self.now.plain.things.keys().find(|id| {
            let place = self.h.state().widgets().iter().find(|w| w.id == row(id)).map(|w| w.rect);
            place.is_some_and(|r| r[0] <= to.x && to.x <= r[2] && r[1] <= to.y && to.y < r[3])
        });
        let under = under.cloned().filter(|_| self.now.plain.things.contains_key(&goal));
        self.does(format!("person: lets go over {:?}", under.as_ref().map(|id| self.now.plain.says(id))));
        let had = keyboard(&self.h).filter(|_| from != to);
        let_go_at(&mut self.h, to);
        match under.filter(|owner| *owner != goal && self.now.plain.owner(&goal) != owner) {
            None => {
                if ids(&self.h).iter().any(|id| id == RENAMING) {
                    tap(&mut self.h, Key::Escape);
                }
                self.met("let go where it does nothing");
            }
            Some(owner) => {
                self.opened(goal, owner, had);
                self.met("opened from Models");
                self.meets_the_look();
            }
        }
    }

    fn undoes_by_hand(&mut self) {
        let redo = self.n.under(3) == 0;
        let steps = if redo { &self.future } else { &self.past };
        if steps.is_empty() {
            return;
        }
        self.does(format!("person: undo in Models, redo {redo}"));
        select(&mut self.h, &[]);
        let there = rect_of(&self.h, "workspace.explorer.filter").left_top() - vec2(-20.0, 16.0);
        click(&mut self.h, there);
        let modifiers = if redo { Modifiers::COMMAND | Modifiers::SHIFT } else { Modifiers::COMMAND };
        key(&mut self.h, Key::Z, modifiers);
        let was = std::mem::replace(&mut self.now, Model::read(&self.h)).rows;
        let (from, to) = if redo { (&mut self.future, &mut self.past) } else { (&mut self.past, &mut self.future) };
        assert!(from.pop().as_ref() == Some(&self.now.rows), "one step, exactly");
        to.push(was);
        self.met(if redo { "redone by hand" } else { "undone by hand" });
    }

    fn in_the_dialog(&mut self) {
        match self.n.under(20) {
            0..7 => self.presses_the_first_button(),
            7..10 => self.key_on_a_control(),
            10..13 => self.tabs(),
            13..16 => self.opens_the_list("the list opened by mouse", |h| press(h, OWNER)),
            16 => self.cancels("cancelled by Escape", |h| tap(h, Key::Escape)),
            17 => self.cancels("cancelled by its button", |h| press(h, CANCEL)),
            18 => self.clicks_beside(),
            _ => {
                self.does("person: undo and Delete behind the dialog");
                key(&mut self.h, Key::Z, Modifiers::COMMAND);
                tap(&mut self.h, Key::Delete);
                self.met("keys for what is behind it");
            }
        }
    }

    fn presses_the_first_button(&mut self) {
        let primary = self.primary();
        if primary == CHOOSE && self.held.is_none() {
            return self.opens_the_list("Choose owner by mouse", |h| press(h, CHOOSE));
        }
        if self.held.is_some() {
            self.does("person: presses a button that is off");
            press(&mut self.h, primary);
            return self.met("nothing moved, the project is busy");
        }
        self.moves("moved by its button", |h| press(h, MOVE));
    }

    fn key_on_a_control(&mut self) {
        let pressed = *self.n.one(&[Key::Enter, Key::Space]).unwrap();
        match self.dialog().keyboard {
            MOVE => self.moves("moved by key", |h| tap(h, pressed)),
            CHOOSE => self.opens_the_list("Choose owner by key", |h| tap(h, pressed)),
            CANCEL => self.cancels("cancelled by a key on Cancel", |h| tap(h, pressed)),
            _ => self.opens_the_list("the list opened by key", |h| tap(h, pressed)),
        }
    }

    fn tabs(&mut self) {
        let back = self.n.under(3) == 0;
        let primary = self.primary();
        let stops: Vec<&str> = [OWNER, primary, CANCEL].into_iter().filter(|stop| *stop != primary || self.held.is_none()).collect();
        let from = stops.iter().position(|stop| *stop == self.dialog().keyboard).unwrap();
        self.does(format!("person: Tab, back {back}"));
        key(&mut self.h, Key::Tab, if back { Modifiers::SHIFT } else { Modifiers::NONE });
        self.dialog().keyboard = stops[(from + if back { stops.len() - 1 } else { 1 }) % stops.len()];
        self.met("Tab");
    }

    fn opens_the_list(&mut self, how: &'static str, act: impl FnOnce(&mut Window)) {
        self.does(format!("person: {how}"));
        act(&mut self.h);
        self.dialog().list = Some(String::new());
        self.dialog().keyboard = OWNER;
        self.met(how);
    }

    fn clicks_beside(&mut self) {
        let window = self.h.ctx.content_rect();
        let spot = window.min + window.size() * vec2(self.n.under(20) as f32 + 1.0, self.n.under(96) as f32 + 2.0) / 100.0;
        self.does(format!("person: clicks beside the dialog at {spot:?}"));
        click(&mut self.h, spot);
        let list = self.dialog().list.take();
        self.met(if list.is_some() { "the list closed by a click beside" } else { "a click beside" });
    }

    fn cancels(&mut self, how: &'static str, act: impl FnOnce(&mut Window)) {
        self.does(format!("person: {how}"));
        let steps = undo_label(&self.h);
        let chosen = selected(&self.h);
        act(&mut self.h);
        let dialog = self.dialog.take().unwrap();
        assert_eq!((undo_label(&self.h), selected(&self.h)), (steps, chosen), "as before");
        let back = dialog.back.filter(|field| self.held.is_none() && ids(&self.h).contains(field));
        assert_eq!(keyboard(&self.h), back, "the keyboard is where it was");
        self.met(how);
    }

    fn moves(&mut self, how: &'static str, act: impl FnOnce(&mut Window)) {
        let Some(Dialog { goal, to: To::Chosen(owner), back, .. }) = self.dialog.clone() else { panic!("no owner to move to") };
        self.does(format!("person: {how}, {} to {}", self.now.plain.says(&goal), self.now.plain.says(&owner)));
        act(&mut self.h);
        self.dialog = None;
        let was = std::mem::replace(&mut self.now, Model::read(&self.h));
        let mut wanted = was.plain.clone();
        wanted.things.get_mut(&goal).unwrap().owner = Some(owner.clone());
        assert_eq!(self.now.plain, wanted, "it has the owner picked, and nothing else changed");
        assert_eq!(selected(&self.h), [goal.as_str()], "it stays selected");
        assert_eq!(places_in_models(&self.h, &goal), std::slice::from_ref(&owner), "once in Models, under its owner");
        assert!(in_sight(&self.h, &goal), "its row is in sight");
        assert_eq!(keyboard(&self.h), back, "the keyboard is where it was");
        self.deleting_does_as_said(&was.plain, &goal, &owner);
        self.h.state_mut().session.as_mut().unwrap().undo().unwrap();
        self.h.run();
        assert!(rows_now(&self.h) == was.rows, "one step back gives exactly what was there");
        self.h.state_mut().session.as_mut().unwrap().redo().unwrap();
        self.h.run();
        assert!(rows_now(&self.h) == self.now.rows, "and one forth");
        self.past.push(was.rows);
        self.future.clear();
        self.seen.push(self.now.clone());
        self.met(how);
    }

    fn deleting_does_as_said(&mut self, was: &Plain, goal: &str, owner: &str) {
        let said = was.deleted(goal, owner);
        let answer = archforge_ui_egui::testing::run(self.h.state_mut(), "element.remove", json!({ "ids": [owner] }));
        self.h.run();
        let after = Plain::read(&self.h);
        let shows = |plain: &Plain| plain.shown.get(goal).map_or(0, BTreeSet::len);
        match (&said, &answer) {
            (Deleted::Never | Deleted::Clashes(_), Err(_)) => assert_eq!(after, self.now.plain, "nothing went"),
            (Deleted::MovesItUp(up), Ok(_)) if !was.kept_by_others(goal, owner) => {
                assert_eq!((after.owner(goal), &after.subjects[goal], shows(&after)), (up.as_str(), &self.now.plain.subjects[goal], shows(was)));
                assert_eq!(after.inside(goal), was.inside(goal), "what is inside it stays");
            }
            (Deleted::MovesItUp(_), Err(_)) if was.kept_by_others(goal, owner) => {
                assert_eq!(after, self.now.plain, "nothing went");
                self.met("another name in the way of deleting");
            }
            (Deleted::TakesItAlong, Ok(_)) => {
                assert!(!after.things.contains_key(goal) && shows(&after) == 0, "it goes with its owner, from every diagram");
                assert!(was.inside(goal).iter().all(|id| !after.things.contains_key(*id)), "and so does what is inside it");
            }
            _ => panic!("{said:?} was said, and {answer:?}"),
        }
        if answer.is_ok() {
            self.h.state_mut().session.as_mut().unwrap().undo().unwrap();
            self.h.run();
            select(&mut self.h, &[goal]);
        }
    }

    fn in_the_list(&mut self) {
        let dialog = self.dialog().clone();
        let there = dialog.list.clone().unwrap();
        match self.n.under(20) {
            0..6 => {
                let all: Vec<String> = self.now.plain.things.keys().map(|id| self.now.plain.says(id)).collect();
                let words: Vec<&str> = self.n.one(&all).unwrap().split(' ').filter(|word| !["›", "·"].contains(word)).collect();
                let word: String = self.n.one(&words).unwrap().chars().take(4).collect();
                let word = if self.n.under(8) == 0 { "zz".to_string() } else { word };
                let text = if there.is_empty() { word } else { format!(" {word}") };
                self.does(format!("person: types {text:?} in the list"));
                typed(&mut self.h, &text);
                self.dialog().list = Some(format!("{there}{text}"));
                self.met("narrowed by typing");
            }
            6 if !there.is_empty() => {
                self.does("person: Backspace in the list");
                tap(&mut self.h, Key::Backspace);
                self.dialog().list = Some(there.chars().take(there.chars().count() - 1).collect());
                self.met("widened");
            }
            7..10 => {
                let by = *self.n.one(&[Key::ArrowDown, Key::ArrowUp]).unwrap();
                self.does(format!("person: {by:?} in the list"));
                tap(&mut self.h, by);
                self.met("walked by keys");
            }
            10..14 => {
                let rows = listed(&self.h, OWNER);
                let Some((id, says)) = self.n.one(&rows).cloned() else { return };
                self.does(format!("person: presses {says}"));
                press(&mut self.h, &id);
                self.picks(&dialog, &says, "picked by mouse");
            }
            14..18 => {
                let on = marked(&self.h, OWNER);
                self.does(format!("person: Enter in the list, on {on:?}"));
                tap(&mut self.h, Key::Enter);
                match on {
                    Some(says) => self.picks(&dialog, &says, "picked by key"),
                    None => self.met("Enter on no row"),
                }
            }
            18 => {
                self.does("person: Escape in the list");
                tap(&mut self.h, Key::Escape);
                self.dialog().list = None;
                self.met("the list closed by Escape");
            }
            _ => self.clicks_beside(),
        }
    }

    fn picks(&mut self, dialog: &Dialog, says: &str, how: &'static str) {
        let rows = self.now.plain.in_the_list(&dialog.goal, "");
        let owner = rows.get(says).unwrap_or_else(|| panic!("{says} in {rows:?}")).clone();
        self.dialog().list = None;
        self.dialog().to = To::Chosen(owner);
        self.met(how);
        self.meets_the_look();
    }

    fn agent(&mut self) {
        let plain = self.now.plain.clone();
        let ids = |of: Vec<&String>| of.into_iter().cloned().collect::<Vec<String>>();
        let (packages, classes) = (ids(plain.of(u::PACKAGE)), ids(plain.of(u::CLASS)));
        let (actors, goals) = (ids(plain.of(u::ACTOR)), ids(plain.goals()));
        let all: Vec<String> = plain.things.keys().cloned().collect();
        let of_dialog = self.dialog.clone();
        let (ours, theirs) = match &of_dialog {
            Some(Dialog { goal, to: To::Chosen(owner), .. }) => (Some(goal.clone()), Some(owner.clone())),
            Some(Dialog { goal, .. }) => (Some(goal.clone()), None),
            None => (None, None),
        };
        let mut near = |of: &[String], ours: Option<&String>| {
            let ours = ours.filter(|id| of.contains(id)).cloned();
            ours.filter(|_| self.n.under(2) == 0).or_else(|| self.n.one(of).cloned()).unwrap_or_default()
        };
        let goal = near(&goals, ours.as_ref());
        let owner = near(&all, theirs.as_ref());
        let package = near(&packages, theirs.as_ref());
        let class = near(&classes, theirs.as_ref());
        let actor = near(&actors, theirs.as_ref());
        let any = near(&packages, None);
        let subjects: Vec<String> = plain.subjects.get(&goal).cloned().unwrap_or_default();
        let subject = near(&classes, subjects.first());
        let diagram = near(&plain.diagrams, None);
        let taken = theirs.as_ref().zip(ours.as_ref()).and_then(|(owner, goal)| {
            let there = plain.of_that_name(goal, owner)?;
            plain.things.iter().find(|(_, thing)| *thing == there).map(|(id, _)| id.clone())
        });
        let same = ours.as_ref().map(|goal| plain.things[goal].name.to_uppercase());
        let name = same.filter(|_| self.n.under(3) == 0).unwrap_or_else(|| self.n.one(&GOALS).unwrap().to_string());
        let (of_package, of_class, of_actor) = (*self.n.one(&PACKAGES).unwrap(), *self.n.one(&CLASSES).unwrap(), *self.n.one(&ACTORS).unwrap());
        let place = json!({ "diagram": diagram, "element": goal, "x": self.n.under(9) * 40, "y": 60 });
        let (what, command, params) = match self.n.under(64) {
            0..7 if goals.len() < 14 => ("adds a use case", "uml.use-case.add", json!({ "owner": owner, "name": name })),
            7..12 => ("renames a use case", "uml.use-case.rename", json!({ "use_case": goal, "name": name })),
            12..15 if taken.is_some() => ("renames the one in the way", "uml.use-case.rename", json!({ "use_case": taken, "name": "Return a book" })),
            15..22 => ("moves a use case", "uml.use-case.move", json!({ "use_case": goal, "owner": owner })),
            22 => ("removes a use case", "element.remove", json!({ "ids": [goal] })),
            23..26 if classes.len() < 8 => ("adds a class", "uml.class.add", json!({ "package": package, "name": of_class })),
            26..29 => ("renames a class", "uml.class.rename", json!({ "class": class, "name": of_class })),
            29..32 => ("moves a class", "uml.class.move", json!({ "class": class, "package": package })),
            32 | 33 => ("removes a class", "element.remove", json!({ "ids": [class] })),
            34 | 35 if packages.len() < 9 => ("adds a package", "uml.package.add", json!({ "parent": package, "name": of_package })),
            36..39 => ("renames a package", "uml.package.rename", json!({ "package": package, "name": of_package })),
            39..42 => ("moves a package", "uml.package.move", json!({ "package": package, "to": any })),
            42 | 43 => ("removes a package", "element.remove", json!({ "ids": [package] })),
            44 if actors.len() < 4 => ("adds an actor", "uml.actor.add", json!({ "package": package, "name": of_actor })),
            45 | 46 => ("moves an actor", "uml.actor.move", json!({ "actor": actor, "package": package })),
            47..50 => ("adds a subject", "uml.use-case.subject.add", json!({ "use_case": goal, "subject": subject })),
            50 | 51 => ("removes a subject", "uml.use-case.subject.remove", json!({ "use_case": goal, "subject": subject })),
            52..54 => ("shows a use case", "diagram.place", place),
            54 => ("removes a diagram", "diagram.remove", json!({ "diagram": diagram })),
            55..60 if !self.past.is_empty() => ("undoes", "edit.undo", json!({})),
            60..64 if !self.future.is_empty() => ("redoes", "edit.redo", json!({})),
            _ => return,
        };
        let mut said = params.to_string();
        for id in plain.things.keys() {
            said = said.replace(id.as_str(), &plain.path(id));
        }
        self.does(format!("agent: {command} {said}"));
        let answer = archforge_ui_egui::control::answer(self.h.state_mut(), "engine.execute", &json!({ "command": command, "params": params }));
        self.h.run();
        if let Err(why) = answer {
            assert!(!command.starts_with("edit."), "{why}");
            self.met("the agent is refused");
            return self.agrees();
        }
        let was = std::mem::replace(&mut self.now, Model::read(&self.h));
        if self.now.rows == was.rows {
            return self.agrees();
        }
        match command {
            "edit.undo" => {
                assert!(self.past.pop().as_ref() == Some(&self.now.rows), "undo gives back what was there");
                self.future.push(was.rows);
            }
            "edit.redo" => {
                assert!(self.future.pop().as_ref() == Some(&self.now.rows), "redo gives back what was there");
                self.past.push(was.rows);
            }
            _ => {
                self.past.push(was.rows);
                self.future.clear();
                self.seen.push(self.now.clone());
            }
        }
        self.met(what);
        self.follow(&was.plain);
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
        self.keyboard_follows();
        self.agrees();
    }

    fn ends_the_switch(&mut self, way: &'static str) {
        self.held = None;
        if self.n.under(3) == 0 {
            self.does(format!("{way} is refused"));
            end_hold(&mut self.h, &self.host, if way == "a restore" { "a version not read" } else { "a switch refused" });
            self.met("a switch refused");
            return self.agrees();
        }
        let there = self.n.one(&self.seen).unwrap().rows.clone();
        self.does(format!("{way} takes the model's place"));
        if way == "a restore" {
            restored(&mut self.h, &self.host, there.clone());
        } else {
            other_branch(&mut self.h, &self.host, there.clone());
        }
        self.now = Model::read(&self.h);
        assert!(self.now.rows == there, "the model that was there");
        self.past.clear();
        self.future.clear();
        if self.dialog.take().is_some() {
            assert!(!is_open(&self.h) && self.h.state().canvas.notice.as_deref() != Some(GONE), "it goes without a word");
        }
        self.met(way);
        self.agrees();
    }
}

fn said_off(h: &Window, id: &str) -> bool {
    archforge_ui_egui::testing::said(h, id).is_some_and(|(_, off, _)| off)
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
                (Some(way), _) if walk.dialog.is_none() => walk.ends_the_switch(way),
                (None, 0) if walk.dialog.is_some() => walk.begins_a_switch(),
                (None, 1..13) => walk.agent(),
                _ => walk.person(),
            }
        }
        met = walk.met;
    }
    met
}

const STEPS: [&str; 71] = [
    "Choose owner by key",
    "Choose owner by mouse",
    "Enter on no row",
    "Tab",
    "a click beside",
    "a package that cannot hand it up",
    "a package that hands it up",
    "a restore",
    "a switch refused",
    "adds a class",
    "adds a package",
    "adds a subject",
    "adds a use case",
    "adds an actor",
    "allowed meanwhile",
    "an owner never deleted",
    "an owner that takes it along",
    "another branch",
    "another name in the way of deleting",
    "cancelled by Escape",
    "cancelled by a key on Cancel",
    "cancelled by its button",
    "closed without its use case",
    "inside it",
    "itself",
    "keys for what is behind it",
    "let go where it does nothing",
    "moved by its button",
    "moved by key",
    "moves a class",
    "moves a package",
    "moves a use case",
    "moves an actor",
    "name taken",
    "narrowed by typing",
    "nothing moved, the project is busy",
    "opened by key",
    "opened by mouse",
    "opened from Models",
    "picked by key",
    "picked by mouse",
    "redoes",
    "redone by hand",
    "refused meanwhile",
    "removes a class",
    "removes a diagram",
    "removes a package",
    "removes a subject",
    "removes a use case",
    "renames a class",
    "renames a package",
    "renames a use case",
    "renames the one in the way",
    "shows a use case",
    "the agent acts during the drag",
    "the agent is refused",
    "the explanation follows",
    "the list closed by Escape",
    "the list closed by a click beside",
    "the list opened by key",
    "the list opened by mouse",
    "the owner it has",
    "the owner it has, picked",
    "the owner proposed has another path",
    "the owner proposed is gone",
    "the use case is moved meanwhile",
    "the use case is renamed meanwhile",
    "undoes",
    "undone by hand",
    "walked by keys",
    "widened",
];

#[test]
fn moving_beside_an_agent_moves_what_it_says() {
    let met = walks(1207, 12);
    let never: Vec<&str> = STEPS.into_iter().filter(|step| !met.contains_key(step)).collect();
    assert!(never.is_empty(), "never taken: {never:?} of {met:?}");
}

#[test]
#[ignore = "a long run"]
fn long_run_moving_beside_an_agent() {
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let met = walks(given("LONG_SEED").unwrap_or(973), given("LONG_ROUNDS").unwrap_or(500));
    println!("{met:?}");
}
