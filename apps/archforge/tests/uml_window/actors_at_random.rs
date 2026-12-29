//! Actors and their figures at random (AR-1073): a person at the window and an agent add, rename, move,
//! describe, place, move, resize, arrange, take off and delete them, delete packages and diagrams with
//! them, and take steps back and again, in any order. A plain list kept beside the project ([`Plain`]) says
//! what each step does. After each the project holds that and nothing else: every actor is in one package
//! that is there, no two of one name in one package, no figure stands without its actor, a figure moved
//! changes one diagram, and undo gives back exactly what was there. Opened again, all of it is there.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::actor_figures::{in_sight, name_id, node_id, retype};
use super::actors::{agent, row};
use super::beside_an_agent::{Numbers, Seed};
use super::use_case_contexts::{SIZE, reopened, select, tap};
use super::*;
use archforge_mof::Uuid;
use archforge_mof::rows::Rows;
use archforge_shell_api::state::Explorer;
use archforge_ui_egui::testing::said;
use archforge_uml::USE_CASE_DIAGRAM;
use egui::{Key, Modifiers};
use serde_json::{Value as Json, json};

const RENAME: &str = "workspace.canvas.rename";
/// Names of which some are one name for a package, one is of no letters the fonts of a test have, and one
/// takes more lines than a figure shows.
const NAMES: [&str; 7] = [
    "Member",
    "member",
    "Courier",
    "COURIER",
    "会員",
    "Guest",
    "Interlibrary loan coordinator for the partner libraries of the region and their reading rooms",
];

type Window = Harness<'static, Shell>;

#[derive(Debug, Clone, PartialEq)]
struct Package {
    name: String,
    parent: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct Actor {
    name: String,
    package: String,
    says: String,
}

/// A figure: its node and where it stands, `[x, y, width, height]`.
#[derive(Debug, Clone, PartialEq)]
struct Figure {
    node: String,
    at: [f64; 4],
}

/// What the project should hold: the packages, the actors, the diagrams with the package each is of, and the
/// figures by their diagram and their actor. Everything by its id.
#[derive(Debug, Clone, PartialEq, Default)]
struct Plain {
    packages: BTreeMap<String, Package>,
    actors: BTreeMap<String, Actor>,
    diagrams: BTreeMap<String, String>,
    figures: BTreeMap<(String, String), Figure>,
}

impl Plain {
    /// What the project holds, as an agent reads it.
    fn read(h: &mut Window) -> Plain {
        let word = |of: &Json, key: &str| of[key].as_str().unwrap_or_default().to_string();
        let mut plain = Plain::default();
        for p in agent(h, "uml.package.list", json!({}))["packages"].as_array().unwrap() {
            plain.packages.insert(word(p, "id"), Package { name: word(p, "name"), parent: p["parent"].as_str().map(str::to_string) });
        }
        for a in agent(h, "uml.actor.list", json!({}))["actors"].as_array().unwrap() {
            let actor = Actor { name: word(a, "name"), package: word(a, "package"), says: word(a, "description") };
            assert!(plain.actors.insert(word(a, "id"), actor).is_none(), "one place for an actor: {a}");
        }
        for d in agent(h, "diagram.list", json!({})).as_array().unwrap() {
            let d_id = word(d, "id");
            for n in agent(h, "diagram.get", json!({ "diagram": d_id }))["nodes"].as_array().unwrap() {
                let at = ["x", "y", "width", "height"].map(|key| n[key].as_f64().unwrap());
                let actor = n["element"].as_str().unwrap_or_else(|| panic!("a figure without an actor: {n}")).to_string();
                assert_eq!(n["title"].as_str(), plain.actors.get(&actor).map(|a| a.name.as_str()), "a figure of an actor that is there: {n}");
                let figure = Figure { node: word(n, "id"), at };
                assert!(plain.figures.insert((d_id.clone(), actor), figure).is_none(), "one figure on a diagram: {n}");
            }
            plain.diagrams.insert(d_id, word(d, "element"));
        }
        plain
    }

    /// Whether `package` has an actor of `name` in any case other than `but`.
    fn taken(&self, package: &str, name: &str, but: &str) -> bool {
        self.actors.iter().any(|(id, a)| id != but && a.package == package && a.name.to_lowercase() == name.to_lowercase())
    }

    /// Takes the actor away with every figure of it.
    fn remove(&mut self, actor: &str) {
        self.actors.remove(actor);
        self.figures.retain(|(_, of), _| of != actor);
    }

    fn remove_diagram(&mut self, d: &str) {
        self.diagrams.remove(d);
        self.figures.retain(|(on, _), _| on != d);
    }

    /// The figures of the diagram `d`, each with its actor.
    fn on<'a>(&'a self, d: &'a str) -> impl Iterator<Item = (&'a String, &'a Figure)> {
        self.figures.iter().filter(move |((on, _), _)| on == d).map(|((_, actor), figure)| (actor, figure))
    }
}

/// How often each kind of step was taken, by its name.
type Met = BTreeMap<&'static str, u32>;

/// A project under change: the window, the plain list with the rows of the project then, and those before
/// and after the steps to take back and again.
struct Walk {
    h: Window,
    n: Numbers,
    now: (Plain, Arc<Rows>),
    past: Vec<(Plain, Arc<Rows>)>,
    future: Vec<(Plain, Arc<Rows>)>,
    did: Vec<String>,
    met: Met,
    /// A number for each name that no other element is to have.
    fresh: usize,
}

impl Walk {
    /// A project with the packages Services, Loans in it and Shop, an actor in each of the first two, and two
    /// use case diagrams, one of them open.
    fn new(seed: u64) -> Walk {
        let mut h = workspace_harness(ThemeKind::Light, egui::vec2(SIZE.x, 1300.0));
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        let id = |made: Json| made["id"].as_str().unwrap().to_string();
        let services = id(agent(&mut h, "uml.package.add", json!({ "name": "Services" })));
        let loans = id(agent(&mut h, "uml.package.add", json!({ "name": "Loans", "parent": services })));
        agent(&mut h, "uml.package.add", json!({ "name": "Shop" }));
        for package in [&services, &loans] {
            agent(&mut h, "uml.actor.add", json!({ "package": package, "name": "Member" }));
        }
        let d = [&services, &loans]
            .map(|of| id(agent(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": of, "name": "Goals" }))))
            .concat();
        archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d[..36]).unwrap());
        h.state_mut().state.show_explorer(Explorer::Models);
        h.run();
        let now = (Plain::read(&mut h), rows_now(&h));
        Walk { h, n: Numbers(seed), now, past: Vec::new(), future: Vec::new(), did: Vec::new(), met: Met::new(), fresh: 0 }
    }

    fn one<'a, V>(&mut self, of: &'a BTreeMap<String, V>) -> Option<(&'a String, &'a V)> {
        let n = self.n.under(of.len().max(1));
        of.iter().nth(n)
    }

    fn name(&mut self) -> &'static str {
        NAMES[self.n.under(NAMES.len())]
    }

    /// What an agent's command answers, or none where it is refused.
    fn may(&mut self, command: &str, params: Json) -> Option<Json> {
        let answer = archforge_ui_egui::control::answer(self.h.state_mut(), "engine.execute", &json!({ "command": command, "params": params }));
        self.h.run();
        Some(answer.ok()?["result"].clone())
    }

    /// The step `what` is over and should have left `wanted`: the project holds that and nothing else, as
    /// one step to take back, or no step where nothing was to change.
    fn is(&mut self, what: &'static str, wanted: Plain) {
        *self.met.entry(what).or_default() += 1;
        let (is, rows) = (Plain::read(&mut self.h), rows_now(&self.h));
        assert_eq!(is, wanted, "{:#?}", self.did);
        if wanted == self.now.0 {
            assert_eq!(rows, self.now.1, "nothing changed: {:#?}", self.did);
        } else {
            self.future.clear();
            self.past.push(std::mem::replace(&mut self.now, (is, rows)));
        }
        self.ruled();
    }

    /// What holds whatever was done, and that the window shows it.
    fn ruled(&mut self) {
        let plain = &self.now.0;
        for (id, a) in &plain.actors {
            assert!(plain.packages.contains_key(&a.package), "{a:?} is in a package that is there: {:#?}", self.did);
            assert!(!plain.taken(&a.package, &a.name, id), "{a:?} shares its name: {:#?}", self.did);
        }
        for (d, actor) in plain.figures.keys() {
            assert!(plain.diagrams.contains_key(d) && plain.actors.contains_key(actor), "{:#?}", self.did);
        }
        let Some(d) = self.h.state().canvas.active.map(|d| d.to_string()) else { return };
        for (actor, figure) in plain.on(&d) {
            if in_sight(&self.h, &name_id(&figure.node)) {
                let says = said(&self.h, &name_id(&figure.node)).map(|s| s.0);
                assert_eq!(says.as_ref(), Some(&plain.actors[actor].name), "{:#?}", self.did);
            }
        }
        let drawn = ids(&self.h).iter().filter(|i| i.starts_with("workspace.canvas.node.") && i.ends_with(".name")).count();
        assert!(drawn <= plain.on(&d).count(), "no figure but the diagram's: {:#?}", self.did);
    }

    /// Takes a step back, or again, by the keys or by the agent.
    fn turn(&mut self, back: bool) {
        let by_key = self.n.under(2) == 0;
        let (from, to) = if back { (&mut self.past, &mut self.future) } else { (&mut self.future, &mut self.past) };
        let Some(then) = from.pop() else { return };
        to.push(std::mem::replace(&mut self.now, then));
        self.did.push(format!("{} by key: {by_key}", if back { "undo" } else { "redo" }));
        if by_key {
            // The canvas has the keyboard, and no field takes the key for its own text.
            tap(&mut self.h, Key::Escape);
            key(&mut self.h, Key::Z, if back { Modifiers::COMMAND } else { Modifiers::COMMAND | Modifiers::SHIFT });
        } else {
            archforge_ui_egui::control::answer(self.h.state_mut(), if back { "engine.undo" } else { "engine.redo" }, &json!({})).unwrap();
            self.h.run();
        }
        *self.met.entry(if back { "undo" } else { "redo" }).or_default() += 1;
        assert_eq!(Plain::read(&mut self.h), self.now.0, "{:#?}", self.did);
        assert_eq!(rows_now(&self.h), self.now.1, "exactly what was there: {:#?}", self.did);
        self.ruled();
    }

    /// An agent's step.
    fn agent(&mut self) {
        let mut plain = self.now.0.clone();
        let was = plain.clone();
        let (Some((package, _)), name) = (self.one(&was.packages), self.name()) else { panic!("the root stays") };
        let actor = self.one(&was.actors);
        let diagram = self.one(&was.diagrams).map(|(d, _)| d);
        self.fresh += 1;
        let fresh = self.fresh;
        match (self.n.under(18), actor, diagram) {
            (0 | 1, ..) => {
                self.did.push(format!("agent adds {name} to {package}"));
                let made = self.may("uml.actor.add", json!({ "package": package, "name": name }));
                assert_eq!(made.is_none(), was.taken(package, name, ""), "{:#?}", self.did);
                if let Some(made) = &made {
                    let actor = Actor { name: name.into(), package: package.clone(), says: String::new() };
                    plain.actors.insert(made["id"].as_str().unwrap().into(), actor);
                }
                self.is(if made.is_some() { "add" } else { "add refused" }, plain);
            }
            (2 | 16 | 17, Some((id, a)), _) if a.name != name => {
                self.did.push(format!("agent renames {id} to {name}"));
                let went = self.may("uml.actor.rename", json!({ "actor": id, "name": name })).is_some();
                assert_eq!(!went, was.taken(&a.package, name, id), "{:#?}", self.did);
                if went {
                    plain.actors.get_mut(id).unwrap().name = name.into();
                }
                self.is(if went { "rename" } else { "rename refused" }, plain);
            }
            (3 | 4, Some((id, a)), _) if a.package != *package => {
                self.did.push(format!("agent moves {id} to {package}"));
                let went = self.may("uml.actor.move", json!({ "actor": id, "package": package })).is_some();
                assert_eq!(!went, was.taken(package, &a.name, id), "{:#?}", self.did);
                if went {
                    plain.actors.get_mut(id).unwrap().package = package.clone();
                }
                self.is(if went { "move" } else { "move refused" }, plain);
            }
            (5, Some((id, _)), _) => {
                let says = format!("Says {fresh}.");
                self.did.push(format!("agent describes {id}: {says}"));
                self.may("element.describe", json!({ "element": id, "text": says })).unwrap();
                plain.actors.get_mut(id).unwrap().says = says;
                self.is("describe", plain);
            }
            (6 | 7, Some((id, _)), Some(d)) => {
                let (x, y) = (self.n.under(500), self.n.under(400));
                self.did.push(format!("agent places {id} on {d} at {x}, {y}"));
                let made = self.may("diagram.place", json!({ "diagram": d, "element": id, "x": x, "y": y }));
                self.placed(&mut plain, d, id, made.is_some(), Some([x as f64, y as f64]));
                self.is(if made.is_some() { "place" } else { "place refused" }, plain);
            }
            (8 | 9, Some(_), Some(d)) => {
                // Both or neither, in one step.
                let taken = was.taken(package, name, "");
                let on = if self.n.under(3) == 0 { package } else { d };
                self.did.push(format!("agent adds {name} to {package} and places it on {on}"));
                let steps = json!([
                    { "command": "uml.actor.add", "params": { "package": package, "name": name } },
                    { "command": "diagram.place", "params": { "diagram": on, "element": "$0.id", "x": 40, "y": 60 } },
                ]);
                let batch = json!({ "label": "Agent changes", "steps": steps });
                let went = archforge_ui_egui::control::answer(self.h.state_mut(), "engine.batch", &batch);
                self.h.run();
                assert_eq!(went.is_ok(), !taken && on == d, "{went:?}: {:#?}", self.did);
                if went.is_ok() {
                    let is = Plain::read(&mut self.h);
                    let (made, _) = is.actors.iter().find(|(id, _)| !was.actors.contains_key(*id)).unwrap();
                    plain.actors.insert(made.clone(), Actor { name: name.into(), package: package.clone(), says: String::new() });
                    self.placed(&mut plain, d, made, true, Some([40.0, 60.0]));
                }
                self.is(if went.is_ok() { "add and place" } else { "add and place refused" }, plain);
            }
            (10, _, Some(d)) => {
                let Some((id, figure)) = was.on(d).next() else { return };
                let (dx, dy) = (self.n.under(200) as f64 + 1.0, self.n.under(200) as f64 - 100.0);
                self.did.push(format!("agent moves the figure of {id} on {d} by {dx}, {dy}"));
                self.may("diagram.move", json!({ "nodes": [figure.node], "dx": dx, "dy": dy })).unwrap();
                let at = &mut plain.figures.get_mut(&(d.clone(), id.clone())).unwrap().at;
                (at[0], at[1]) = (at[0] + dx, at[1] + dy);
                self.is("move a figure", plain);
            }
            (11, _, Some(d)) => {
                let Some((id, figure)) = was.on(d).next() else { return };
                let (width, height) = (self.n.under(280) as f64 + 20.5, self.n.under(280) as f64 + 20.5);
                self.did.push(format!("agent resizes the figure of {id} on {d} to {width}, {height}"));
                self.may("diagram.resize", json!({ "node": figure.node, "width": width, "height": height })).unwrap();
                let at = &mut plain.figures.get_mut(&(d.clone(), id.clone())).unwrap().at;
                (at[2], at[3]) = (width, height);
                self.is("resize a figure", plain);
            }
            (12, _, Some(d)) => {
                let Some((id, figure)) = was.on(d).next() else { return };
                self.did.push(format!("agent takes {id} off {d}"));
                self.may("diagram.unplace", json!({ "nodes": [figure.node] })).unwrap();
                plain.figures.remove(&(d.clone(), id.clone()));
                self.is("take a figure off", plain);
            }
            (13, Some((id, _)), _) if was.actors.len() > 2 => {
                self.did.push(format!("agent deletes {id}"));
                self.may("element.remove", json!({ "ids": [id] })).unwrap();
                plain.remove(id);
                self.is("delete", plain);
            }
            (14, _, diagram) => {
                if let Some(d) = diagram.filter(|_| was.diagrams.len() > 2) {
                    self.did.push(format!("agent deletes the diagram {d}"));
                    self.may("diagram.remove", json!({ "diagram": d })).unwrap();
                    plain.remove_diagram(d);
                    self.is("delete a diagram", plain);
                } else {
                    self.did.push(format!("agent adds a diagram of {package}"));
                    let of = json!({ "kind": USE_CASE_DIAGRAM, "element": package, "name": format!("Goals {fresh}") });
                    let made = self.may("diagram.add", of).unwrap()["id"].as_str().unwrap().to_string();
                    plain.diagrams.insert(made, package.clone());
                    self.is("add a diagram", plain);
                }
            }
            _ if was.packages.len() < 5 => {
                let name = format!("Area {fresh}");
                self.did.push(format!("agent adds the package {name} to {package}"));
                let made = self.may("uml.package.add", json!({ "name": name, "parent": package })).unwrap()["id"].as_str().unwrap().to_string();
                plain.packages.insert(made, Package { name, parent: Some(package.clone()) });
                self.is("add a package", plain);
            }
            _ => self.delete_package(false),
        }
    }

    /// Notes in `plain` the figure that `went` onto the diagram `d` for `actor`, at `at` where that is known.
    /// Refused is one that is there already and nothing else.
    fn placed(&mut self, plain: &mut Plain, d: &str, actor: &str, went: bool, at: Option<[f64; 2]>) {
        let key = (d.to_string(), actor.to_string());
        assert_eq!(went, !plain.figures.contains_key(&key), "{:#?}", self.did);
        if went {
            let figure = Plain::read(&mut self.h).figures.remove(&key).unwrap_or_else(|| panic!("no figure: {:#?}", self.did));
            let [x, y, width, height] = figure.at;
            assert!(width == 172.0 && (107.0..=149.0).contains(&height), "{figure:?}: {:#?}", self.did);
            assert!(at.is_none_or(|at| at == [x, y]), "{figure:?}: {:#?}", self.did);
            plain.figures.insert(key, figure);
        }
    }

    /// A package that holds others or none goes, by an agent or by Delete in Models: what it holds goes up to the
    /// package around it, its diagrams too, and it stays where two actors would share a name.
    fn delete_package(&mut self, person: bool) {
        let was = self.now.0.clone();
        let inner: BTreeMap<String, Package> = was.packages.clone().into_iter().filter(|(_, p)| p.parent.is_some()).collect();
        let Some((id, Package { parent: Some(up), .. })) = self.one(&inner) else { return };
        self.did.push(format!("deletes the package {id}, a person: {person}"));
        let mut plain = was.clone();
        let clash = was.actors.values().filter(|a| a.package == *id).any(|a| was.taken(up, &a.name, ""));
        if person {
            self.h.state_mut().state.show_explorer(Explorer::Models);
            delete_in_models(&mut self.h, Uuid::parse(id).unwrap());
            if has_id(&self.h, "workspace.explorer.delete.confirm") {
                super::toolbars::press(&mut self.h, "workspace.explorer.delete.confirm");
            }
            if has_id(&self.h, "workspace.explorer.delete.cancel") {
                super::toolbars::press(&mut self.h, "workspace.explorer.delete.cancel");
            }
        } else {
            assert_eq!(self.may("element.remove", json!({ "ids": [id] })).is_none(), clash, "{:#?}", self.did);
        }
        if !clash {
            plain.packages.remove(id);
            plain.packages.values_mut().filter(|p| p.parent.as_ref() == Some(id)).for_each(|p| p.parent = Some(up.clone()));
            plain.actors.values_mut().filter(|a| a.package == *id).for_each(|a| a.package = up.clone());
            plain.diagrams.values_mut().filter(|of| *of == id).for_each(|of| *of = up.clone());
        }
        self.is(if clash { "delete a package refused" } else { "delete a package" }, plain);
    }

    /// A person's step, most of them at a figure of the diagram open: brought into sight by dropping its actor
    /// on it again, or placed so.
    fn person(&mut self) {
        let was = self.now.0.clone();
        let mut plain = was.clone();
        let open = self.h.state().canvas.active.map(|d| d.to_string()).filter(|d| was.diagrams.contains_key(d));
        let Some(d) = open.filter(|_| self.n.under(6) > 0) else {
            let Some((d, _)) = self.one(&was.diagrams) else { return };
            self.did.push(format!("opens {d}"));
            archforge_ui_egui::canvas::open(self.h.state_mut(), Uuid::parse(d).unwrap());
            self.h.run_steps(3);
            return self.is("open a diagram", plain);
        };
        let Some((id, actor)) = self.one(&was.actors) else { return };
        self.show(id);
        let key_of = (d.clone(), id.clone());
        let there = was.figures.get(&key_of).cloned();
        self.did.push(format!("drags {id} onto {d}"));
        let canvas = rect_of(&self.h, "workspace.canvas");
        let to = canvas.center() + egui::vec2(self.n.under(300) as f32 - 150.0, self.n.under(300) as f32 - 150.0);
        let from = rect_of(&self.h, &row(id)).center();
        drag(&mut self.h, from, to);
        self.h.run_steps(2);
        self.placed(&mut plain, &d, id, there.is_none(), None);
        self.is(if there.is_none() { "drag onto a diagram" } else { "drag on again" }, plain.clone());
        let figure = plain.figures[&key_of].clone();
        if there.is_none() {
            return;
        }
        assert!(in_sight(&self.h, &name_id(&figure.node)) || figure.at[3] > 200.0, "brought into sight: {:#?}", self.did);
        self.h.state_mut().canvas.focused = true;
        self.h.state_mut().explorer.focused = false;
        self.h.run();
        match self.n.under(7) {
            0 | 1 => {
                let name = self.name();
                self.did.push(format!("types {name:?} with F2"));
                tap(&mut self.h, Key::F2);
                self.h.run_steps(2);
                assert!(has_id(&self.h, RENAME), "{:#?}", self.did);
                retype(&mut self.h, name);
                tap(&mut self.h, Key::Enter);
                let taken = was.taken(&actor.package, name, id);
                assert_eq!(has_id(&self.h, RENAME), taken, "a name refused stays open: {:#?}", self.did);
                if taken {
                    tap(&mut self.h, Key::Escape);
                } else {
                    plain.actors.get_mut(id).unwrap().name = name.into();
                }
                self.is(if taken { "type a name refused" } else { "type a name" }, plain);
            }
            2 => {
                self.did.push("presses the right arrow".into());
                tap(&mut self.h, Key::ArrowRight);
                plain.figures.get_mut(&key_of).unwrap().at[0] += 1.0;
                self.is("nudge", plain);
            }
            3 => {
                // Only one that no other lies on can be taken by its name.
                let on = rect_of(&self.h, &name_id(&figure.node)).center();
                let covers = |f: &Figure| f.node != figure.node && rect_of(&self.h, &node_id(&f.node)).contains(on);
                if was.on(&d).any(|(_, f)| has_id(&self.h, &node_id(&f.node)) && covers(f)) {
                    return;
                }
                self.did.push("drags the figure".into());
                drag(&mut self.h, on, on + egui::vec2(-70.0, 45.0));
                let to = Plain::read(&mut self.h).figures[&key_of].at;
                // It may come to rest in line with another.
                let off = (to[0] - figure.at[0] + 70.0).abs().max((to[1] - figure.at[1] - 45.0).abs());
                assert!(off <= 8.0 && to[2..] == figure.at[2..], "{to:?} from {figure:?}: {:#?}", self.did);
                plain.figures.get_mut(&key_of).unwrap().at = to;
                self.is("drag a figure", plain);
            }
            4 => {
                self.did.push("presses Delete".into());
                tap(&mut self.h, Key::Delete);
                plain.figures.remove(&key_of);
                self.is("take off by the key", plain);
            }
            5 if was.actors.len() > 2 => {
                self.did.push("presses Shift+Delete and confirms".into());
                key(&mut self.h, Key::Delete, Modifiers::SHIFT);
                super::toolbars::press(&mut self.h, "workspace.explorer.delete.confirm");
                plain.remove(id);
                self.is("delete by the key", plain);
            }
            _ => self.delete_package(true),
        }
    }

    /// Unfolds Models so that the row of `actor` shows.
    fn show(&mut self, actor: &str) {
        self.h.state_mut().state.show_explorer(Explorer::Models);
        let packages: Vec<Uuid> = self.now.0.packages.keys().map(|p| Uuid::parse(p).unwrap()).collect();
        self.h.state_mut().explorer.expanded.extend(packages);
        select(&mut self.h, &[]);
        assert!(has_id(&self.h, &row(actor)), "its row: {:#?}", self.did);
    }
}

/// `rounds` walks of 40 steps from the seed `first` on, each project opened again at its end.
fn walks(first: u64, rounds: u64) -> Met {
    let mut met = Met::new();
    for seed in first..first + rounds {
        let _again = Seed(seed);
        let mut walk = Walk::new(seed);
        walk.met = met;
        for _ in 0..40 {
            match walk.n.under(10) {
                0 | 1 => walk.turn(true),
                2 | 3 => walk.turn(false),
                4..7 => walk.person(),
                _ => walk.agent(),
            }
        }
        let mut again = reopened(&walk.h);
        assert_eq!(Plain::read(&mut again), walk.now.0, "opened again: {:#?}", walk.did);
        assert_eq!(rows_now(&again), walk.now.1, "opened again: {:#?}", walk.did);
        met = walk.met;
    }
    met
}

/// Every kind of step that a walk takes, those refused among them.
const STEPS: [&str; 31] = [
    "add",
    "add a diagram",
    "add a package",
    "add and place",
    "add and place refused",
    "add refused",
    "delete",
    "delete a diagram",
    "delete a package",
    "delete a package refused",
    "delete by the key",
    "describe",
    "drag a figure",
    "drag on again",
    "drag onto a diagram",
    "move",
    "move a figure",
    "move refused",
    "nudge",
    "open a diagram",
    "place",
    "place refused",
    "redo",
    "rename",
    "rename refused",
    "resize a figure",
    "take a figure off",
    "take off by the key",
    "type a name",
    "type a name refused",
    "undo",
];

#[test]
fn actors_are_right_after_any_changes() {
    let met = walks(1073, 20);
    let never: Vec<&str> = STEPS.into_iter().filter(|step| !met.contains_key(step)).collect();
    assert!(never.is_empty(), "never taken: {never:?} of {met:?}");
}

/// The walks of [`actors_are_right_after_any_changes`], many more of them and others every night.
#[test]
#[ignore = "a long run"]
fn long_run_actors_after_any_changes() {
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let met = walks(given("LONG_SEED").unwrap_or(1073), given("LONG_ROUNDS").unwrap_or(400));
    println!("{met:?}");
}
