use std::collections::{BTreeMap, BTreeSet};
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

#[derive(Debug, Clone, Copy)]
pub(super) struct Kind {
    pub(super) word: &'static str,
    pub(super) key: &'static str,
    pub(super) owner: &'static str,
    list: &'static str,
    width: f64,
    heights: [f64; 2],
}

pub(super) const ACTOR: Kind = Kind { word: "actor", key: "actor", owner: "package", list: "actors", width: 172.0, heights: [107.0, 149.0] };
pub(super) const USE_CASE: Kind = Kind { word: "use-case", key: "use_case", owner: "owner", list: "use_cases", width: 240.0, heights: [92.0, 92.0] };

pub(super) const CLASS: Kind = Kind { word: "class", key: "class", owner: "package", list: "classes", width: 480.0, heights: [400.0, 400.0] };
pub(super) const COMPONENT: Kind =
    Kind { word: "component", key: "component", owner: "package", list: "components", width: 480.0, heights: [400.0, 400.0] };

impl Kind {
    fn all(self, h: &mut Window) -> Vec<Json> {
        let class = match self.word {
            "class" => archforge_uml::CLASS,
            "component" => archforge_uml::COMPONENT,
            word => return agent(h, &format!("uml.{word}.list"), json!({}))[self.list].as_array().unwrap().clone(),
        };
        let store = h.state().session.as_ref().unwrap().doc();
        let id = |o| store.uuid(o).unwrap().to_string();
        let held = |o| store.container(o).unwrap().map(|(holder, _)| id(holder));
        let all = archforge_uml::contexts::all(store).into_iter().filter(|o| store.class_of(*o).unwrap() == class);
        all.map(|o| json!({ "id": id(o), "name": archforge_core::name_of(store, o), "package": held(o) })).collect()
    }

    fn partner(self) -> Kind {
        if self.word == ACTOR.word { USE_CASE } else { ACTOR }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Package {
    name: String,
    parent: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Actor {
    pub(super) name: String,
    pub(super) package: String,
    pub(super) says: String,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Figure {
    node: String,
    pub(super) at: [f64; 4],
}

impl Figure {
    pub(super) fn covers(&self, [x, y]: [f64; 2]) -> bool {
        let [left, top, width, height] = self.at;
        (left..=left + width).contains(&x) && (top..=top + height).contains(&y)
    }

    pub(super) fn covers_in_its_curve(&self, [x, y]: [f64; 2]) -> bool {
        let [left, top, width, height] = self.at;
        let from_middle = |at: f64, start: f64, length: f64| (at - start - length / 2.0) / (length / 2.0);
        from_middle(x, left, width).powi(2) + from_middle(y, top, height).powi(2) <= 1.0
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Plain {
    packages: BTreeMap<String, Package>,
    pub(super) actors: BTreeMap<String, Actor>,
    pub(super) diagrams: BTreeMap<String, String>,
    pub(super) figures: BTreeMap<(String, String), Figure>,
    partners: BTreeMap<(String, String), Figure>,
    associations: BTreeMap<String, [String; 2]>,
    lines: BTreeSet<(String, String)>,
}

impl Plain {
    pub(super) fn of(h: &mut Window, kind: Kind) -> Plain {
        let word = |of: &Json, key: &str| of[key].as_str().unwrap_or_default().to_string();
        let mut plain = Plain::default();
        for p in agent(h, "uml.package.list", json!({}))["packages"].as_array().unwrap() {
            plain.packages.insert(word(p, "id"), Package { name: word(p, "name"), parent: p["parent"].as_str().map(str::to_string) });
        }
        for a in &kind.all(h) {
            let actor = Actor {
                name: word(a, "name"),
                package: a[kind.owner]["id"].as_str().map_or_else(|| word(a, kind.owner), str::to_string),
                says: word(a, "description"),
            };
            assert!(plain.actors.insert(word(a, "id"), actor).is_none(), "one place for an actor: {a}");
        }
        let store = h.state().session.as_ref().unwrap().doc();
        for line in store.alive().filter(|o| store.class_of(*o).ok() == Some(archforge_uml::ASSOCIATION)) {
            let (from, to) = archforge_uml::figures::ends(store, line).unwrap();
            let mut ends = [from, to].map(|end| store.uuid(end).unwrap().to_string());
            ends.sort_by_key(|end| !plain.actors.contains_key(end));
            plain.associations.insert(store.uuid(line).unwrap().to_string(), ends);
        }
        for d in agent(h, "diagram.list", json!({})).as_array().unwrap() {
            let d_id = word(d, "id");
            let shows = agent(h, "diagram.get", json!({ "diagram": d_id }));
            for e in shows["edges"].as_array().unwrap() {
                assert!(plain.lines.insert((d_id.clone(), word(e, "element"))), "one line of an association on a diagram: {e}");
            }
            for n in shows["nodes"].as_array().unwrap() {
                let at = ["x", "y", "width", "height"].map(|key| n[key].as_f64().unwrap());
                let actor = n["element"].as_str().unwrap_or_else(|| panic!("a figure without an actor: {n}")).to_string();
                if PARTNERS.iter().any(|name| n["title"] == *name) {
                    plain.partners.insert((d_id.clone(), actor), Figure { node: word(n, "id"), at });
                    continue;
                }
                assert_eq!(n["title"].as_str(), plain.actors.get(&actor).map(|a| a.name.as_str()), "a figure of an actor that is there: {n}");
                let figure = Figure { node: word(n, "id"), at };
                assert!(plain.figures.insert((d_id.clone(), actor), figure).is_none(), "one figure on a diagram: {n}");
            }
            plain.diagrams.insert(d_id, word(d, "element"));
        }
        plain
    }

    pub(super) fn taken(&self, package: &str, name: &str, but: &str) -> bool {
        self.actors.iter().any(|(id, a)| id != but && a.package == package && a.name.to_lowercase() == name.to_lowercase())
    }

    fn remove(&mut self, actor: &str) {
        self.actors.remove(actor);
        self.figures.retain(|(_, of), _| of != actor);
    }

    fn remove_diagram(&mut self, d: &str) {
        self.diagrams.remove(d);
        self.figures.retain(|(on, _), _| on != d);
        self.partners.retain(|(on, _), _| on != d);
    }

    pub(super) fn on<'a>(&'a self, d: &'a str) -> impl Iterator<Item = (&'a String, &'a Figure)> {
        self.figures.iter().filter(move |((on, _), _)| on == d).map(|((_, actor), figure)| (actor, figure))
    }
}

impl Plain {
    fn settled(mut self) -> Plain {
        self.associations.retain(|_, [end, _]| self.actors.contains_key(end));
        let (associations, figures, partners) = (&self.associations, &self.figures, &self.partners);
        let shown = |d: &String, end: &String| figures.contains_key(&(d.clone(), end.clone())) || partners.contains_key(&(d.clone(), end.clone()));
        self.lines.retain(|(d, line)| associations.get(line).is_some_and(|ends| ends.iter().all(|end| shown(d, end))));
        self
    }

    fn of_both(&self, end: &str, partner: &str) -> Option<&String> {
        self.associations.iter().find(|(_, ends)| ends.each_ref().map(String::as_str) == [end, partner]).map(|(line, _)| line)
    }

    fn figure(&self, d: &str, end: &str) -> Option<&Figure> {
        let key = (d.to_string(), end.to_string());
        self.figures.get(&key).or_else(|| self.partners.get(&key))
    }

    fn joinable(&self, d: &str) -> Vec<(String, String)> {
        let both = |ends: &[String; 2]| ends.iter().all(|end| self.figure(d, end).is_some());
        self.associations.iter().filter(|(_, ends)| both(ends)).map(|(line, _)| (d.to_string(), line.clone())).collect()
    }
}

const PARTNERS: [&str; 2] = ["First partner", "Second partner"];

type Met = BTreeMap<&'static str, u32>;

struct Walk {
    kind: Kind,
    h: Window,
    n: Numbers,
    now: (Plain, Arc<Rows>),
    past: Vec<(Plain, Arc<Rows>)>,
    future: Vec<(Plain, Arc<Rows>)>,
    did: Vec<String>,
    met: Met,
    fresh: usize,
}

impl Walk {
    fn new(kind: Kind, seed: u64) -> Walk {
        let mut h = workspace_harness(ThemeKind::Light, egui::vec2(SIZE.x, 1300.0));
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        let id = |made: Json| made["id"].as_str().unwrap().to_string();
        let services = id(agent(&mut h, "uml.package.add", json!({ "name": "Services" })));
        let loans = id(agent(&mut h, "uml.package.add", json!({ "name": "Loans", "parent": services })));
        agent(&mut h, "uml.package.add", json!({ "name": "Shop" }));
        for package in [&services, &loans] {
            agent(&mut h, &format!("uml.{}.add", kind.word), json!({ (kind.owner): package, "name": "Member" }));
        }
        let d = [&services, &loans]
            .map(|of| id(agent(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": of, "name": "Goals" }))))
            .concat();
        let other = kind.partner();
        let root = agent(&mut h, "uml.package.list", json!({}))["packages"][0]["id"].clone();
        for (name, y) in PARTNERS.into_iter().zip([-160, 560]) {
            let partner = id(agent(&mut h, &format!("uml.{}.add", other.word), json!({ (other.owner): root, "name": name })));
            for d in [&d[..36], &d[36..]] {
                agent(&mut h, "diagram.place", json!({ "diagram": d, "element": partner, "x": 560, "y": y }));
            }
        }
        archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d[..36]).unwrap());
        h.state_mut().state.show_explorer(Explorer::Models);
        h.run();
        let now = (Plain::of(&mut h, kind), rows_now(&h));
        Walk { kind, h, n: Numbers(seed), now, past: Vec::new(), future: Vec::new(), did: Vec::new(), met: Met::new(), fresh: 0 }
    }

    fn one<'a, V>(&mut self, of: &'a BTreeMap<String, V>) -> Option<(&'a String, &'a V)> {
        let n = self.n.under(of.len().max(1));
        of.iter().nth(n)
    }

    fn name(&mut self) -> &'static str {
        NAMES[self.n.under(NAMES.len())]
    }

    fn may(&mut self, command: &str, params: Json) -> Option<Json> {
        let answer = archforge_ui_egui::control::answer(self.h.state_mut(), "engine.execute", &json!({ "command": command, "params": params }));
        self.h.run();
        Some(answer.ok()?["result"].clone())
    }

    fn is(&mut self, what: &'static str, wanted: Plain) {
        let wanted = wanted.settled();
        *self.met.entry(what).or_default() += 1;
        let (is, rows) = (Plain::of(&mut self.h, self.kind), rows_now(&self.h));
        assert_eq!(is, wanted, "{:#?}", self.did);
        if wanted == self.now.0 {
            assert_eq!(rows, self.now.1, "nothing changed: {:#?}", self.did);
        } else {
            self.future.clear();
            self.past.push(std::mem::replace(&mut self.now, (is, rows)));
        }
        self.ruled();
    }

    fn ruled(&mut self) {
        let plain = &self.now.0;
        for (id, a) in &plain.actors {
            assert!(plain.packages.contains_key(&a.package), "{a:?} is in a package that is there: {:#?}", self.did);
            assert!(!plain.taken(&a.package, &a.name, id), "{a:?} shares its name: {:#?}", self.did);
        }
        for (d, actor) in plain.figures.keys() {
            assert!(plain.diagrams.contains_key(d) && plain.actors.contains_key(actor), "{:#?}", self.did);
        }
        let pairs: BTreeSet<&[String; 2]> = plain.associations.values().collect();
        assert_eq!(pairs.len(), plain.associations.len(), "one association for each pair: {:#?}", self.did);
        let Some(d) = self.h.state().canvas.active.map(|d| d.to_string()) else { return };
        for (actor, figure) in plain.on(&d) {
            if in_sight(&self.h, &name_id(&figure.node)) {
                let says = said(&self.h, &name_id(&figure.node)).map(|s| s.0);
                assert_eq!(says.as_ref(), Some(&plain.actors[actor].name), "{:#?}", self.did);
            }
        }
        let drawn = ids(&self.h).iter().filter(|i| i.starts_with("workspace.canvas.node.") && i.ends_with(".name")).count();
        let partners = plain.partners.keys().filter(|(on, _)| *on == d).count();
        assert!(drawn <= plain.on(&d).count() + partners, "no figure but the diagram's: {:#?}", self.did);
        self.drawn(&d);
    }

    fn drawn(&self, d: &str) {
        let (plain, session) = (&self.now.0, self.h.state().session.as_ref().unwrap());
        let store = session.doc();
        let of = |id: &str| store.by_uuid(Uuid::parse(id).unwrap()).unwrap();
        let grid = archforge_shell_api::canvas::grid(store, session.view(), of(d));
        let lines: Vec<&String> = plain.lines.iter().filter(|(on, _)| on == d).map(|(_, line)| line).collect();
        for line in &lines {
            let edge = archforge_diagram::commands::edges_showing(store, of(d), of(line))[0];
            let (source, target) = archforge_diagram::drawable(store, edge).unwrap();
            let [from, to] = [source, target].map(|node| grid.outline(node).unwrap());
            let apart = |a: [f64; 2], b: [f64; 2]| a[0] > b[1] || b[0] > a[1];
            let side = |o: &archforge_diagram::grid::Outline, x: bool| {
                let r = o.body;
                if x { [r.x, r.x + r.width] } else { [r.y, r.y + r.height] }
            };
            if !apart(side(from, true), side(to, true)) && !apart(side(from, false), side(to, false)) {
                continue;
            }
            let route = grid.line(edge).unwrap();
            let canvas = rect_of(&self.h, "workspace.canvas");
            let (origin, zoom) = (canvas.min + self.h.state().canvas.pan, self.h.state().canvas.zoom);
            let line: Vec<egui::Pos2> = route.iter().map(|(x, y)| origin + egui::vec2(*x as f32, *y as f32) * zoom).collect();
            let ends = [source, target].map(|node| store.uuid(node).unwrap().to_string());
            let card = |node: &String| has_id(&self.h, &node_id(node)).then(|| rect_of(&self.h, &node_id(node)));
            let cards: Vec<egui::Rect> = grid.nodes().filter_map(|(n, _)| card(&store.uuid(n).unwrap().to_string())).collect();
            let alone = |at: egui::Rect| canvas.contains_rect(at) && cards.iter().filter(|other| other.intersects(at)).count() == 1;
            if ends.iter().all(|node| card(node).is_some_and(alone)) {
                super::line_ends::meets(&self.h, &line, ends.each_ref().map(String::as_str), &format!("{:#?}", self.did));
            }
        }
        let recorded = ids(&self.h).iter().filter(|i| i.starts_with("workspace.canvas.edge.")).count();
        assert!(recorded <= lines.len(), "no line but the diagram's: {:#?}", self.did);
    }

    fn turn(&mut self, back: bool) {
        let by_key = self.n.under(2) == 0;
        let (from, to) = if back { (&mut self.past, &mut self.future) } else { (&mut self.future, &mut self.past) };
        let Some(then) = from.pop() else { return };
        to.push(std::mem::replace(&mut self.now, then));
        self.did.push(format!("{} by key: {by_key}", if back { "undo" } else { "redo" }));
        if by_key {
            tap(&mut self.h, Key::Escape);
            key(&mut self.h, Key::Z, if back { Modifiers::COMMAND } else { Modifiers::COMMAND | Modifiers::SHIFT });
        } else {
            archforge_ui_egui::control::answer(self.h.state_mut(), if back { "engine.undo" } else { "engine.redo" }, &json!({})).unwrap();
            self.h.run();
        }
        *self.met.entry(if back { "undo" } else { "redo" }).or_default() += 1;
        assert_eq!(Plain::of(&mut self.h, self.kind), self.now.0, "{:#?}", self.did);
        assert_eq!(rows_now(&self.h), self.now.1, "exactly what was there: {:#?}", self.did);
        self.ruled();
    }

    fn agent(&mut self) {
        let mut plain = self.now.0.clone();
        let was = plain.clone();
        let (Some((package, _)), name) = (self.one(&was.packages), self.name()) else { panic!("the root stays") };
        let actor = self.one(&was.actors);
        let diagram = self.one(&was.diagrams).map(|(d, _)| d);
        self.fresh += 1;
        let (fresh, kind) = (self.fresh, self.kind);
        let does = |what: &str| format!("uml.{}.{what}", kind.word);
        match (self.n.under(26), actor, diagram) {
            (18.., Some((id, _)), Some(d)) => self.agent_relates(id, d),
            (0 | 1, ..) => {
                self.did.push(format!("agent adds {name} to {package}"));
                let made = self.may(&does("add"), json!({ (kind.owner): package, "name": name }));
                assert_eq!(made.is_none(), was.taken(package, name, ""), "{:#?}", self.did);
                if let Some(made) = &made {
                    let actor = Actor { name: name.into(), package: package.clone(), says: String::new() };
                    plain.actors.insert(made["id"].as_str().unwrap().into(), actor);
                }
                self.is(if made.is_some() { "add" } else { "add refused" }, plain);
            }
            (2 | 16 | 17, Some((id, a)), _) if a.name != name => {
                self.did.push(format!("agent renames {id} to {name}"));
                let went = self.may(&does("rename"), json!({ (kind.key): id, "name": name })).is_some();
                assert_eq!(!went, was.taken(&a.package, name, id), "{:#?}", self.did);
                if went {
                    plain.actors.get_mut(id).unwrap().name = name.into();
                }
                self.is(if went { "rename" } else { "rename refused" }, plain);
            }
            (3 | 4, Some((id, a)), _) if a.package != *package => {
                self.did.push(format!("agent moves {id} to {package}"));
                let went = self.may(&does("move"), json!({ (kind.key): id, (kind.owner): package })).is_some();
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
                let taken = was.taken(package, name, "");
                let on = if self.n.under(3) == 0 { package } else { d };
                self.did.push(format!("agent adds {name} to {package} and places it on {on}"));
                let steps = json!([
                    { "command": does("add"), "params": { (kind.owner): package, "name": name } },
                    { "command": "diagram.place", "params": { "diagram": on, "element": "$0.id", "x": 40, "y": 60 } },
                ]);
                let batch = json!({ "label": "Agent changes", "steps": steps });
                let went = archforge_ui_egui::control::answer(self.h.state_mut(), "engine.batch", &batch);
                self.h.run();
                assert_eq!(went.is_ok(), !taken && on == d, "{went:?}: {:#?}", self.did);
                if went.is_ok() {
                    let is = Plain::of(&mut self.h, self.kind);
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

    fn placed(&mut self, plain: &mut Plain, d: &str, actor: &str, went: bool, at: Option<[f64; 2]>) {
        let key = (d.to_string(), actor.to_string());
        assert_eq!(went, !plain.figures.contains_key(&key), "{:#?}", self.did);
        if went {
            let figure = Plain::of(&mut self.h, self.kind).figures.remove(&key).unwrap_or_else(|| panic!("no figure: {:#?}", self.did));
            let [x, y, width, height] = figure.at;
            let [least, most] = self.kind.heights;
            assert!(width == self.kind.width && (least..=most).contains(&height), "{figure:?}: {:#?}", self.did);
            assert!(at.is_none_or(|at| at == [x, y]), "{figure:?}: {:#?}", self.did);
            plain.figures.insert(key, figure);
            if at.is_none() {
                plain.lines.extend(plain.joinable(d).into_iter().filter(|(_, line)| plain.associations[line][0] == actor));
            }
        }
    }

    fn agent_relates(&mut self, id: &str, d: &str) {
        let was = self.now.0.clone();
        let mut plain = was.clone();
        let partners: BTreeSet<String> = was.partners.keys().map(|(_, partner)| partner.clone()).collect();
        let (Some(partner), line) = (partners.iter().nth(self.n.under(2)), self.one(&was.associations)) else { return };
        let missing = was.joinable(d).into_iter().find(|line| !was.lines.contains(line));
        match (self.n.under(10), line) {
            (0 | 1, Some((line, _))) => {
                let onto = if self.n.under(2) == 0 { id } else { partner };
                let at = usize::from(onto == partner);
                let mut ends = was.associations[line].clone();
                if ends[at] == onto {
                    return;
                }
                ends[at] = onto.to_string();
                self.did.push(format!("agent moves an end of {line} to {onto}"));
                let end = if (at == 0) == (self.kind.word == ACTOR.word) { "source" } else { "target" };
                let went = self.may("uml.relationship.reconnect", json!({ "relationship": line, "end": end, "class": onto })).is_some();
                assert_eq!(!went, was.of_both(&ends[0], &ends[1]).is_some(), "{:#?}", self.did);
                if went {
                    plain.associations.insert(line.clone(), ends);
                }
                self.is(if went { "reconnect" } else { "reconnect refused" }, plain);
            }
            (2, Some((line, _))) if was.associations.len() > 1 => {
                self.did.push(format!("agent deletes the association {line}"));
                self.may("element.remove", json!({ "ids": [line] })).unwrap();
                plain.associations.remove(line);
                self.is("delete an association", plain);
            }
            (3, _) => {
                self.did.push(format!("agent draws every line on {d}"));
                self.may("diagram.connect-all", json!({ "diagram": d })).unwrap();
                plain.lines.extend(was.joinable(d));
                self.is("connect all", plain);
            }
            (4 | 5, _) if missing.is_some() => {
                let (d, line) = missing.unwrap();
                self.did.push(format!("agent draws the line of {line} on {d}"));
                let [source, target] = was.associations[&line].each_ref().map(|end| was.figure(&d, end).unwrap().node.clone());
                let params = json!({ "diagram": d, "element": line, "source": source, "target": target });
                let turned = json!({ "diagram": d, "element": line, "source": target, "target": source });
                assert!(self.may("diagram.connect", params).or_else(|| self.may("diagram.connect", turned)).is_some(), "{:#?}", self.did);
                plain.lines.insert((d, line));
                self.is("connect", plain);
            }
            (6, _) => {
                let n = self.n.under(was.lines.len().max(1));
                let Some((d, line)) = was.lines.iter().nth(n) else { return };
                self.did.push(format!("agent takes the line of {line} off {d}"));
                let edge = self.edge(d, line);
                self.may("diagram.disconnect", json!({ "edge": edge })).unwrap();
                plain.lines.remove(&(d.clone(), line.clone()));
                self.is("disconnect", plain);
            }
            _ => {
                let [from, to] = if self.n.under(2) == 0 { [id, partner] } else { [partner, id] };
                self.did.push(format!("agent associates {from} with {to}"));
                let made = self.may("uml.association.add", json!({ "from": from, "to": to }));
                assert_eq!(made.is_none(), was.of_both(id, partner).is_some(), "{:#?}", self.did);
                if let Some(made) = &made {
                    plain.associations.insert(made["id"].as_str().unwrap().into(), [id.to_string(), partner.clone()]);
                }
                self.is(if made.is_some() { "associate" } else { "associate refused" }, plain);
            }
        }
    }

    fn edge(&self, d: &str, line: &str) -> String {
        let store = self.h.state().session.as_ref().unwrap().doc();
        let of = |id: &str| store.by_uuid(Uuid::parse(id).unwrap()).unwrap();
        store.uuid(archforge_diagram::commands::edges_showing(store, of(d), of(line))[0]).unwrap().to_string()
    }

    fn clear(&self, d: &str, node: &str) -> Option<egui::Pos2> {
        let plain = &self.now.0;
        let figures = plain.on(d).map(|(_, f)| f).chain(plain.partners.iter().filter(|((on, _), _)| on == d).map(|(_, f)| f));
        let others: Vec<egui::Rect> =
            figures.filter(|f| f.node != node && has_id(&self.h, &node_id(&f.node))).map(|f| rect_of(&self.h, &node_id(&f.node))).collect();
        let card = Some(node_id(node)).filter(|id| has_id(&self.h, id)).map(|id| rect_of(&self.h, &id))?;
        let at = egui::pos2(card.center().x, card.top() + card.height() * 0.45);
        self.free(at).filter(|at| !others.iter().any(|other| other.expand(2.0).contains(*at)))
    }

    fn free(&self, at: egui::Pos2) -> Option<egui::Pos2> {
        let canvas = rect_of(&self.h, "workspace.canvas").shrink(4.0);
        let covered = rect_of(&self.h, "workspace.minimap").contains(at) || at.y > rect_of(&self.h, "workspace.tools.select").top() - 12.0;
        Some(at).filter(|at| canvas.contains(*at) && !covered)
    }

    fn relates(&mut self, d: &str) {
        let view = (self.h.state().canvas.zoom, self.h.state().canvas.pan);
        super::toolbars::press(&mut self.h, "workspace.minimap.fit");
        select(&mut self.h, &[]);
        let lines: Vec<String> = self.now.0.lines.iter().filter(|(on, _)| on == d).map(|(_, line)| line.clone()).collect();
        match (self.n.one(&lines).cloned(), self.n.under(5)) {
            (Some(line), 0) => {
                let mut plain = self.now.0.clone();
                self.did.push(format!("selects the line of {line} and presses Delete"));
                select(&mut self.h, &[&line]);
                self.h.state_mut().canvas.focused = true;
                self.h.state_mut().explorer.focused = false;
                self.h.run();
                tap(&mut self.h, Key::Delete);
                plain.associations.remove(&line);
                self.is("delete a line by the key", plain);
            }
            (Some(line), 1 | 2) => self.moves_an_end(d, &line),
            _ => self.draws(d),
        }
        (self.h.state_mut().canvas.zoom, self.h.state_mut().canvas.pan) = view;
        select(&mut self.h, &[]);
    }

    fn two(&mut self, d: &str) -> Option<[(String, Figure); 2]> {
        let plain = self.now.0.clone();
        let mine: Vec<(String, Figure)> = plain.on(d).map(|(id, f)| (id.clone(), f.clone())).collect();
        let partners: Vec<(String, Figure)> =
            plain.partners.iter().filter(|((on, _), _)| on == d).map(|((_, id), f)| (id.clone(), f.clone())).collect();
        Some([self.n.one(&mine)?.clone(), self.n.one(&partners)?.clone()])
    }

    fn draws(&mut self, d: &str) {
        let (was, Some([(id, figure), (partner, other)])) = (self.now.0.clone(), self.two(d)) else { return };
        let (Some(from), Some(to)) = (self.clear(d, &figure.node), self.clear(d, &other.node)) else { return };
        let (from, to) = if self.n.under(2) == 0 { (from, to) } else { (to, from) };
        self.did.push(format!("draws a line between {id} and {partner} on {d}"));
        super::toolbars::press(&mut self.h, "workspace.tools.relationship");
        drag(&mut self.h, from, to);
        let mut plain = was.clone();
        let there = was.of_both(&id, &partner).cloned();
        let is = Plain::of(&mut self.h, self.kind);
        let line = there.clone().or_else(|| is.associations.keys().find(|line| !was.associations.contains_key(*line)).cloned());
        let line = line.unwrap_or_else(|| panic!("no association: {:?}, {:#?}", self.h.state().canvas.notice, self.did));
        plain.associations.insert(line.clone(), [id, partner]);
        plain.lines.insert((d.to_string(), line.clone()));
        let selection = self.h.state().session.as_ref().unwrap();
        let selected: Vec<String> = selection.view().selection.iter().map(|o| selection.doc().uuid(*o).unwrap().to_string()).collect();
        assert_eq!(selected, [line], "{:#?}", self.did);
        self.is(if there.is_some() { "draw a line again" } else { "draw a line" }, plain);
    }

    fn moves_an_end(&mut self, d: &str, line: &str) {
        let (was, Some([mine, partner])) = (self.now.0.clone(), self.two(d)) else { return };
        let at = self.n.under(2);
        let (onto, figure) = if at == 0 { mine } else { partner };
        let mut ends = was.associations[line].clone();
        let Some(to) = self.clear(d, &figure.node).filter(|_| ends[at] != onto) else { return };
        let node = was.figure(d, &ends[at]).unwrap().node.clone();
        let edge = self.edge(d, line);
        let shows = agent(&mut self.h, "diagram.get", json!({ "diagram": d }));
        let source = shows["edges"].as_array().unwrap().iter().any(|e| e["id"] == *edge && e["source"] == *node);
        select(&mut self.h, &[line]);
        let handles = ["source", "target"].map(|end| format!("workspace.canvas.line-end.{end}"));
        if !handles.iter().all(|id| has_id(&self.h, id)) {
            return;
        }
        let [first, second] = handles.map(|id| rect_of(&self.h, &id).center());
        let (Some(from), true) = (self.free(if source { first } else { second }), first.distance(second) > 20.0) else { return };
        self.did.push(format!("drags the end of {line} at {} to {onto}", ends[at]));
        self.h.state_mut().canvas.notice = None;
        drag(&mut self.h, from, to);
        ends[at] = onto;
        let taken = was.of_both(&ends[0], &ends[1]).is_some();
        assert_eq!(self.h.state().canvas.notice.is_some(), taken, "{:?}: {:#?}", self.h.state().canvas.notice, self.did);
        let mut plain = was.clone();
        if !taken {
            plain.associations.insert(line.to_string(), ends);
        }
        self.is(if taken { "move an end refused" } else { "move an end" }, plain);
    }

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
        if self.n.under(3) == 0 {
            return self.relates(&d);
        }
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
                let on = rect_of(&self.h, &name_id(&figure.node)).center();
                let covers = |f: &Figure| f.node != figure.node && rect_of(&self.h, &node_id(&f.node)).contains(on);
                let partners = was.partners.iter().filter(|((on, _), _)| *on == d).map(|(_, f)| f);
                if was.on(&d).map(|(_, f)| f).chain(partners).any(|f| has_id(&self.h, &node_id(&f.node)) && covers(f)) {
                    return;
                }
                self.did.push("drags the figure".into());
                drag(&mut self.h, on, on + egui::vec2(-70.0, 45.0));
                let to = Plain::of(&mut self.h, self.kind).figures[&key_of].at;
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

    fn show(&mut self, actor: &str) {
        self.h.state_mut().state.show_explorer(Explorer::Models);
        let packages: Vec<Uuid> = self.now.0.packages.keys().map(|p| Uuid::parse(p).unwrap()).collect();
        self.h.state_mut().explorer.expanded.extend(packages);
        select(&mut self.h, &[]);
        assert!(has_id(&self.h, &row(actor)), "its row: {:#?}", self.did);
    }
}

fn walks(kind: Kind, first: u64, rounds: u64) -> Met {
    let mut met = Met::new();
    for seed in first..first + rounds {
        let _again = Seed(seed);
        let mut walk = Walk::new(kind, seed);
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
        assert_eq!(Plain::of(&mut again, kind), walk.now.0, "opened again: {:#?}", walk.did);
        assert_eq!(rows_now(&again), walk.now.1, "opened again: {:#?}", walk.did);
        met = walk.met;
    }
    met
}

const STEPS: [&str; 44] = [
    "add",
    "add a diagram",
    "add a package",
    "add and place",
    "add and place refused",
    "add refused",
    "associate",
    "associate refused",
    "connect",
    "connect all",
    "delete",
    "delete a diagram",
    "delete a line by the key",
    "delete a package",
    "delete a package refused",
    "delete an association",
    "delete by the key",
    "describe",
    "disconnect",
    "drag a figure",
    "drag on again",
    "drag onto a diagram",
    "draw a line",
    "draw a line again",
    "move",
    "move a figure",
    "move an end",
    "move an end refused",
    "move refused",
    "nudge",
    "open a diagram",
    "place",
    "place refused",
    "reconnect",
    "reconnect refused",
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
fn actors_and_use_cases_are_right_after_any_changes() {
    for kind in [ACTOR, USE_CASE] {
        let met = walks(kind, 7400, 24);
        let never: Vec<&str> = STEPS.into_iter().filter(|step| !met.contains_key(step)).collect();
        assert!(never.is_empty(), "{}: never taken: {never:?} of {met:?}", kind.word);
    }
}

fn long_run(kind: Kind) {
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let met = walks(kind, given("LONG_SEED").unwrap_or(1073), given("LONG_ROUNDS").unwrap_or(400));
    println!("{met:?}");
}

#[test]
#[ignore = "a long run"]
fn long_run_actors_after_any_changes() {
    long_run(ACTOR);
}

#[test]
#[ignore = "a long run"]
fn long_run_use_cases_after_any_changes() {
    long_run(USE_CASE);
}
