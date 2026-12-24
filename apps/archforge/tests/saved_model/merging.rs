//! Two people's branches of one project, merged in Dolt in both directions. What either added is
//! there, what either removed is gone, an order one of them gave stays, and what cannot stand
//! together is refused, by the table named here, and changes nothing. Every step is one of the app's
//! own commands, an undo or a redo, a version saved, or an earlier version restored.
//!
//! The numbers in front of the pairs are those of the table of cases this was built from (AR-995).

use archforge_mof::claims::Key;
use archforge_mof::places::{ListRule, Mark, Rank};
use archforge_mof::schema::Junction;
use archforge_mof::{ClassId, Obj, PropId};
use archforge_uml::{class, enumeration, package};

use super::*;

mod resting;
pub(super) mod same_step;

/// One person's work on a branch of `project`: the open session, and every version saved so far.
pub(super) struct Line<'a> {
    project: &'a Project,
    schema: &'a ModelSchema,
    pub(super) branch: String,
    pub(super) s: Session,
    pub(super) versions: Vec<rows::Rows>,
    /// What this line made, by the name it was given: `$name` stands for its id in a later step.
    made: BTreeMap<String, String>,
    ids: u64,
}

fn save() -> Edit {
    ("save", Json::Null)
}

fn undo() -> Edit {
    ("undo", Json::Null)
}

fn redo() -> Edit {
    ("redo", Json::Null)
}

/// Knows what is named `name` in the element `of`, which no step that is asked of the line answers,
/// by the name `as_`.
fn find(of: Json, name: &str, as_: &str) -> Edit {
    ("find", json!({ "in": of, "name": name, "as": as_ }))
}

/// The id of the element named `name` that the element `of` owns.
fn named_in(st: &Store, of: &str, name: &str) -> String {
    let of = st.by_uuid(Uuid::parse(of).unwrap()).unwrap();
    let there = |x: &Obj| archforge_core::name_of(st, *x) == name && st.container(*x).unwrap().is_some_and(|(owner, _)| owner == of);
    st.uuid(st.alive().find(there).unwrap_or_else(|| panic!("nothing is named {name} there"))).unwrap().to_string()
}

/// Restores the version `n`, counted from the project's first, 0.
fn restore(n: usize) -> Edit {
    ("restore", json!(n))
}

impl<'a> Line<'a> {
    /// A branch of its own from `from`, whose newest version is the last of `versions`, opened.
    pub(super) fn new(project: &'a Project, schema: &'a ModelSchema, branch: &str, from: &str, versions: &[rows::Rows], start: u64) -> Line<'a> {
        project.run_on_branch(from, &format!("CALL DOLT_BRANCH('{branch}', '{from}')")).unwrap();
        let s = archforge_notations::NOTATIONS.session_from_rows(versions.last().unwrap(), ids(start)).unwrap();
        Line { project, schema, branch: branch.into(), s, versions: versions.to_vec(), made: BTreeMap::new(), ids: start }
    }

    fn on_branch<T>(&self, f: impl FnOnce(&Project) -> T) -> T {
        self.project.set_current_branch(SafeBranch::typed(&self.branch).unwrap());
        let out = f(self.project);
        self.project.set_current_branch(SafeBranch::default());
        out
    }

    /// Saves a version when there is anything to save; what is saved reads back row by row.
    pub(super) fn save(&mut self) {
        let rows = rows_of(self.s.doc(), self.schema);
        let saved = self.on_branch(|p| {
            p.write_model(self.schema, &rows).unwrap();
            let read = p.read_model(self.schema).unwrap();
            let (read, rows) = (sorted(&read), sorted(&rows));
            assert!(read == rows, "{}: what is written reads back: {}", self.branch, apart(self.schema, &rows, &read));
            p.commit("A version").unwrap()
        });
        if saved {
            self.versions.push(rows);
        }
    }

    /// Restores the version `n` in the steps the app takes: a version in which nothing differs is not
    /// restored, unsaved work is kept as a version, and the version's rows are written, made a version
    /// and opened as they read back, without the undo steps. That the app takes them is its own test's
    /// to show (`a_version_the_app_restores_merges_as_what_it_holds`). Whether it was restored.
    pub(super) fn restore(&mut self, n: usize) -> bool {
        let (now, version) = (rows_of(self.s.doc(), self.schema), self.versions[n].clone());
        if archforge_notations::differences::classified(&archforge_notations::NOTATIONS, &now, &version, |_| {}).unwrap().is_empty() {
            return false;
        }
        self.save();
        let read = self.on_branch(|p| {
            p.write_model(self.schema, &version).unwrap();
            assert!(p.commit("Restored").unwrap(), "{}: what differs makes a version", self.branch);
            p.read_model(self.schema).unwrap()
        });
        assert!(sorted(&read) == sorted(&version), "{}: the version reads back as it was", self.branch);
        self.versions.push(version);
        self.ids += 1 << 16;
        self.s = archforge_notations::NOTATIONS.session_from_rows(&read, ids(self.ids)).unwrap();
        true
    }

    fn filled(&self, p: &Json) -> Json {
        match p {
            Json::String(name) if name.starts_with('$') => json!(self.made[&name[1..]]),
            Json::Array(all) => all.iter().map(|p| self.filled(p)).collect(),
            Json::Object(fields) => Json::Object(fields.iter().map(|(key, p)| (key.clone(), self.filled(p))).collect()),
            _ => p.clone(),
        }
    }

    fn does(&mut self, (command, p): &Edit) {
        match *command {
            "save" => self.save(),
            "restore" => _ = self.restore(p.as_u64().unwrap() as usize),
            "by hand" => self.by_hand(&self.filled(p)),
            "find" => {
                let p = self.filled(p);
                let of = |key: &str| p[key].as_str().unwrap().to_string();
                let found = named_in(self.s.doc(), &of("in"), &of("name"));
                self.made.insert(of("as"), found);
            }
            _ => {
                let mut p = self.filled(p);
                // What has no name of its own is known by `as`.
                let name = p.as_object_mut().and_then(|p| p.remove("as")).or_else(|| p.get("name").cloned());
                let (id, changed) = self.watched(|s| match *command {
                    "undo" => s.undo().map(|_| String::new()).unwrap(),
                    "redo" => s.redo().map(|_| String::new()).unwrap(),
                    "convert" => converted(s, p.clone()),
                    _ => made(s, &(command, p.clone())),
                });
                assert!(changed, "{command} {p} changes nothing, so its pair tells nothing");
                if let (Some(name), false) = (name.as_ref().and_then(Json::as_str), id.is_empty()) {
                    self.made.insert(name.to_string(), id);
                }
            }
        }
    }

    /// Gives an element another `name` or puts it into another package, `to`, which its commands refuse.
    /// The session goes on without the steps made so far.
    fn by_hand(&mut self, p: &Json) {
        self.ids += 1 << 16;
        let empty = archforge_notations::NOTATIONS.store(ids(self.ids)).unwrap();
        let (now, schema) = (rows_of(self.s.doc(), self.schema), self.schema);
        let mut st = rows::restore_into_empty(empty, &now, schema.tables(), &schema.junctions()).unwrap();
        let of = |st: &Store, key: &str| p[key].as_str().map(|id| st.by_uuid(Uuid::parse(id).unwrap()).unwrap());
        st.transaction(|st| {
            let element = of(st, "element").unwrap();
            if let Some(name) = p["name"].as_str() {
                st.set(element, archforge_uml::named_element::NAME, Value::str(name))?;
            }
            if let Some(to) = of(st, "to") {
                st.push(to, package::PACKAGED_ELEMENT, Value::Ref(element))?;
            }
            Ok(())
        })
        .unwrap();
        self.s = archforge_notations::NOTATIONS.session_from_rows(&rows_of(&st, schema), ids(self.ids + (1 << 15))).unwrap();
    }

    /// Does `step`, and checks that each list decided as a whole in which it changed anything, at any
    /// depth, has another mark; what `step` gives, and whether it changed the model.
    pub(super) fn watched<T>(&mut self, step: impl FnOnce(&mut Session) -> T) -> (T, bool) {
        let was = rows_of(self.s.doc(), self.schema);
        let done = step(&mut self.s);
        let now = rows_of(self.s.doc(), self.schema);
        let changed = was != now;
        if changed && let Some(list) = Read::new(self.schema, &was).unmarked(&Read::new(self.schema, &now)) {
            panic!("{}: what is inside a {} changed and its mark did not", self.branch, self.schema.junctions()[list].name);
        }
        (done, changed)
    }
}

/// Converts a relationship as its preview says it would.
fn converted(s: &mut Session, mut p: Json) -> String {
    let preview = s.execute("uml.relationship.convert.preview", &p).unwrap_or_else(|e| panic!("{p}: {e}")).value;
    p["token"] = preview["token"].clone();
    run(s, "uml.relationship.convert.apply", p)
}

/// The app's commands as edits, each element by its name in `o`, or by `$name` when the line made it.
struct Do<'a>(&'a Named);

impl Do<'_> {
    fn id(&self, name: &str) -> Json {
        if name.is_empty() || name.starts_with('$') { json!(name) } else { json!(self.0[name]) }
    }

    fn ids(&self, names: &[&str]) -> Json {
        names.iter().map(|name| self.id(name)).collect()
    }

    fn attribute(&self, class: &str, name: &str) -> Edit {
        self.typed(class, name, "")
    }

    fn typed(&self, class: &str, name: &str, ty: &str) -> Edit {
        ("uml.attribute.add", json!({ "class": self.id(class), "name": name, "type": ty }))
    }

    fn attribute_to(&self, attribute: &str, at: usize) -> Edit {
        ("uml.attribute.move", json!({ "attribute": self.id(attribute), "at": at }))
    }

    fn attribute_set(&self, attribute: &str, what: &str, value: &str) -> Edit {
        let mut p = json!({ "attribute": self.id(attribute) });
        p[what] = json!(value);
        ("uml.attribute.set", p)
    }

    fn remove(&self, what: &str) -> Edit {
        ("element.remove", json!({ "ids": [self.id(what)] }))
    }

    fn class(&self, package: &str, name: &str) -> Edit {
        ("uml.class.add", json!({ "package": self.id(package), "name": name }))
    }

    fn class_to(&self, class: &str, package: &str) -> Edit {
        ("uml.class.move", json!({ "class": self.id(class), "package": self.id(package) }))
    }

    fn class_named(&self, class: &str, name: &str) -> Edit {
        ("uml.class.rename", json!({ "class": self.id(class), "name": name }))
    }

    fn package(&self, parent: &str, name: &str) -> Edit {
        ("uml.package.add", json!({ "parent": self.id(parent), "name": name }))
    }

    fn package_to(&self, package: &str, to: &str) -> Edit {
        ("uml.package.move", json!({ "package": self.id(package), "to": self.id(to) }))
    }

    fn package_named(&self, package: &str, name: &str) -> Edit {
        ("uml.package.rename", json!({ "package": self.id(package), "name": name }))
    }

    fn primitive(&self, package: &str, name: &str) -> Edit {
        ("uml.primitive-type.add", json!({ "package": self.id(package), "name": name }))
    }

    fn primitive_to(&self, primitive: &str, package: &str) -> Edit {
        ("uml.primitive-type.move", json!({ "primitive_type": self.id(primitive), "package": self.id(package) }))
    }

    fn primitive_named(&self, primitive: &str, name: &str) -> Edit {
        ("uml.primitive-type.rename", json!({ "primitive_type": self.id(primitive), "name": name }))
    }

    fn owner(&self, classifier: &str, owner: &str) -> Edit {
        ("uml.classifier.set-owner", json!({ "classifier": self.id(classifier), "owner": self.id(owner) }))
    }

    fn object(&self, package: &str, name: &str) -> Edit {
        ("uml.object.add", json!({ "package": self.id(package), "name": name }))
    }

    fn object_to(&self, object: &str, package: &str) -> Edit {
        ("uml.object.move", json!({ "object": self.id(object), "package": self.id(package) }))
    }

    fn object_named(&self, object: &str, name: &str) -> Edit {
        ("uml.object.rename", json!({ "object": self.id(object), "name": name }))
    }

    fn slot(&self, object: &str, feature: &str, values: Json) -> Edit {
        ("uml.slot.set", json!({ "object": self.id(object), "feature": feature, "values": values }))
    }

    fn literal(&self, name: &str) -> Edit {
        ("uml.literal.add", json!({ "enumeration": self.id("Colour"), "name": name }))
    }

    fn operation(&self, owner: &str, name: &str) -> Edit {
        ("uml.operation.add", json!({ "class": self.id(owner), "name": name }))
    }

    fn parameters(&self, operation: &str, names: &[&str]) -> Edit {
        let parameters: Vec<Json> = names.iter().map(|name| json!({ "name": name })).collect();
        ("uml.operation.set", json!({ "operation": self.id(operation), "name": operation, "parameters": parameters }))
    }

    fn general(&self, specific: &str, general: &str) -> Edit {
        ("uml.generalization.add", json!({ "specific": self.id(specific), "general": self.id(general) }))
    }

    fn depends(&self, client: &str, supplier: &str) -> Edit {
        ("uml.dependency.add", json!({ "client": self.id(client), "supplier": self.id(supplier) }))
    }

    fn stereotype(&self, element: &str) -> Edit {
        ("uml.stereotype.apply", json!({ "element": self.id(element), "stereotype": self.id("Entity") }))
    }

    fn grades(&self, values: &[&str]) -> Edit {
        let p = json!({ "element": self.id("Graded"), "stereotype": self.id("Rated"), "property": "grades", "values": values });
        ("uml.stereotype.set-value", p)
    }

    fn describe(&self, element: &str, text: &str) -> Edit {
        ("element.describe", json!({ "element": self.id(element), "text": text }))
    }

    fn skill(&self, subject: &str, name: &str) -> Edit {
        ("skill.add", json!({ "subject": self.id(subject), "name": name, "description": "How", "body": "So." }))
    }

    fn diagram(&self, of: &str, name: &str) -> Edit {
        ("diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": self.id(of), "name": name }))
    }

    fn drop_diagram(&self, diagram: &str) -> Edit {
        ("diagram.remove", json!({ "diagram": self.id(diagram) }))
    }

    fn retype(&self, diagram: &str, ty: &str) -> Edit {
        ("diagram.set-type", json!({ "diagram": self.id(diagram), "type": ty }))
    }

    fn values_shown(&self, diagram: &str) -> Edit {
        ("uml.stereotype.show-values", json!({ "diagram": self.id(diagram), "show": true }))
    }

    fn place(&self, diagram: &str, element: &str, x: f64) -> Edit {
        ("diagram.place", json!({ "diagram": self.id(diagram), "element": self.id(element), "x": x, "y": 400.0 }))
    }

    fn table(&self, name: &str) -> Edit {
        ("er.entity.add", json!({ "schema": self.id("shop"), "name": name }))
    }

    fn column(&self, table: &str, name: &str) -> Edit {
        ("er.attribute.add", json!({ "entity": self.id(table), "name": name, "type": "TEXT" }))
    }

    fn sizes(&self, literals: &[&str]) -> Edit {
        ("er.enum.set", json!({ "enum": self.id("size"), "name": "size", "literals": literals }))
    }

    fn index(&self, columns: &[&str]) -> Edit {
        let columns: Vec<Json> = columns.iter().map(|column| json!({ "attribute": self.id(column) })).collect();
        ("er.index.set", json!({ "index": self.id("ix"), "columns": columns, "name": "ix" }))
    }

    fn unique(&self, columns: &[&str]) -> Edit {
        ("er.unique.set", json!({ "unique": self.id("uq"), "columns": self.ids(columns), "name": "uq", "nulls_distinct": true }))
    }

    fn key(&self, columns: &[&str]) -> Edit {
        ("er.primary-key.set", json!({ "entity": self.id("wide"), "columns": self.ids(columns), "name": "" }))
    }
}

/// The model most pairs start from: the workshop, a class of five attributes and two operations, an
/// enumeration, a data type, an object with values of both, an association of three ends, a
/// stereotype with a property, a wide table with a key, an index and a unique constraint, a line on
/// a diagram, and what has no name.
pub(super) fn crowd() -> (Session, Named) {
    let (mut s, mut o) = workshop();
    let mut make = |o: &mut Named, name: &'static str, edit: Edit| {
        let id = made(&mut s, &edit);
        if !name.is_empty() {
            o.insert(name, id);
        }
    };
    let edit = Do(&o.clone()).class("R", "List");
    make(&mut o, "List", edit);
    for name in ["a1", "a2", "a3", "a4", "a5"] {
        let edit = Do(&o).attribute("List", name);
        make(&mut o, name, edit);
    }
    for name in ["f", "g"] {
        let edit = Do(&o).operation("List", name);
        make(&mut o, name, edit);
        let edit = Do(&o).parameters(name, &["p", "q"]);
        make(&mut o, "", edit);
    }
    let of = |o: &Named, command: &'static str, name: &str| (command, json!({ "package": o["R"], "name": name }));
    let edit = of(&o, "uml.enumeration.add", "Colour");
    make(&mut o, "Colour", edit);
    for name in ["red", "green"] {
        let edit = Do(&o).literal(name);
        make(&mut o, name, edit);
    }
    for name in ["Money", "Pocket"] {
        let edit = of(&o, "uml.data-type.add", name);
        make(&mut o, name, edit);
    }
    for (name, of, ty, many) in [
        ("amount", "Money", "Integer", ""),
        ("currency", "Money", "String", ""),
        ("held", "Pocket", "Money", "*"),
        ("marks", "List", "Integer", "*"),
        ("prices", "List", "Money", "*"),
        ("pockets", "List", "Pocket", "*"),
    ] {
        let ty = if o.contains_key(ty) { o[ty].clone() } else { ty.to_string() };
        let edit = ("uml.attribute.add", json!({ "class": o[of], "name": name, "type": ty, "multiplicity": many }));
        make(&mut o, name, edit);
    }
    let edit = ("uml.object.add", json!({ "package": o["R"], "name": "stock", "classifiers": [o["List"]] }));
    make(&mut o, "stock", edit);
    let money = |amount: &str| json!({ "fields": { "amount": amount, "currency": "EUR" } });
    let pocket = json!({ "fields": { "held": [money("1"), money("2")] } });
    for (feature, values) in [("marks", json!(["1", "2"])), ("prices", json!([money("1"), money("2")])), ("pockets", json!([pocket]))] {
        let edit = Do(&o).slot("stock", feature, values);
        make(&mut o, "", edit);
    }
    let edit = ("uml.association.add-nary", json!({ "classes": [o["A"], o["B"], o["C"]], "name": "meet" }));
    make(&mut o, "meet", edit);
    let edit = ("uml.stereotype.add", json!({ "profile": o["Applied"], "name": "Rated", "extends": ["Class"] }));
    make(&mut o, "Rated", edit);
    let edit = ("uml.attribute.add", json!({ "class": o["Rated"], "name": "grades", "type": "Integer", "multiplicity": "*" }));
    make(&mut o, "", edit);
    let edit = Do(&o).class("R", "Graded");
    make(&mut o, "Graded", edit);
    let edit = ("uml.stereotype.apply", json!({ "element": o["Graded"], "stereotype": o["Rated"] }));
    make(&mut o, "", edit);
    let edit = Do(&o).grades(&["1", "2"]);
    make(&mut o, "", edit);
    let edit = ("uml.template-binding.add", json!({ "bound": o["B"], "template": o["Pair"], "arguments": { "T": o["C"], "V": o["D"] } }));
    make(&mut o, "binding", edit);
    let edit = ("er.enum.add", json!({ "schema": o["shop"], "name": "size", "literals": ["s", "m"] }));
    make(&mut o, "size", edit);
    let edit = Do(&o).table("wide");
    make(&mut o, "wide", edit);
    for name in ["c1", "c2", "c3", "c4"] {
        let edit = Do(&o).column("wide", name);
        make(&mut o, name, edit);
    }
    let edit = ("er.attribute.add", json!({ "entity": o["wide"], "name": "c5", "type": "BIGINT" }));
    make(&mut o, "c5", edit);
    let edit = Do(&o).key(&["c1"]);
    make(&mut o, "", edit);
    for (name, command) in [("ix", "er.index.add"), ("uq", "er.unique.add")] {
        let edit = (command, json!({ "entity": o["wide"], "columns": Do(&o).ids(&["c1", "c2", "c3"]), "name": name }));
        make(&mut o, name, edit);
    }
    let line = json!({ "diagram": o["Objects"], "source": o["seen A"], "target": o["seen B"], "element": o["knows"] });
    make(&mut o, "line", ("diagram.connect", line));
    let edit = Do(&o).class("R", "Loose");
    make(&mut o, "Loose", edit);
    for (class, name) in [("Loose", "l1"), ("A", "weight")] {
        let edit = Do(&o).attribute(class, name);
        make(&mut o, "", edit);
    }
    // An object and an association class without a name, and a diagram of a package of its own.
    let edit = Do(&o).object("R", "");
    make(&mut o, "nobody", edit);
    let edit = ("uml.association-class.add", json!({ "name": "", "from": o["Moves"], "to": o["Graded"] }));
    make(&mut o, "joined", edit);
    let edit = Do(&o).package("", "Shown");
    make(&mut o, "Shown", edit);
    let edit = Do(&o).diagram("Shown", "Only");
    make(&mut o, "Only", edit);
    (s, o)
}

/// The crowd with what has four parts in an order: `has`, an association of A and B whose first end has
/// the qualifiers p, r, s and t, and the class Many with as many template parameters. The qualifiers are
/// known as `p` and so on, the parameters as `P` and so on.
pub(super) fn ordered() -> (Session, Named) {
    let (mut s, mut o) = crowd();
    let has = made(&mut s, &("uml.association.add", json!({ "from": o["A"], "to": o["B"], "name": "has" })));
    let many = made(&mut s, &Do(&o).class("R", "Many"));
    for (name, parameter) in [("p", "P"), ("r", "R of Many"), ("s", "S"), ("t", "T")] {
        o.insert(name, made(&mut s, &("uml.qualifier.add", json!({ "association": has, "end": 0, "name": name }))));
        let p = json!({ "classifier": many, "name": parameter, "kind": "class" });
        o.insert(parameter, made(&mut s, &("uml.template-parameter.add", p)));
    }
    o.extend([("has", has), ("Many", many)]);
    (s, o)
}

/// What a pair of branches comes to.
enum Want {
    /// Refused in both directions; this table is among those that stop it.
    Refused(&'static str),
    /// Merged, with these lists read as these names, and these findings.
    Clean(Vec<(Json, PropId, &'static str)>, Vec<&'static str>),
    /// Merged without a finding, with this many elements of these classes, and no diagram shows an
    /// element by two lines.
    Count(Vec<(ClassId, usize)>),
}

/// Merged, with nothing further to say than what every merge must keep.
fn clean() -> Want {
    Want::Clean(vec![], vec![])
}

fn reads(owner: Json, list: PropId, names: &'static str) -> Want {
    Want::Clean(vec![(owner, list, names)], vec![])
}

/// What it is, what the version both start from does first, and what each of the two does.
type Pair = (&'static str, Vec<Edit>, [Vec<Edit>; 2], Want);

/// Runs `pairs` against one project that starts as `all`, each both ways, and says all that fail.
fn hold(name: &str, (s, _): &(Session, Named), pairs: &[Pair]) {
    let env = Env::new(name);
    let schema = schema();
    let first = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Merging", &first);
    let failed: Vec<String> = pairs
        .iter()
        .enumerate()
        .filter_map(|(n, pair)| come_to(&project, &schema, &first, n, pair).err().map(|why| format!("{}: {why}", pair.0)))
        .collect();
    project.close().unwrap();
    assert!(failed.is_empty(), "{} of {} pairs:\n{}", failed.len(), pairs.len(), failed.join("\n"));
}

/// Makes the two branches of `pair` and merges them; what is not as it says, if anything.
fn come_to(project: &Project, schema: &ModelSchema, first: &rows::Rows, n: usize, (_, common, edits, want): &Pair) -> Result<(), String> {
    let start = (n as u64 + 1) << 32;
    let mut shared = Line::new(project, schema, &format!("shared-{n}"), "main", std::slice::from_ref(first), start);
    common.iter().for_each(|edit| shared.does(edit));
    shared.save();
    let mut lines = [("one", 1 << 28), ("other", 1 << 29)].map(|(side, more)| {
        let mut line = Line::new(project, schema, &format!("{side}-{n}"), &shared.branch, &shared.versions, start + more);
        line.made.clone_from(&shared.made);
        line
    });
    // One goes on in the session that saved the common version: its undo reaches behind it.
    std::mem::swap(&mut lines[0].s, &mut shared.s);
    for (line, edits) in lines.iter_mut().zip(edits) {
        edits.iter().for_each(|edit| line.does(edit));
        line.save();
    }
    let branches = [lines[0].branch.as_str(), lines[1].branch.as_str()];
    let sides = [&lines[0].versions, &lines[1].versions].map(|versions| versions.last().unwrap());
    let stopped = || [(0, 1), (1, 0)].map(|(into, from)| stops(project, branches[into], branches[from]));
    let found = joined(project, schema, &Base::One(shared.versions.last().unwrap().clone()), sides, branches)?;
    let none = (Vec::new(), Vec::new());
    let (lists, findings, mut found) = match (want, found) {
        (Want::Refused(table), None) => {
            let by_it = stopped().iter().all(|(conflicts, missing)| conflicts.union(missing).any(|t| t == table));
            return if by_it { Ok(()) } else { Err(format!("not refused by {table}: {:?}", stopped())) };
        }
        (Want::Refused(_), Some(_)) => return Err("merged".into()),
        (Want::Clean(..) | Want::Count(_), None) => return Err(format!("refused: {:?}", stopped())),
        (Want::Clean(lists, findings), Some(found)) => (lists, findings, found),
        (Want::Count(counts), Some(found)) => {
            let st = found.session.doc();
            for (class, n) in counts {
                let there = st.alive().filter(|o| st.class_of(*o) == Ok(*class)).count();
                if there != *n {
                    return Err(format!("{there} of {}, not {n}", st.universe().class(*class).unwrap().name));
                }
            }
            let mut lines = BTreeSet::new();
            for line in st.alive().filter(|o| st.class_of(*o) == Ok(archforge_diagram::EDGE)) {
                let shows = st.get(line, archforge_diagram::edge::ELEMENT).unwrap().as_ref();
                let on = st.container(line).unwrap().map(|(diagram, _)| diagram);
                if shows.is_some() && !lines.insert((on, shows)) {
                    return Err("a diagram shows one element by two lines".into());
                }
            }
            (&none.0, &none.1, found)
        }
    };
    if found.findings != *findings {
        return Err(format!("found {:?}", found.findings));
    }
    for (owner, list, names) in lists {
        let owner = owner.as_str().unwrap();
        let st = found.session.doc();
        let name = |o: Obj| match st.class_of(o) {
            Ok(archforge_uml::CLASSIFIER_TEMPLATE_PARAMETER) => archforge_uml::templates::parameter_name(st, o),
            _ => archforge_core::name_of(st, o),
        };
        let said = |v: &Value| v.as_ref().map_or_else(|| v.as_str().unwrap_or_default().to_string(), name);
        let listed = st.list(st.by_uuid(Uuid::parse(owner).unwrap()).unwrap(), *list).unwrap();
        let read = listed.iter().map(said).collect::<Vec<_>>().join(" ");
        if read != *names {
            return Err(format!("reads {read:?}"));
        }
    }
    // The merged project goes on.
    run(&mut found.session, "uml.package.add", json!({ "name": "Afterwards" }));
    project.set_current_branch(SafeBranch::typed(&format!("{}-takes-{}", branches[0], branches[1])).unwrap());
    let rows = rows_of(found.session.doc(), schema);
    project.write_model(schema, &rows).unwrap();
    assert!(project.commit("Afterwards").unwrap());
    let again = archforge_notations::NOTATIONS.session_from_rows(&project.read_model(schema).unwrap(), ids(1 << 60)).unwrap();
    project.set_current_branch(SafeBranch::default());
    if sorted(&rows_of(again.doc(), schema)) == sorted(&rows) { Ok(()) } else { Err("saved and opened again it is another".into()) }
}

/// A clean merge: its rows, the model opened from them, and the codes of what is found in it.
pub(super) struct Joined {
    pub(super) rows: rows::Rows,
    session: Session,
    findings: Vec<&'static str>,
}

/// Merges the two `branches` in both directions: none when both are refused. Where they are clean,
/// both give one result, which keeps what every merge must ([`kept`]) and opens as it is stored:
/// nothing in it is mended, and written again it leaves nothing unsaved. So every digest, claim,
/// anchor and rest is the one a fresh write of the model gives. A primitive type is a built-in one
/// only when it was one on either side, and every extension is in its stereotype's profile.
pub(super) fn joined(
    project: &Project,
    schema: &ModelSchema,
    base: &Base,
    sides: [&rows::Rows; 2],
    branches: [&str; 2],
) -> Result<Option<Joined>, String> {
    let [one, other] = branches;
    let (rows, mirrored) = match [(one, other), (other, one)].map(|(into, from)| merged(project, schema, into, from)) {
        [Ok(rows), Ok(mirrored)] => (rows, mirrored),
        [Err(_), Err(_)] => return Ok(None),
        [Ok(_), Err(e)] | [Err(e), Ok(_)] => return Err(format!("only one way is refused: {e}")),
    };
    let sound = |holds: bool, why: &str| if holds { Ok(()) } else { Err(why.to_string()) };
    sound(rows == mirrored, "the two ways differ")?;
    kept(schema, base, sides, &rows)?;
    let opened =
        archforge_notations::NOTATIONS.session_from_rows_diagnosed(&rows, ids(1 << 59), |_| {}).map_err(|e| format!("does not open: {e}"))?;
    sound(rows_of(opened.session.doc(), schema) == rows, "something was mended as it opened")?;
    let builtin = |rows: &rows::Rows| {
        let s = archforge_notations::NOTATIONS.session_from_rows(rows, ids(1 << 58)).unwrap();
        let st = s.doc();
        st.alive().filter(|o| archforge_uml::members::is_built_in(st, *o)).map(|o| st.uuid(o).unwrap()).collect::<BTreeSet<_>>()
    };
    let ([mut known, more], now) = (sides.map(builtin), builtin(&rows));
    known.extend(more);
    sound(now.is_subset(&known), "a type of the person's own became a built-in one")?;
    sound(extensions_with_their_stereotypes(opened.session.doc()), "an extension is in another profile than its stereotype")?;
    for (into, from) in [(one, other), (other, one)] {
        project.set_current_branch(SafeBranch::typed(&format!("{into}-takes-{from}")).unwrap());
        project.write_model(schema, &rows).map_err(|e| format!("cannot be written: {e}"))?;
        let stale = project.has_unsaved().unwrap();
        project.set_current_branch(SafeBranch::default());
        sound(!stale, "what is stored of an element is not what it is")?;
    }
    Ok(Some(Joined { rows, session: opened.session, findings: opened.problems.iter().map(|p| p.code).collect() }))
}

/// Whether every extension is owned by what owns its stereotype.
fn extensions_with_their_stereotypes(st: &Store) -> bool {
    let owner = |x: Obj| st.container(x).unwrap().map(|(owner, _)| owner);
    let named = |x: Obj, by: PropId| st.get(x, by).unwrap().as_ref();
    st.alive().filter(|x| st.class_of(*x) == Ok(archforge_uml::EXTENSION)).all(|x| {
        let stereotype = named(x, archforge_uml::extension::OWNED_END).and_then(|end| named(end, archforge_uml::extension_end::TYPE));
        stereotype.is_some_and(|stereotype| owner(stereotype) == owner(x))
    })
}

/// Whether an entry of a list is an element under a fixed id ([`Store::create_once`]).
fn made_once(entry: &str) -> bool {
    entry.strip_prefix("Id(Uuid(").is_some_and(|id| id.as_bytes()[14] == b'8')
}

/// What becomes of a thing that was `was` where a merge takes `one` and `other`: what the side that
/// changed it made of it, and none where both did, differently. Where what both come from has no one
/// state of the thing, `was` is none, and both sides must have it alike.
fn together<T: PartialEq>(was: Option<T>, one: T, other: T) -> Option<T> {
    if one == other || was.as_ref() == Some(&one) {
        Some(other)
    } else if was.as_ref() == Some(&other) {
        Some(one)
    } else {
        None
    }
}

/// What the two sides of a merge come from.
#[derive(Debug, PartialEq)]
pub(super) enum Base<T = rows::Rows> {
    /// One version, or what two come to without a clash.
    One(T),
    /// Two versions that clash, or three and more, and what each two of them come from: the first and the
    /// second, the first and the third, and so on.
    Several(Vec<T>, Vec<Base<T>>),
}

impl Base {
    /// Whether it is two versions that clash.
    pub(super) fn clashes(&self) -> bool {
        matches!(self, Base::Several(all, _) if all.len() == 2)
    }

    fn read(&self, schema: &ModelSchema) -> Base<Read> {
        match self {
            Base::One(rows) => Base::One(Read::new(schema, rows)),
            Base::Several(all, from) => {
                Base::Several(all.iter().map(|rows| Read::new(schema, rows)).collect(), from.iter().map(|base| base.read(schema)).collect())
            }
        }
    }
}

impl Base<Read> {
    /// The versions themselves, without what they come from.
    fn versions(&self) -> &[Read] {
        match self {
            Base::One(read) => std::slice::from_ref(read),
            Base::Several(all, _) => all,
        }
    }

    /// Adds every list one of the versions has or has a mark of, or one they come from.
    fn lists(&self, all: &mut BTreeSet<(usize, Uuid)>) {
        all.extend(self.versions().iter().flat_map(Read::known));
        if let Base::Several(_, from) = self {
            from.iter().for_each(|base| base.lists(all));
        }
    }

    /// What `say` says of a thing in the version whose state of it both sides come from: of several, the
    /// one that wins against each of the others, merged with it. None where two of them clash on the thing,
    /// or where none wins.
    fn says<T: PartialEq>(&self, say: &dyn Fn(&Read) -> T) -> Option<T> {
        let (all, from) = match self {
            Base::One(read) => return Some(say(read)),
            Base::Several(all, from) => (all, from),
        };
        let said: Vec<T> = all.iter().map(say).collect();
        let pairs = (0..said.len()).flat_map(|one| (one + 1..said.len()).map(move |other| [one, other]));
        let mut loses = BTreeSet::new();
        for (two, from) in pairs.zip(from) {
            let was = from.says(say);
            let merge = together(was.as_ref(), &said[two[0]], &said[two[1]])?;
            loses.extend(two.into_iter().filter(|n| said[*n] != *merge));
        }
        said.into_iter().enumerate().find(|(n, _)| !loses.contains(n)).map(|(_, said)| said)
    }

    /// What there is to say of the element `id` in what both sides come from; none where that has no one
    /// state of it, as something of it has none.
    fn said_of(&self, id: &Uuid) -> Option<BTreeMap<Thing, String>> {
        let things: BTreeSet<Thing> = self.versions().iter().flat_map(|read| read.said_of(id).into_keys()).collect();
        let mut out = BTreeMap::new();
        for thing in things {
            if let Some(said) = self.says(&|read| read.said_of(id).remove(&thing))? {
                out.insert(thing, said);
            }
        }
        Some(out)
    }
}

/// What a clean merge of two versions that come from `base` must keep, read from the rows alone.
///
/// * Every element and every entry of a tag that either added is there, and none that either removed.
///   Nothing is removed that the other changed.
/// * An element is where the one who moved it put it, at the place it has there, and each of its cells is as
///   the one who changed it left it; no two changed one differently. So is every mark, that of an empty
///   list too. What is stored by its owner and its name is not moved by one and renamed by the other.
/// * Where one gave a list no other order, the other's order stands, and where both gave it the same
///   one, that does. A list decided as a whole is, with all inside its entries, as the one who changed
///   it left it, and no two changed it differently.
///   An element that went and was made again under its fixed id is a new one, and no mark says that it
///   stands elsewhere now: where it stands among the others is held to nothing.
/// * The entries of every list stand in the order of their ranks, and in one decided as a whole the ranks
///   are the positions ([`in_place`]).
///
/// Where the versions both come from clash on something of an element, or none of three has the last word,
/// nothing says what the element was. Then a merge is taken only if both sides have all of it alike by now.
fn kept(schema: &ModelSchema, base: &Base, sides: [&rows::Rows; 2], merged: &rows::Rows) -> Result<(), String> {
    for (rows, whose) in [(sides[0], "the one side"), (sides[1], "the other side"), (merged, "the merge")] {
        in_place(schema, rows).map_err(|why| format!("{whose}: {why}"))?;
    }
    let base = base.read(schema);
    let [one, other, merged] = [sides[0], sides[1], merged].map(|rows| Read::new(schema, rows));
    let gone_or_new = |of: &dyn Fn(&Read, &(Uuid, Uuid)) -> bool, all: BTreeSet<(Uuid, Uuid)>, what: &str| {
        all.iter().try_for_each(|e| {
            let [one, other, got] = [&one, &other, &merged].map(|read| of(read, e));
            match (together(base.says(&|read| of(read, e)), one, other), got) {
                (Some(want), got) if want == got => Ok(()),
                (_, false) => Err(format!("{what} {e:?} was lost")),
                _ if one || other => Err(format!("{what} {e:?} came back")),
                _ => Err(format!("{what} {e:?} came from neither")),
            }
        })
    };
    let all = |of: &dyn Fn(&Read) -> Vec<(Uuid, Uuid)>| [&one, &other, &merged].into_iter().flat_map(of).collect::<BTreeSet<_>>();
    gone_or_new(&|read, (id, _)| read.cells.contains_key(id), all(&|read| read.cells.keys().map(|id| (*id, *id)).collect()), "the element")?;
    gone_or_new(&|read, entry| read.tagged.contains(entry), all(&|read| read.tagged.iter().copied().collect()), "the entry of a tag")?;
    for id in one.cells.keys().chain(other.cells.keys()).collect::<BTreeSet<_>>() {
        let sides = [&one, &other].map(|side| side.said_of(id));
        if sides[0] == sides[1] {
            continue;
        }
        let Some(was) = base.said_of(id) else {
            return Err(format!("{id} has no one state both sides come from, and they do not have it alike"));
        };
        if merged.cells.contains_key(id) {
            continue;
        }
        // One of them removed it. What the other has no more went with it all the same.
        for (thing, said) in [&one, &other].iter().zip(&sides).filter(|(side, _)| side.cells.contains_key(id)).flat_map(|(_, said)| said) {
            if was.get(thing) != Some(said) {
                return Err(format!("{id} was removed and what the other changed of it lost: its {}", thing.0));
            }
        }
    }
    let same = |id: &Uuid, what: &str, say: &dyn Fn(&Read) -> Option<String>| {
        let [one, other, got] = [&one, &other, &merged].map(say);
        match together(base.says(say), one.clone(), other.clone()) {
            Some(want) if want == got => Ok(()),
            Some(want) => Err(format!("{id} is {what} {got:?}, not {want:?}")),
            None => Err(format!("{id} is {what} {got:?}, where one has {one:?} and the other {other:?}")),
        }
    };
    merged.cells.keys().try_for_each(|id| same(id, "held by", &|read| read.holders.get(id).map(|holder| format!("{holder:?}"))))?;
    merged.cells.keys().try_for_each(|id| same(id, "by its owner and name", &|read| read.owner_and_name(id)))?;
    for (id, cells) in &merged.cells {
        for (n, got) in cells.iter().enumerate() {
            let cell = |read: &Read| read.cells.get(id).map(|cells| cells[n].clone());
            let [one, other] = [&one, &other].map(cell);
            match together(base.says(&cell), one.clone(), other.clone()) {
                None => return Err(format!("two different changes of cell {n} of {id} merged: {one:?} and {other:?}")),
                Some(want) if want.as_ref() == Some(got) => {}
                Some(want) => return Err(format!("cell {n} of {id} is {got}, not {want:?}")),
            }
        }
    }
    if together(base.says(&|read| read.tree), one.tree, other.tree) != Some(merged.tree) {
        return Err(format!("the mark of who owns whom is {:?}, where one has {:?} and the other {:?}", merged.tree, one.tree, other.tree));
    }
    let mut held: BTreeSet<_> = [&one, &other, &merged].into_iter().flat_map(Read::known).collect();
    base.lists(&mut held);
    for list in held.iter().filter(|(_, owner)| merged.cells.contains_key(owner)) {
        let entries = |read: &Read| read.lists.get(list).cloned().unwrap_or_default();
        let alike = |a: &[String], b: &[String], of: &dyn Fn(&str) -> bool| {
            let common = |all: &[String], in_: &[String]| all.iter().filter(|e| of(e) && in_.contains(e)).cloned().collect::<Vec<_>>();
            common(a, b) == common(b, a)
        };
        let got = entries(&merged);
        let marked = base.says(&|read| read.mark(*list));
        let alike_by_now = one.mark(*list) == other.mark(*list);
        match together(marked, one.mark(*list), other.mark(*list)) {
            None => return Err(format!("two different orders of {list:?} merged")),
            Some(want) if want == merged.mark(*list) => {}
            Some(want) => return Err(format!("the mark of {list:?} is {:?}, not {want:?}", merged.mark(*list))),
        }
        for (mine, theirs) in [(&one, &other), (&other, &one)] {
            if Some(theirs.mark(*list)) != marked && !alike_by_now {
                continue;
            }
            // Made again where a side has the mark that was there and the entry under another rank, or
            // both have a new one and the entry two ranks.
            let rank = |read: &Read, entry: &str| read.ranks.get(&(list.0, list.1, entry.to_string())).cloned();
            let again = |entry: &str| {
                let was = base.says(&|read| rank(read, entry)).flatten();
                let Some(was) = was.filter(|_| made_once(entry)) else { return false };
                let made = |side: &Read| Some(side.mark(*list)) == marked && rank(side, entry).is_some_and(|now| now != was);
                let since = alike_by_now && Some(mine.mark(*list)) != marked && rank(mine, entry) != rank(theirs, entry);
                made(mine) || made(theirs) || since
            };
            let [mine, theirs] = [mine, theirs].map(entries);
            if !alike(&got, &mine, &|entry| !again(entry)) {
                return Err(format!("the order of {list:?} changed: {got:?} from {mine:?}, where the other made {theirs:?}"));
            }
        }
        if merged.whole.contains(&list.0) {
            let deep = |read: &Read| read.deep(*list);
            match together(base.says(&deep), deep(&one), deep(&other)) {
                None => return Err(format!("two different changes of {list:?} merged")),
                Some(want) if want == deep(&merged) => {}
                Some(_) => return Err(format!("{list:?} is as neither left it")),
            }
        }
    }
    merged.cells.keys().try_for_each(|id| same(id, "at the place", &|read| read.placed.get(id).cloned()))
}

/// Whether the entries of every list of `rows` that owns them stand in the order of their ranks, and in a
/// list decided as a whole each has the rank of its position: then one order has one set of ranks, and two
/// that say the same of a list have the same rows of it.
fn in_place(schema: &ModelSchema, rows: &rows::Rows) -> Result<(), String> {
    let rules = archforge_notations::NOTATIONS.list_rules();
    for ((junction, entries), ranks) in schema.junctions().iter().zip(&rows.junctions).zip(&rows.order.ranks) {
        let mut last: Option<(Uuid, &Rank, Uuid)> = None;
        for ((owner, at, entry), rank) in entries.iter().zip(ranks) {
            let rows::Cell::Id(entry) = entry else { return Err(format!("a rank in {} is of no element", junction.name)) };
            if rules.of(junction.prop) == ListRule::Whole && *rank != Rank::at(*at as usize) {
                return Err(format!("the entry {at} of {} of {owner} has the rank {rank:?}, not that of its position", junction.name));
            }
            if last.is_some_and(|(of, before, id)| of == *owner && archforge_mof::places::before((before, id), (rank, *entry)).is_ge()) {
                return Err(format!("the entry {at} of {} of {owner} does not stand where its rank says", junction.name));
            }
            last = Some((*owner, rank, *entry));
        }
    }
    Ok(())
}

/// Two versions that clash and come from `from`.
fn clash(one: &rows::Rows, other: &rows::Rows, from: &rows::Rows) -> Base {
    Base::Several(vec![one.clone(), other.clone()], vec![Base::One(from.clone())])
}

/// The check above sees a merge that loses the order both branches gave a list, with one version they
/// both come from and with two that clash, whichever of the two has the order as it was before them, or
/// neither.
#[test]
fn a_merge_that_loses_an_order_both_have_is_found() {
    let schema = schema();
    let (s, o) = crowd();
    let first = rows_of(s.doc(), &schema);
    let to = |at: usize| super::crossed::edited(&schema, &first, &[("er.attribute.move", json!({ "attribute": o["c3"], "to": at }))], 1 << 40);
    let (moved, elsewhere) = (to(0), to(1));
    let mut bases = vec![Base::One(first.clone())];
    for from in [&first, &moved, &elsewhere] {
        bases.extend([clash(&moved, &first, from), clash(&first, &moved, from)]);
    }
    // Its marks are right, or they would be what is found.
    let mut lost = first.clone();
    lost.order.marks.clone_from(&moved.order.marks);
    for base in bases {
        assert_eq!(kept(&schema, &base, [&moved, &moved], &moved), Ok(()));
        let why = kept(&schema, &base, [&moved, &moved], &lost).unwrap_err();
        assert!(why.starts_with("the order of"), "{why}");
    }
}

/// The check above sees a merge that takes away what the other side changed: its name, its place among the
/// others, what holds it, or the order of a list it has. So it does where one of two versions that clash
/// had it away already and the other had changed it, and the side that has it still has it as it was before
/// both. Where both versions had changed it, each in its way, the element has no one state, so a merge that
/// takes it away from a side that has it as one of them is found as well.
#[test]
fn a_merge_that_takes_away_what_the_other_changed_is_found() {
    let schema = schema();
    let (s, o) = crowd();
    let first = rows_of(s.doc(), &schema);
    let of = |edit: Edit| super::crossed::edited(&schema, &first, &[edit], 1 << 40);
    let renamed = |to: &str| ("er.attribute.rename", json!({ "attribute": o["t1 more"], "name": to }));
    let moved = |what: &str, to: usize| ("er.attribute.move", json!({ "attribute": o[what], "to": to }));
    let held = |by: &str| ("uml.class.move", json!({ "class": o["Loose"], "package": o[by] }));
    for (what, id, changed, otherwise) in [
        ("cells", "t1 more", renamed("Else"), renamed("Other")),
        ("place", "c3", moved("c3", 0), moved("c3", 1)),
        ("holder", "Loose", held("Q"), held("P")),
        ("lists", "wide", moved("c3", 0), moved("c3", 1)),
    ] {
        let gone = of(("element.remove", json!({ "ids": [o[id]] })));
        let [changed, otherwise] = [changed, otherwise].map(of);
        assert!(changed != first && otherwise != first, "{what}");
        assert_eq!(kept(&schema, &Base::One(first.clone()), [&first, &gone], &gone), Ok(()), "{what}");
        let lost = format!("what the other changed of it lost: its {what}");
        let unsettled = "and they do not have it alike";
        for (base, side, says) in [
            (Base::One(first.clone()), &changed, &lost[..]),
            (clash(&changed, &gone, &first), &first, "was lost"),
            (clash(&gone, &changed, &first), &first, "was lost"),
            (clash(&changed, &otherwise, &first), &changed, unsettled),
            (clash(&otherwise, &changed, &first), &changed, unsettled),
        ] {
            for sides in [[side, &gone], [&gone, side]] {
                let why = kept(&schema, &base, sides, &gone).unwrap_err();
                assert!(why.ends_with(says), "{what}: {why}");
            }
        }
    }
}

/// The check above holds a merge to what the versions both sides come from say together, where those clash
/// on something. What one of them had changed is changed, so a side that has the old name again has
/// renamed the class, and a merge that takes the other's is found. What both had changed has no one state:
/// the sides must have it alike, and a merge that takes either one's is found. So it is with the names of
/// a class, its place, what holds it and the order of its owner's list, whichever of the two comes first.
#[test]
fn a_merge_that_picks_one_of_two_versions_that_clash_is_found() {
    let schema = schema();
    let (mut s, mut o) = crowd();
    o.insert("S", made(&mut s, &("uml.package.add", json!({ "name": "S" }))));
    let old = rows_of(s.doc(), &schema);
    let of = |edit: Edit| super::crossed::edited(&schema, &old, &[edit], 1 << 40);
    let renamed = |to: &str| ("uml.class.rename", json!({ "class": o["Loose"], "name": to }));
    let moved = |to: usize| ("er.attribute.move", json!({ "attribute": o["c4"], "to": to }));
    let held = |by: &str| ("uml.class.move", json!({ "class": o["Loose"], "package": o[by] }));
    for (what, [red, blue, green]) in [
        ("name", [renamed("Red"), renamed("Blue"), renamed("Green")]),
        ("order", [moved(0), moved(1), moved(2)]),
        ("holder", [held("Q"), held("P"), held("S")]),
    ] {
        let [red, blue, green] = [red, blue, green].map(of);
        assert!([&red, &blue, &green].iter().all(|rows| **rows != old), "{what}");
        for base in [clash(&red, &blue, &old), clash(&blue, &red, &old)] {
            for sides in [[&red, &blue], [&blue, &red], [&old, &red], [&green, &blue]] {
                for picked in sides {
                    assert!(kept(&schema, &base, sides, picked).is_err(), "{what}: neither says what it was");
                }
            }
            for both in [&red, &green, &old] {
                assert_eq!(kept(&schema, &base, [both, both], both), Ok(()), "{what}: alike on both sides");
            }
        }
        for base in [clash(&red, &old, &old), clash(&old, &red, &old)] {
            for (one, other, wanted) in [(&red, &green, &green), (&old, &red, &old), (&red, &red, &red)] {
                for sides in [[one, other], [other, one]] {
                    assert_eq!(kept(&schema, &base, sides, wanted), Ok(()), "{what}: the one that changed it since");
                    for picked in sides.into_iter().filter(|side| *side != wanted) {
                        assert!(kept(&schema, &base, sides, picked).is_err(), "{what}: the change since is lost");
                    }
                }
            }
        }
    }
}

/// The check above sees a merge that has the lists right and says less of them than it must: the old mark of
/// a list one side gave another order, or of who owns whom after one side moved a class, so that a third
/// branch's other order would be taken; what one side added at another place than it gave it, beside the
/// other's order; and ranks in a list decided as a whole that are not the positions.
#[test]
fn a_merge_that_keeps_an_old_mark_or_moves_what_was_added_is_found() {
    let schema = schema();
    let (s, o) = ordered();
    let first = rows_of(s.doc(), &schema);
    let of = |edits: &[Edit]| super::crossed::edited(&schema, &first, edits, 1 << 40);
    let base = Base::One(first.clone());
    let renamed = || ("er.attribute.rename", json!({ "attribute": o["c4"], "name": "new" }));
    let to_front = || ("er.attribute.move", json!({ "attribute": o["c4"], "to": 0 }));
    let held = || ("uml.class.move", json!({ "class": o["Loose"], "package": o["Q"] }));
    let taken = |sides: [&rows::Rows; 2], merged: &rows::Rows| {
        let [one, other] = [sides, [sides[1], sides[0]]].map(|sides| kept(&schema, &base, sides, merged));
        assert_eq!(one.is_ok(), other.is_ok(), "whichever side is which: {one:?} and {other:?}");
        one
    };
    let found = |sides: [&rows::Rows; 2], merged: &rows::Rows, says: &str| {
        let why = taken(sides, merged).unwrap_err();
        assert!(why.contains(says), "{why}");
    };
    let (name, order, class) = (of(&[renamed()]), of(&[to_front()]), of(&[held()]));
    let ordered = of(&[renamed(), to_front()]);
    assert_eq!(taken([&name, &order], &ordered), Ok(()));
    let mut old = ordered.clone();
    old.order.marks.clone_from(&first.order.marks);
    assert!(old != ordered);
    found([&name, &order], &old, "the mark of (");
    let moved = of(&[renamed(), held()]);
    assert_eq!(taken([&name, &class], &moved), Ok(()));
    let mut old = moved.clone();
    old.order.tree = first.order.tree;
    assert!(old != moved);
    found([&name, &class], &old, "the mark of who owns whom");

    let add = || ("er.attribute.add", json!({ "entity": o["wide"], "name": "x", "type": "BIGINT" }));
    let added = of(&[add()]);
    let both = of(&[add(), to_front()]);
    assert_eq!(taken([&added, &order], &both), Ok(()));
    let mut s = archforge_notations::NOTATIONS.session_from_rows(&both, ids(1 << 41)).unwrap();
    let x = named_in(s.doc(), &o["wide"], "x");
    make(&mut s, &[("er.attribute.move", json!({ "attribute": x, "to": 0 }))]);
    let mut elsewhere = rows_of(s.doc(), &schema);
    elsewhere.order.marks.clone_from(&both.order.marks);
    found([&added, &order], &elsewhere, "at the place");

    let of_qualifiers = schema.junctions().iter().position(|j| j.prop == archforge_uml::property::QUALIFIER).unwrap();
    let mut other_ranks = first.clone();
    for (at, rank) in other_ranks.order.ranks[of_qualifiers].iter_mut().enumerate() {
        *rank = Rank::at(at + 1);
    }
    found([&other_ranks, &other_ranks], &other_ranks, "not that of its position");
}

/// The check above sees a merge that loses the mark of a list that is empty again, as after a description
/// one side gave and took back, and one that has a class moved by one side and renamed by the other, which
/// Dolt refuses.
#[test]
fn a_merge_that_loses_an_empty_list_s_mark_or_mixes_a_move_and_a_name_is_found() {
    let schema = schema();
    let (s, o) = crowd();
    let first = rows_of(s.doc(), &schema);
    let of = |edits: &[Edit]| super::crossed::edited(&schema, &first, edits, 1 << 40);
    let found = |sides: [&rows::Rows; 2], merged: &rows::Rows, says: &str| {
        for sides in [sides, [sides[1], sides[0]]] {
            let why = kept(&schema, &Base::One(first.clone()), sides, merged).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
    };
    let says = |text: &str| ("element.describe", json!({ "element": o["Loose"], "text": text }));
    let other = || ("uml.class.rename", json!({ "class": o["A"], "name": "Else" }));
    let (emptied, named) = (of(&[says("First"), says("")]), of(&[other()]));
    let both = of(&[says("First"), says(""), other()]);
    assert!(both.junctions == first.junctions && both.order.marks != first.order.marks, "the list is empty again and has a mark");
    assert_eq!(kept(&schema, &Base::One(first.clone()), [&emptied, &named], &both), Ok(()));
    let mut lost = both;
    lost.order.marks.clone_from(&first.order.marks);
    found([&emptied, &named], &lost, "the mark of (");

    let held = || ("uml.class.move", json!({ "class": o["Loose"], "package": o["Q"] }));
    let red = || ("uml.class.rename", json!({ "class": o["Loose"], "name": "Red" }));
    found([&of(&[held()]), &of(&[red()])], &of(&[held(), red()]), "by its owner and name");
}

/// The check above looks at the whole of an element. Where one of the two versions both sides come from had
/// moved a class and the other named it, the two clash on what a class is by its owner and its name, so it
/// has no one state: a merge that takes it away from the side that has both is found, whichever of the two
/// comes first, and one of two sides that have it alike is taken.
#[test]
fn a_merge_that_takes_away_what_two_versions_changed_apart_is_found() {
    let schema = schema();
    let (s, o) = crowd();
    let first = rows_of(s.doc(), &schema);
    let of = |edits: &[Edit]| super::crossed::edited(&schema, &first, edits, 1 << 40);
    let renamed = || ("uml.class.rename", json!({ "class": o["Loose"], "name": "Red" }));
    let held = || ("uml.class.move", json!({ "class": o["Loose"], "package": o["Q"] }));
    let gone = of(&[("element.remove", json!({ "ids": [o["Loose"]] }))]);
    let (moved, named, both) = (of(&[held()]), of(&[renamed()]), of(&[held(), renamed()]));
    for base in [clash(&moved, &named, &first), clash(&named, &moved, &first)] {
        for sides in [[&both, &gone], [&gone, &both]] {
            let why = kept(&schema, &base, sides, &gone).unwrap_err();
            assert!(why.ends_with("and they do not have it alike"), "{why}");
        }
        for side in [&both, &gone] {
            assert_eq!(kept(&schema, &base, [side, side], side), Ok(()));
        }
    }
}

/// The check above takes a merge that takes away what the side that has the element had taken away itself:
/// one side undid the first description of a class and the other removed the class. So it does where only one
/// of two versions that clash on something else had the description.
#[test]
fn what_one_side_undid_goes_with_the_class_the_other_removed() {
    let schema = schema();
    let (s, o) = crowd();
    let first = rows_of(s.doc(), &schema);
    let of = |rows: &rows::Rows, edits: &[Edit]| super::crossed::edited(&schema, rows, edits, 1 << 40);
    let describe = || ("element.describe", json!({ "element": o["Loose"], "text": "First" }));
    let remove = || ("element.remove", json!({ "ids": [o["Loose"]] }));
    let named = |name: &str| ("uml.class.rename", json!({ "class": o["Moves"], "name": name }));
    let gone = of(&first, &[remove()]);
    let described = of(&first, &[describe()]);
    assert!(described.order.marks != first.order.marks, "the description has a mark");
    let (undone, removed) = (of(&first, &[named("Three")]), of(&gone, &[named("Three")]));
    let clashing = [of(&described, &[named("One")]), of(&first, &[named("Two")])];
    for (base, undone, removed) in [
        (Base::One(described), &first, &gone),
        (clash(&clashing[0], &clashing[1], &first), &undone, &removed),
        (clash(&clashing[1], &clashing[0], &first), &undone, &removed),
    ] {
        for sides in [[undone, removed], [removed, undone]] {
            assert_eq!(kept(&schema, &base, sides, removed), Ok(()));
        }
    }
}

/// Of three versions both sides come from, the check above takes what the one that wins against each of the
/// others says of a thing, whatever their order, and holds a merge to both sides having it alike where two of
/// them clash, though the third had the last word.
#[test]
fn three_versions_say_what_a_thing_was_where_one_wins_against_the_others() {
    let schema = schema();
    let (s, o) = crowd();
    let first = rows_of(s.doc(), &schema);
    let of = |name: &str| super::crossed::edited(&schema, &first, &[("uml.class.rename", json!({ "class": o["Loose"], "name": name }))], 1 << 40);
    let [red, blue, green] = ["Red", "Blue", "Green"].map(of);
    let named = |all: [&rows::Rows; 3], from: [&rows::Rows; 3]| {
        let from = from.map(|rows| Base::One(rows.clone()));
        Base::Several(all.map(Clone::clone).into(), from.into())
    };
    // One was renamed; what each two come from is the first version.
    for all in [[&red, &first, &first], [&first, &red, &first], [&first, &first, &red]] {
        let base = named(all, [&first; 3]);
        assert_eq!(kept(&schema, &base, [&red, &green], &green), Ok(()));
        assert!(kept(&schema, &base, [&red, &green], &red).is_err());
        assert_eq!(kept(&schema, &base, [&red, &first], &first), Ok(()), "the old name is a change by now");
    }
    // Red and Blue clash. Green comes from both names, so it wins against each.
    let base = named([&red, &blue, &green], [&first, &red, &blue]);
    assert_eq!(kept(&schema, &base, [&green, &green], &green), Ok(()));
    let why = kept(&schema, &base, [&green, &first], &first).unwrap_err();
    assert!(why.ends_with("and they do not have it alike"), "{why}");
}

/// Something of an element two people may each change alone, by what it is, which cell or list, and which
/// row of the list.
type Thing = (&'static str, usize, String);

/// Rows read for comparing: each element's own cells, what holds it, each list's entries in order,
/// the marks, and the entries of the tags.
struct Read {
    cells: BTreeMap<Uuid, Vec<String>>,
    holders: BTreeMap<Uuid, (Uuid, PropId)>,
    /// What each element holds by a single property.
    singles: BTreeMap<Uuid, Vec<Uuid>>,
    lists: BTreeMap<(usize, Uuid), Vec<String>>,
    /// The rank of each entry that has one.
    ranks: BTreeMap<(usize, Uuid, String), String>,
    /// The place of each element in the list that holds it: its owner, the list and its rank.
    placed: BTreeMap<Uuid, String>,
    /// The name of each element whose name is stored with its owner, as what it may be only once.
    claimed: BTreeMap<Uuid, String>,
    /// The elements an entry of a list stands for: the part itself.
    parts: BTreeMap<(usize, Uuid), Vec<Uuid>>,
    marks: BTreeMap<(usize, Uuid), Mark>,
    /// The mark of who owns whom.
    tree: Option<Mark>,
    /// The list whose mark each has.
    marked_as: Vec<usize>,
    /// The lists of what they do not own, each with whether it has an order.
    named_in: BTreeMap<usize, bool>,
    tagged: BTreeSet<(Uuid, Uuid)>,
    /// The lists decided as a whole.
    whole: BTreeSet<usize>,
    /// What each value that names a data value of the model's top names.
    named: BTreeMap<Uuid, Uuid>,
}

impl Read {
    fn new(schema: &ModelSchema, rows: &rows::Rows) -> Read {
        let universe = archforge_notations::NOTATIONS.universe().unwrap();
        let rules = archforge_notations::NOTATIONS.list_rules();
        let claims = archforge_notations::NOTATIONS.claims();
        let holds = |p: PropId| universe.prop(p).unwrap().is_composite;
        let mut read = Read {
            cells: BTreeMap::new(),
            holders: BTreeMap::new(),
            singles: BTreeMap::new(),
            lists: BTreeMap::new(),
            ranks: BTreeMap::new(),
            placed: BTreeMap::new(),
            claimed: BTreeMap::new(),
            parts: BTreeMap::new(),
            marks: BTreeMap::new(),
            tree: rows.order.tree,
            marked_as: Vec::new(),
            named_in: BTreeMap::new(),
            tagged: BTreeSet::new(),
            whole: BTreeSet::new(),
            named: BTreeMap::new(),
        };
        for (table, rows) in schema.tables().iter().zip(&rows.tables) {
            // What an element claims by something else than its name is stored without the name.
            let by_name = claims.names.iter().any(|(class, _)| *class == table.class)
                && claims.elements.iter().filter(|c| c.classes.contains(&table.class)).all(|c| c.key.contains(&Key::Name));
            let name = universe.info(table.class).unwrap().name_prop.filter(|_| by_name);
            for row in rows {
                let rows::Cell::Id(id) = row[0] else { panic!("a row without an id") };
                if let Some(at) = table.columns.iter().position(|c| name.is_some() && c.prop == name) {
                    read.claimed.insert(id, format!("{:?}", row[at]));
                }
                for (column, cell) in table.columns.iter().zip(row) {
                    let (Some(prop), rows::Cell::Id(value)) = (column.prop, cell) else { continue };
                    if holds(prop) {
                        read.holders.insert(*value, (id, prop));
                        read.singles.entry(id).or_default().push(*value);
                    }
                    if prop == archforge_uml::instance_value::INSTANCE {
                        read.named.insert(id, *value);
                    }
                }
                read.cells.insert(id, row[1..].iter().map(|cell| format!("{cell:?}")).collect());
            }
        }
        for (n, (junction, entries)) in schema.junctions().iter().zip(&rows.junctions).enumerate() {
            let rule = rules.of(junction.prop);
            let with = rules.marked_as(junction.prop);
            let at = |j: &Junction| (j.class, j.prop) == (junction.class, with);
            read.marked_as.push(schema.junctions().iter().position(at).unwrap());
            if rule == ListRule::Whole {
                read.whole.insert(n);
            }
            if !holds(junction.prop) {
                read.named_in.insert(n, rule != ListRule::NoOrder);
            }
            for (owner, _, value) in entries {
                if let (true, rows::Cell::Id(part)) = (holds(junction.prop), value) {
                    read.holders.insert(*part, (*owner, junction.prop));
                    read.parts.entry((n, *owner)).or_default().push(*part);
                } else if let (ListRule::NoOrder, rows::Cell::Id(value)) = (rule, value) {
                    read.tagged.insert((*owner, *value));
                }
                read.lists.entry((n, *owner)).or_default().push(format!("{value:?}"));
            }
            for ((owner, _, value), rank) in entries.iter().zip(rows.order.ranks.get(n).into_iter().flatten()) {
                read.ranks.insert((n, *owner, format!("{value:?}")), format!("{rank:?}"));
                if let (true, rows::Cell::Id(part)) = (holds(junction.prop), value) {
                    read.placed.insert(*part, format!("{owner} {} {rank:?}", junction.name));
                }
            }
            read.marks.extend(rows.order.marks[n].iter().map(|(owner, mark)| ((n, *owner), *mark)));
        }
        read
    }

    /// Each thing of the element that a merge takes from one side alone: every cell, what holds it and its
    /// place there, its name as it is stored with its owner, the marks of its lists and every row of those
    /// that name what they do not own. The tree's mark is the topmost element's.
    fn said_of(&self, id: &Uuid) -> BTreeMap<Thing, String> {
        let thing = |what, n| (what, n, String::new());
        let mut out = BTreeMap::new();
        let Some(cells) = self.cells.get(id) else { return out };
        out.extend(cells.iter().enumerate().map(|(n, cell)| (thing("cells", n), cell.clone())));
        let holder = self.holders.get(id);
        out.extend(holder.map(|by| (thing("holder", 0), format!("{by:?}"))));
        out.extend(self.placed.get(id).map(|place| (thing("place", 0), place.clone())));
        out.extend(self.owner_and_name(id).map(|claim| (thing("owner and name", 0), claim)));
        out.extend(self.tree.filter(|_| holder.is_none()).map(|mark| (thing("tree", 0), format!("{mark:?}"))));
        for n in 0..self.marked_as.len() {
            out.extend(self.marks.get(&(n, *id)).map(|mark| (thing("lists", n), format!("{mark:?}"))));
            let Some(ordered) = self.named_in.get(&n) else { continue };
            for (at, entry) in self.lists.get(&(n, *id)).into_iter().flatten().enumerate() {
                let key = if *ordered { at.to_string() } else { entry.clone() };
                out.insert(("rows", n, key), entry.clone());
            }
        }
        out
    }

    /// What the element claims by its owner and its name; none where the two are not stored together.
    fn owner_and_name(&self, id: &Uuid) -> Option<String> {
        self.claimed.get(id).map(|name| format!("{:?} {name}", self.holders.get(id).map(|(owner, _)| owner)))
    }

    /// Each list that has an entry or a mark.
    fn known(&self) -> impl Iterator<Item = (usize, Uuid)> {
        self.lists.keys().chain(self.marks.keys()).copied()
    }

    fn mark(&self, (list, owner): (usize, Uuid)) -> Option<Mark> {
        self.marks.get(&(self.marked_as[list], owner)).copied()
    }

    /// A list decided as a whole that holds, at any depth, something else in `now` and has the same
    /// mark there; `now` is what a step made of this.
    fn unmarked(&self, now: &Read) -> Option<usize> {
        let lists: BTreeSet<_> = self.lists.keys().chain(now.lists.keys()).filter(|(list, _)| self.whole.contains(list)).copied().collect();
        let still = lists.into_iter().filter(|(_, owner)| self.cells.contains_key(owner) && now.cells.contains_key(owner));
        still.filter(|list| self.mark(*list) == now.mark(*list)).find(|list| self.deep(*list) != now.deep(*list)).map(|(list, _)| list)
    }

    /// The list, and those that share its mark, with all inside their entries, a data value a value
    /// names among it.
    fn deep(&self, (list, owner): (usize, Uuid)) -> Vec<String> {
        let with = self.marked_as[list];
        let lists = (0..self.marked_as.len()).filter(|n| self.marked_as[*n] == with).map(|n| (n, owner));
        let (mut said, mut open) = (Vec::new(), Vec::new());
        for list in lists {
            said.push(format!("{}", list.0));
            said.extend(self.lists.get(&list).into_iter().flatten().cloned());
            open.extend(self.parts.get(&list).into_iter().flatten().copied());
        }
        open.reverse();
        while let Some(id) = open.pop() {
            said.push(format!("{id}"));
            said.extend(self.cells.get(&id).cloned().unwrap_or_default());
            open.extend(self.singles.get(&id).into_iter().flatten());
            open.extend(self.named.get(&id).filter(|named| self.holders.get(*named).is_some_and(|(_, at)| *at == archforge_core::model::MEMBER)));
            for ((n, _), entries) in self.lists.iter().filter(|((_, owner), _)| *owner == id) {
                said.push(format!("{n}"));
                said.extend(entries.iter().cloned());
                open.extend(self.parts.get(&(*n, id)).into_iter().flatten());
            }
        }
        said
    }
}

/// Two people who give a list decided as a whole the same order through the same orders have the same rows
/// of it, whichever entries each of them moved, and what the two merge into has that order (cases 116 to
/// 118). Where the orders differ, at the end or on the way there, the merge is refused (119), and where only
/// one of them changed the list its order stands, with what the other did elsewhere (120). So it is with an
/// end's qualifiers and with a class's template parameters.
#[test]
fn one_order_reached_by_moving_other_entries_stands() {
    let all = ordered();
    let (st, o) = (all.0.doc(), &all.1);
    let e = Do(o);
    for (name, list, command, key, [p, r, s, t], [turned, left, front]) in [
        (
            "merge-qualifiers",
            archforge_uml::property::QUALIFIER,
            "uml.qualifier.move",
            "qualifier",
            ["p", "r", "s", "t"],
            ["r p t s", "p t", "t p r s"],
        ),
        (
            "merge-parameters",
            archforge_uml::template_signature::OWNED_PARAMETER,
            "uml.template-parameter.move",
            "parameter",
            ["P", "R of Many", "S", "T"],
            ["R of Many P T S", "P T", "T P R of Many S"],
        ),
    ] {
        let owner = st.container(st.by_uuid(Uuid::parse(&o[p]).unwrap()).unwrap()).unwrap().unwrap();
        assert_eq!(owner.1, list);
        let owner = json!(st.uuid(owner.0).unwrap().to_string());
        let to = |entry: &str, at: usize| {
            let mut p = json!({ "at": at });
            p[key] = e.id(entry);
            (command, p)
        };
        let fewer = |moves: [Edit; 2]| [vec![e.remove(r), e.remove(s)], moves.into()].concat();
        let stands = |names| reads(owner.clone(), list, names);
        let refused = || Want::Refused("model_order");
        let elsewhere = || vec![e.class_named("Loose", "Tight"), e.attribute("List", "x")];
        let pairs: Vec<Pair> = vec![
            ("116 two swaps, each by the other entry", vec![], [vec![to(p, 1), to(s, 3)], vec![to(r, 0), to(t, 2)]], stands(turned)),
            ("116 the later swap first", vec![], [vec![to(s, 3), to(p, 1)], vec![to(t, 2), to(r, 0)]], stands(turned)),
            ("116 one of each", vec![], [vec![to(p, 1), to(t, 2)], vec![to(r, 0), to(s, 3)]], stands(turned)),
            ("117 two removed, then there and back", vec![], [fewer([to(p, 1), to(p, 0)]), fewer([to(t, 0), to(t, 1)])], stands(left)),
            ("117 two removed on both", vec![], [vec![e.remove(r), e.remove(s)], vec![e.remove(r), e.remove(s)]], stands(left)),
            ("119 two orders", vec![], [vec![to(p, 1)], vec![to(t, 0)]], refused()),
            ("119 one order by way of others", vec![], [vec![to(p, 1), to(s, 3)], vec![to(t, 2), to(r, 0)]], refused()),
            ("119 one entry removed on one", vec![], [vec![e.remove(r)], vec![to(t, 0)]], refused()),
            (
                "120 one order, and work elsewhere",
                vec![],
                [vec![to(t, 0)], elsewhere()],
                Want::Clean(
                    vec![(owner.clone(), list, front), (e.id("List"), class::OWNED_ATTRIBUTE, "a1 a2 a3 a4 a5 marks prices pockets x")],
                    vec![],
                ),
            ),
        ];
        hold(name, &all, &pairs);
    }
}

/// Undo, redo and a version restored bring back every place and mark of a list decided as a whole, from
/// which entries went and in which one was moved there and back (case 117), as they were.
#[test]
fn the_steps_of_a_list_decided_as_a_whole_are_undone_cell_by_cell() {
    let env = Env::new("merge-undone");
    let schema = schema();
    let (s, o) = ordered();
    let e = Do(&o);
    let first = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Undone", &first);
    let mut line = Line::new(&project, &schema, "line", "main", std::slice::from_ref(&first), 1 << 40);
    let to = |at: usize| ("uml.qualifier.move", json!({ "qualifier": o["p"], "at": at }));
    let mut had = vec![first];
    for edit in [e.remove("r"), e.remove("s"), to(1), to(0)] {
        line.does(&edit);
        had.push(rows_of(line.s.doc(), &schema));
    }
    assert!((1..had.len()).all(|n| had[n - 1] != had[n]) && had[2] != had[4], "the way there and back leaves its mark");
    for was in had.iter().rev().skip(1) {
        line.does(&undo());
        assert!(rows_of(line.s.doc(), &schema) == *was, "undone: {}", apart(&schema, was, &rows_of(line.s.doc(), &schema)));
    }
    for now in &had[1..] {
        line.does(&redo());
        assert!(rows_of(line.s.doc(), &schema) == *now, "redone: {}", apart(&schema, now, &rows_of(line.s.doc(), &schema)));
    }
    line.save();
    for n in [0, 1] {
        assert!(line.restore(n));
        let has = rows_of(line.s.doc(), &schema);
        assert!(sorted(&has) == sorted(&had[n * 4]), "restored: {}", apart(&schema, &had[n * 4], &has));
    }
    project.close().unwrap();
}

/// What two people add to one list is all there, whatever the list: each side's additions in its
/// own order, and what was there before in its.
#[test]
fn what_two_branches_add_to_one_list_is_all_there() {
    let all = crowd();
    let o = &all.1;
    let e = Do(o);
    let of = |name: &str| o[name].clone();
    let both = |what: &'static str, one: Edit, other: Edit| -> Pair { (what, vec![], [vec![one], vec![other]], clean()) };
    let in_shop = |command: &'static str, name: &str, more: Json| {
        let mut p = json!({ "schema": of("shop"), "name": name });
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        (command, p)
    };
    let on_wide = |command: &'static str, name: &str, more: Json| {
        let mut p = json!({ "entity": of("wide"), "name": name });
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        (command, p)
    };
    let import = |to: &str| ("uml.package-import.add", json!({ "importing_package": of("P"), "imported_package": of(to), "visibility": "public" }));
    let merge = |to: &str| ("uml.package-merge.add", json!({ "receiving_package": of("P"), "merged_package": of(to) }));
    let realizes = |face: &str| ("uml.realization.add", json!({ "class": of("A"), "interface": of(face) }));
    let rule = |of_: &str, text: &str| ("uml.constraint.add", json!({ "context": of(of_), "expression": text }));
    let nested = |name: &str| ("uml.nested.add", json!({ "owner": of("List"), "kind": "class", "name": name }));
    let binds = |template: &str| {
        ("uml.template-binding.add", json!({ "bound": of("A"), "template": of(template), "arguments": { "T": of("C"), "V": of("D") } }))
    };
    let one_bind = ("uml.template-binding.add", json!({ "bound": of("A"), "template": of("Template"), "arguments": { "T": of("C") } }));
    let subtype = |sub: &str| ("er.generalization.add", json!({ "supertype": of("t1"), "subtype": of(sub) }));
    let foreign = |to: &str| on_wide("er.foreign-key.add", &format!("to {to}"), json!({ "references": of(to), "columns": [of("c5")] }));
    let note = |text: &str| ("diagram.note", json!({ "diagram": of("Objects"), "text": text }));
    let link = |to: &str| ("diagram.link-note", json!({ "diagram": of("Objects"), "note": of("note"), "target": of(to) }));
    let profile = |name: &str| ("uml.profile.add", json!({ "name": name }));
    let interface = |name: &str| ("uml.interface.add", json!({ "package": of("R"), "name": name }));
    let mut pairs: Vec<Pair> = vec![
        ("1 a diagram each of a package that has one", vec![], [vec![e.diagram("Shown", "X")], vec![e.diagram("Shown", "Y")]], clean()),
        both("1 a diagram each of a package that has none", e.diagram("P", "X"), e.diagram("Q", "Y")),
        both("1 two diagrams of one name", e.diagram("Shown", "X"), e.diagram("Shown", "X")),
        (
            "1 a class each",
            vec![],
            [vec![e.class("P", "X")], vec![e.class("P", "Y")]],
            reads(json!(of("P")), package::PACKAGED_ELEMENT, "A B C D knows meet X Y"),
        ),
        (
            "1 three attributes and two",
            vec![],
            [
                vec![e.attribute("List", "X1"), e.attribute("List", "X2"), e.attribute("List", "X3")],
                vec![e.attribute("List", "Y1"), e.attribute("List", "Y2")],
            ],
            reads(json!(of("List")), class::OWNED_ATTRIBUTE, "a1 a2 a3 a4 a5 marks prices pockets X1 Y1 X2 Y2 X3"),
        ),
        (
            "1 a literal each",
            vec![],
            [vec![e.literal("X")], vec![e.literal("Y")]],
            reads(json!(of("Colour")), enumeration::OWNED_LITERAL, "red green X Y"),
        ),
        both("1 an operation each of a class", e.operation("List", "X"), e.operation("List", "Y")),
        both("1 an operation each of an interface", e.operation("Face", "X"), e.operation("Face", "Y")),
        both("1 an attribute each of an interface", e.attribute("Face", "X"), e.attribute("Face", "Y")),
        both("1 an attribute each of a data type", e.attribute("Money", "X"), e.attribute("Money", "Y")),
        both("1 an operation each of a data type", e.operation("Money", "X"), e.operation("Money", "Y")),
        both("1 a classifier each nested in a class", nested("X"), nested("Y")),
        both("1 a stereotype on two classes", e.stereotype("A"), e.stereotype("B")),
        both("1 a class each placed on one diagram", e.place("Classes", "A", 0.0), e.place("Classes", "B", 400.0)),
        both("1 a note each on one diagram", note("X"), note("Y")),
        both("1 a tag each, for the types of two diagrams", e.retype("Untyped", "package"), e.retype("Only", "object")),
        both("1 two diagrams added to one tag", e.retype("Untyped", "class"), e.retype("Only", "class")),
        both("1 a skill each of the model", e.skill("", "x"), e.skill("", "y")),
        both("1 a skill each of a package", e.skill("P", "x"), e.skill("P", "y")),
        both("1 a schema each", ("er.schema.add", json!({ "name": "x" })), ("er.schema.add", json!({ "name": "y" }))),
        both("1 a package each at the top", e.package("", "X"), e.package("", "Y")),
        both("1 a profile each", profile("X"), profile("Y")),
        both("46 an import each", import("Q"), import("R")),
        both("46 a package merge each", merge("Q"), merge("R")),
        both(
            "46 a profile applied each",
            ("uml.profile.apply", json!({ "package": of("P"), "profile": of("Other") })),
            ("uml.profile.apply", json!({ "package": of("P"), "profile": of("Applied") })),
        ),
        both("46 a generalization each", e.general("A", "B"), e.general("A", "C")),
        both("46 a dependency each", e.depends("A", "B"), e.depends("A", "C")),
        both("46 a template bound each", one_bind, binds("Pair")),
        both("46 a stereotype each", e.stereotype("A"), ("uml.stereotype.apply", json!({ "element": of("A"), "stereotype": of("Rated") }))),
        both("46 a note's link each", link("seen A"), link("seen B")),
        both("46 a subtype each of one table", subtype("t2"), subtype("t3")),
        both("1 a constraint each of a class", rule("List", "x > 0"), rule("List", "y > 0")),
        both("1 a constraint each of a package", rule("P", "x > 0"), rule("P", "y > 0")),
        both(
            "1 a slot each of an object",
            ("uml.slot.set", json!({ "object": of("don"), "feature": "height", "values": ["180"] })),
            e.slot("don", "weight", json!(["80"])),
        ),
        both("1 a table each", e.table("x"), e.table("y")),
        both(
            "1 a view each",
            in_shop("er.view.add", "x", json!({ "query": "SELECT 1" })),
            in_shop("er.view.add", "y", json!({ "query": "SELECT 2" })),
        ),
        both(
            "1 a domain each",
            in_shop("er.domain.add", "x", json!({ "base_type": "TEXT" })),
            in_shop("er.domain.add", "y", json!({ "base_type": "TEXT" })),
        ),
        both(
            "1 an enumeration type each",
            in_shop("er.enum.add", "x", json!({ "literals": ["1"] })),
            in_shop("er.enum.add", "y", json!({ "literals": ["1"] })),
        ),
        both("1 a sequence each", in_shop("er.sequence.add", "x", json!({})), in_shop("er.sequence.add", "y", json!({}))),
        both(
            "1 a relationship each",
            ("er.relationship.add", json!({ "from": of("t1"), "to": of("t2") })),
            ("er.relationship.add", json!({ "from": of("t1"), "to": of("t3") })),
        ),
        both("1 a column each", e.column("wide", "x"), e.column("wide", "y")),
        both(
            "1 a check each",
            on_wide("er.check.add", "x", json!({ "expression": "c1 > ''" })),
            on_wide("er.check.add", "y", json!({ "expression": "c2 > ''" })),
        ),
        both(
            "1 a unique constraint each",
            on_wide("er.unique.add", "x", json!({ "columns": [of("c1")] })),
            on_wide("er.unique.add", "y", json!({ "columns": [of("c2")] })),
        ),
        both(
            "1 an index each",
            on_wide("er.index.add", "x", json!({ "columns": [of("c1")] })),
            on_wide("er.index.add", "y", json!({ "columns": [of("c2")] })),
        ),
        both("1 a foreign key each", foreign("t1"), foreign("t2")),
        (
            "18 the first diagram each of one package",
            vec![],
            [vec![e.diagram("P", "X")], vec![e.diagram("P", "Y")]],
            Want::Clean(vec![], vec!["default_diagram_duplicate"]),
        ),
    ];
    pairs.push((
        "46 a realization each",
        vec![interface("Side")],
        [vec![realizes("Face")], vec![("uml.realization.add", json!({ "class": of("A"), "interface": "$Side" }))]],
        clean(),
    ));
    hold("merge-additions", &all, &pairs);
}

/// What one removes, moves, reorders or renames, beside what the other does: both stand where they
/// can, and are refused where only one could.
#[test]
fn what_two_branches_take_away_move_and_reorder_stands_or_is_refused() {
    let all = crowd();
    let o = &all.1;
    let e = Do(o);
    let of = |name: &str| o[name].clone();
    let attributes = |names: &'static str| reads(json!(of("List")), class::OWNED_ATTRIBUTE, names);
    let packaged = |package: &str, names: &'static str| reads(json!(of(package)), package::PACKAGED_ELEMENT, names);
    let pair = |what: &'static str, one: Vec<Edit>, other: Vec<Edit>, want: Want| -> Pair { (what, vec![], [one, other], want) };
    let literal_to = |literal: &str, at: usize| ("uml.literal.move", json!({ "literal": of(literal), "at": at }));
    let column_to = |column: &str, to: usize| ("er.attribute.move", json!({ "attribute": of(column), "to": to }));
    let index_on = |column: &str| ("er.index.add", json!({ "entity": of("wide"), "columns": [of(column)], "name": "more" }));
    let line_drawn = ("diagram.connect-all", json!({ "diagram": of("Classes") }));
    let pairs: Vec<Pair> = vec![
        pair("2 adds / reorders", vec![e.attribute("List", "X")], vec![e.attribute_to("a5", 0)], attributes("a5 a1 a2 a3 a4 marks prices pockets X")),
        pair(
            "2 a literal added / literals reordered",
            vec![e.literal("X")],
            vec![literal_to("green", 0)],
            reads(json!(of("Colour")), enumeration::OWNED_LITERAL, "green red X"),
        ),
        pair("2 a column added / columns reordered", vec![e.column("wide", "x")], vec![column_to("c4", 0)], clean()),
        pair("3 reorders / reorders differently", vec![e.attribute_to("a5", 0)], vec![e.attribute_to("a4", 0)], Want::Refused("model_order")),
        pair(
            "4 reorders / the same",
            vec![e.attribute_to("a5", 0)],
            vec![e.attribute_to("a5", 0)],
            attributes("a5 a1 a2 a3 a4 marks prices pockets"),
        ),
        pair("5 removes / adds", vec![e.remove("a1")], vec![e.attribute("List", "X")], attributes("a2 a3 a4 a5 marks prices pockets X")),
        pair("5 removes the last / adds", vec![e.remove("Pair")], vec![e.class("R", "X")], clean()),
        pair("5 removes the last diagram / adds one", vec![e.drop_diagram("Untyped")], vec![e.diagram("P", "X")], clean()),
        pair("6 removes one / removes another", vec![e.remove("a1")], vec![e.remove("a3")], attributes("a2 a4 a5 marks prices pockets")),
        pair("6 removes one diagram / removes another", vec![e.drop_diagram("Packages")], vec![e.drop_diagram("Typed")], clean()),
        pair("7 removes / reorders others", vec![e.remove("a5")], vec![e.attribute_to("a4", 0)], attributes("a4 a1 a2 a3 marks prices pockets")),
        pair("8 removes / reorders the same", vec![e.remove("a5")], vec![e.attribute_to("a5", 0)], Want::Refused("model_part")),
        pair("8 removes / moves the same", vec![e.remove("Loose")], vec![e.class_to("Loose", "Q")], Want::Refused("model_part")),
        pair("8 removes / renames the same", vec![e.remove("a5")], vec![e.attribute_set("a5", "name", "New")], Want::Refused("model_part")),
        pair("9 moves to Q / moves the same to R", vec![e.class_to("A", "Q")], vec![e.class_to("A", "R")], Want::Refused("model_part")),
        pair("9 the same of one without a name", vec![e.object_to("nobody", "Q")], vec![e.object_to("nobody", "P")], Want::Refused("model_part")),
        pair("10 moves to Q / the same move", vec![e.class_to("A", "Q")], vec![e.class_to("A", "Q")], packaged("Q", "A")),
        pair("10 the same of one without a name", vec![e.object_to("nobody", "Q")], vec![e.object_to("nobody", "Q")], packaged("Q", "")),
        pair("11 removes the owner / adds into it", vec![e.remove("Loose")], vec![e.attribute("Loose", "X")], Want::Refused("model_part")),
        pair("11 removes the package / adds into it", vec![e.remove("Q")], vec![e.class("Q", "X")], Want::Refused("model_part")),
        pair("11 removes the package / moves into it", vec![e.remove("Q")], vec![e.class_to("A", "Q")], Want::Refused("model_part")),
        pair("12 moves the owner / adds into it", vec![e.package_to("Q", "R")], vec![e.class("Q", "X")], packaged("Q", "X")),
        pair(
            "12 moves the owner / adds a literal to it",
            vec![("uml.enumeration.move", json!({ "enumeration": of("Colour"), "package": of("Q") }))],
            vec![e.literal("X")],
            clean(),
        ),
        pair("13 moves the owner / moves a class into it", vec![e.package_to("Q", "R")], vec![e.class_to("A", "Q")], Want::Refused("model_order")),
        pair("14 P into Q / Q into P", vec![e.package_to("P", "Q")], vec![e.package_to("Q", "P")], Want::Refused("model_order")),
        pair("14 nested in each other", vec![e.owner("Moves", "Graded")], vec![e.owner("Graded", "Moves")], Want::Refused("model_order")),
        pair("15 adds a name / adds the same", vec![e.class("P", "X")], vec![e.class("P", "X")], Want::Refused("model_claim")),
        pair("15 adds a name / adds it in another case", vec![e.class("P", "X")], vec![e.class("P", "x")], Want::Refused("model_claim")),
        pair("16 renames to N / adds N", vec![e.class_named("A", "N")], vec![e.class("P", "N")], Want::Refused("model_claim")),
        pair("16 renames to N / adds n", vec![e.class_named("A", "N")], vec![e.class("P", "n")], Want::Refused("model_claim")),
        pair(
            "16 gives a name up and takes it for another / adds",
            vec![e.class_named("A", "Z"), e.class("P", "A")],
            vec![e.class("P", "W")],
            clean(),
        ),
        pair(
            "16 both give up a name and one uses it again",
            vec![e.class_named("A", "Y")],
            vec![e.class_named("A", "Z"), e.class("P", "A")],
            Want::Refused("model_part"),
        ),
        pair(
            "16 both remove a name's element and one uses it again",
            vec![e.remove("a1")],
            vec![e.remove("a1"), e.attribute("List", "a1")],
            Want::Refused("model_claim"),
        ),
        pair(
            "19 places an element / places the same there",
            vec![e.place("Classes", "A", 0.0)],
            vec![e.place("Classes", "A", 400.0)],
            Want::Refused("model_claim"),
        ),
        pair(
            "20 moves a class / moves another to one package",
            vec![e.class_to("A", "Q")],
            vec![e.class_to("Moves", "Q")],
            Want::Refused("model_order"),
        ),
        pair("20 moves a class / moves another elsewhere", vec![e.class_to("A", "Q")], vec![e.class_to("Moves", "P")], Want::Refused("model_order")),
        pair(
            "20 removes a package, so its class goes up / moves another",
            vec![e.remove("P")],
            vec![e.class_to("Moves", "Q")],
            Want::Refused("model_order"),
        ),
        pair("21 moves a class / renames it", vec![e.class_to("A", "Q")], vec![e.class_named("A", "N")], Want::Refused("model_part")),
        pair("21 removes its package / renames it", vec![e.remove("P")], vec![e.class_named("A", "N")], Want::Refused("model_part")),
        pair("22 removes a class / places it", vec![e.remove("Loose")], vec![e.place("Classes", "Loose", 0.0)], Want::Refused("diagram_node")),
        pair(
            "22 removes a class / uses it as a type",
            vec![e.remove("Loose")],
            vec![("uml.attribute.set", json!({ "attribute": of("a1"), "type": of("Loose") }))],
            Want::Refused("uml_property"),
        ),
        pair("22 removes a class / relates one to it", vec![e.remove("Loose")], vec![e.general("A", "Loose")], Want::Refused("uml_generalization")),
        (
            "22 removes a class / draws a line to it",
            vec![e.place("Classes", "A", 0.0), e.place("Classes", "Loose", 400.0), e.general("A", "Loose")],
            [vec![e.remove("Loose")], vec![line_drawn]],
            Want::Refused("diagram_edge"),
        ),
        pair("23 removes a column / adds an index on it", vec![e.remove("c4")], vec![index_on("c4")], Want::Refused("er_index_column")),
        pair("24 removes a package / adds a diagram of it", vec![e.remove("Q")], vec![e.diagram("Q", "X")], Want::Refused("diagram_diagram")),
        pair(
            "25 removes a diagram / shows values on it",
            vec![e.drop_diagram("Packages")],
            vec![e.values_shown("Packages")],
            Want::Refused("core_tag_element"),
        ),
        pair(
            "30 swaps two names / adds",
            vec![e.class_named("A", "T"), e.class_named("B", "A"), e.class_named("A", "B")],
            vec![e.class("P", "X")],
            packaged("P", "B A C D knows meet X"),
        ),
        pair("40 removes a class / moves another out of the package", vec![e.remove("Loose")], vec![e.class_to("List", "Q")], packaged("Q", "List")),
        pair("40 adds a class / moves another out of the package", vec![e.class("R", "X")], vec![e.class_to("Moves", "Q")], packaged("Q", "Moves")),
        pair(
            "42 removes a diagram / gives it its first type",
            vec![e.drop_diagram("Untyped")],
            vec![e.retype("Untyped", "class")],
            Want::Refused("core_tag_element"),
        ),
        pair("48 retypes a diagram / retypes another", vec![e.retype("Classes", "package")], vec![e.retype("Typed", "object")], clean()),
        pair("48 retypes a diagram / removes another", vec![e.retype("Classes", "package")], vec![e.drop_diagram("Typed")], clean()),
        pair(
            "32 gives a diagram one type / another",
            vec![e.retype("Untyped", "package")],
            vec![e.retype("Untyped", "object")],
            Want::Refused("model_claim"),
        ),
        pair(
            "59 renames / reorders the same",
            vec![e.attribute_set("a5", "name", "New")],
            vec![e.attribute_to("a5", 0)],
            attributes("New a1 a2 a3 a4 marks prices pockets"),
        ),
        pair(
            "59 renames a column / reorders it",
            vec![("er.attribute.rename", json!({ "attribute": of("c4"), "name": "new" }))],
            vec![column_to("c4", 0)],
            reads(json!(of("wide")), archforge_er::entity::ATTRIBUTE, "new c1 c2 c3 c5"),
        ),
        pair(
            "61 moves and names / names and moves",
            vec![e.object_to("nobody", "Q"), e.object_named("nobody", "N")],
            vec![e.object_named("nobody", "N"), e.object_to("nobody", "Q")],
            packaged("Q", "N"),
        ),
        pair("62 moves one without a name / adds there", vec![e.object_to("nobody", "Q")], vec![e.class("Q", "X")], clean()),
        pair("62 moves an object / sets its value", vec![e.object_to("don", "Q")], vec![e.slot("don", "age", json!(["43"]))], packaged("Q", "don")),
        (
            "62 moves one without a name / sets its value",
            vec![("uml.object.set", json!({ "object": of("nobody"), "classifiers": [of("A")] })), e.slot("nobody", "age", json!(["1"]))],
            [vec![e.object_to("nobody", "Q")], vec![e.slot("nobody", "age", json!(["2"]))]],
            packaged("Q", ""),
        ),
        pair("63 moves the package it is in / names it", vec![e.package_to("R", "Q")], vec![e.object_named("nobody", "N")], clean()),
        pair(
            "a list of an owner moved elsewhere / reordered",
            vec![e.class_to("List", "Q")],
            vec![e.attribute_to("a5", 0)],
            attributes("a5 a1 a2 a3 a4 marks prices pockets"),
        ),
    ];
    hold("merge-orders", &all, &pairs);
}

/// Steps taken back, versions saved in between and versions restored: what is stored is what the
/// model says now, whatever the way there, so an undone step is no step for the other branch, and one
/// taken after it is.
#[test]
fn undone_and_restored_steps_merge_as_what_they_leave() {
    let all = crowd();
    let o = &all.1;
    let e = Do(o);
    let of = |name: &str| o[name].clone();
    let attributes = |names: &'static str| reads(json!(of("List")), class::OWNED_ATTRIBUTE, names);
    let x = || e.attribute("List", "X");
    let pair = |what: &'static str, common: Vec<Edit>, one: Vec<Edit>, other: Vec<Edit>, want: Want| -> Pair { (what, common, [one, other], want) };
    let pairs: Vec<Pair> = vec![
        pair(
            "26 removes P, saves, undoes, moves it into Q / Q into P",
            vec![],
            vec![e.remove("P"), save(), undo(), e.package_to("P", "Q")],
            vec![e.package_to("Q", "P")],
            Want::Refused("model_order"),
        ),
        pair(
            "27 the same with the version before restored",
            vec![],
            vec![e.remove("P"), save(), restore(0), e.package_to("P", "Q")],
            vec![e.package_to("Q", "P")],
            Want::Refused("model_order"),
        ),
        pair(
            "27 a loop by undoing the removal of a moved package",
            vec![],
            vec![e.package_to("Q", "P"), e.remove("P"), save(), undo()],
            vec![e.package_to("P", "Q")],
            Want::Refused("model_order"),
        ),
        pair(
            "28 moves an entry out, saves, moves it back / the same of another",
            vec![],
            vec![e.class_to("A", "Q"), save(), e.class_to("A", "P")],
            vec![e.class_to("B", "Q"), save(), e.class_to("B", "P")],
            Want::Refused("model_order"),
        ),
        pair(
            "28 reorders / removes an entry, saves, undoes, moves it",
            vec![],
            vec![e.attribute_to("a3", 0), e.attribute_to("a2", 1)],
            vec![e.remove("a1"), save(), undo(), e.attribute_to("a1", 1)],
            Want::Refused("model_order"),
        ),
        pair(
            "29 moves an entry out, saves, moves it back / adds",
            vec![],
            vec![e.class_to("A", "Q"), save(), e.class_to("A", "P")],
            vec![e.class("P", "X")],
            clean(),
        ),
        pair(
            "31 a type / another type, then the same",
            vec![],
            vec![e.retype("Untyped", "class")],
            vec![e.retype("Untyped", "package"), save(), e.retype("Untyped", "class")],
            clean(),
        ),
        pair(
            "33 removes an entry, saves, undoes / adds",
            vec![],
            vec![e.remove("a2"), save(), undo()],
            vec![x()],
            attributes("a1 a2 a3 a4 a5 marks prices pockets X"),
        ),
        pair(
            "33 removes an entry, saves, undoes / reorders it",
            vec![],
            vec![e.remove("a2"), save(), undo()],
            vec![e.attribute_to("a2", 0)],
            attributes("a2 a1 a3 a4 a5 marks prices pockets"),
        ),
        pair(
            "33 removes an entry, saves, undoes / removes it",
            vec![],
            vec![e.remove("a2"), save(), undo(), x()],
            vec![e.remove("a2")],
            attributes("a1 a3 a4 a5 marks prices pockets X"),
        ),
        pair(
            "34 reorders, saves, undoes / reorders",
            vec![],
            vec![e.attribute_to("a5", 0), save(), undo()],
            vec![e.attribute_to("a1", 2)],
            attributes("a2 a3 a1 a4 a5 marks prices pockets"),
        ),
        pair(
            "35 undoes to before the common version / adds",
            vec![e.attribute("List", "C1"), e.attribute("List", "C2")],
            vec![undo(), undo()],
            vec![x()],
            attributes("a1 a2 a3 a4 a5 marks prices pockets X"),
        ),
        pair(
            "36 restores the first version / adds",
            vec![e.remove("a2"), save(), e.attribute("List", "C1")],
            vec![restore(0)],
            vec![x()],
            attributes("a1 a2 a3 a4 a5 marks prices pockets X"),
        ),
        pair(
            "37 three versions with an addition each / the same",
            vec![],
            vec![e.attribute("List", "X1"), save(), e.attribute("List", "X2"), save(), e.attribute("List", "X3")],
            vec![e.attribute("List", "Y1"), save(), e.attribute("List", "Y2"), save(), e.attribute("List", "Y3")],
            attributes("a1 a2 a3 a4 a5 marks prices pockets X1 Y1 X2 Y2 X3 Y3"),
        ),
        pair(
            "38 removes the owner, saves, undoes / adds into it",
            vec![],
            vec![e.remove("Loose"), save(), undo()],
            vec![e.attribute("Loose", "X")],
            reads(json!(of("Loose")), class::OWNED_ATTRIBUTE, "l1 X"),
        ),
        pair("38 removes a package, saves, undoes / adds into it", vec![], vec![e.remove("R"), save(), undo()], vec![e.class("R", "X")], clean()),
        pair(
            "39 removes the owner, undoes, redoes / adds into it",
            vec![],
            vec![e.remove("Loose"), save(), undo(), save(), redo()],
            vec![e.attribute("Loose", "X")],
            Want::Refused("model_part"),
        ),
        pair(
            "41 goes back to before a package's first diagram / adds a second",
            vec![e.diagram("P", "X")],
            vec![undo()],
            vec![e.diagram("P", "Y")],
            Want::Clean(vec![], vec!["default_diagram_missing"]),
        ),
        pair(
            "43 removes a diagram, saves, undoes / gives it a type",
            vec![],
            vec![e.drop_diagram("Typed"), save(), undo()],
            vec![e.retype("Typed", "package")],
            clean(),
        ),
        pair(
            "60 moves one without a name, saves, undoes / names it",
            vec![],
            vec![e.object_to("nobody", "Q"), save(), undo()],
            vec![e.object_named("nobody", "N")],
            clean(),
        ),
        pair(
            "60 moves one without a name, saves, moves it back / names it",
            vec![],
            vec![e.object_to("nobody", "Q"), save(), e.object_to("nobody", "R")],
            vec![e.object_named("nobody", "N")],
            clean(),
        ),
        pair(
            "undone and saved, nothing is left to merge",
            vec![],
            vec![e.attribute_to("a5", 0), e.class_to("A", "Q"), save(), undo(), undo()],
            vec![e.class("P", "X"), e.attribute_to("a4", 0)],
            attributes("a4 a1 a2 a3 a5 marks prices pockets"),
        ),
        pair(
            "both bring back what the version removed, one reorders it",
            vec![e.remove("a2")],
            vec![undo()],
            vec![restore(0), x()],
            attributes("a1 a2 a3 a4 a5 marks prices pockets X"),
        ),
        pair(
            "both bring back the same removed element and change it differently",
            vec![e.remove("a2")],
            vec![undo(), e.attribute_set("a2", "name", "one")],
            vec![restore(0), e.attribute_set("a2", "name", "other")],
            Want::Refused("model_part"),
        ),
        pair(
            "a reorder and back by undo / a reorder",
            vec![],
            vec![e.attribute_to("a5", 0), undo()],
            vec![e.attribute_to("a4", 0)],
            attributes("a4 a1 a2 a3 a5 marks prices pockets"),
        ),
        pair(
            "a reorder and back by hand / a reorder",
            vec![],
            vec![e.attribute_to("a5", 0), e.attribute_to("a5", 4)],
            vec![e.attribute_to("a4", 0)],
            Want::Refused("model_order"),
        ),
        pair("a reorder and back by hand / an addition", vec![], vec![e.attribute_to("a5", 0), e.attribute_to("a5", 4)], vec![x()], clean()),
    ];
    hold("merge-histories", &all, &pairs);

    // Two diagrams of a project in which no diagram has a type, so no type has a tag yet.
    let bare = kinds();
    let e = Do(&bare.1);
    let first_tags = |what: &'static str, one: Vec<Edit>, other: Vec<Edit>, want: Want| -> Pair {
        (what, vec![e.diagram("Kinds", "d1"), e.diagram("Else", "d2")], [one, other], want)
    };
    let untagged: Vec<Pair> = vec![
        first_tags(
            "31 the first tag of a type / of another type, then the same",
            vec![e.retype("$d1", "object")],
            vec![e.retype("$d1", "package"), save(), e.retype("$d1", "object")],
            clean(),
        ),
        first_tags(
            "31 the first tag of a type / of another, then the same for another diagram",
            vec![e.retype("$d1", "object")],
            vec![e.retype("$d2", "package"), save(), e.retype("$d2", "object")],
            clean(),
        ),
        first_tags(
            "32 the first tag of a type / of another type",
            vec![e.retype("$d1", "object")],
            vec![e.retype("$d1", "package")],
            Want::Refused("model_claim"),
        ),
    ];
    hold("merge-first-tags", &bare, &untagged);
}

/// A list decided as a whole is one thing: two different changes of it, of its order or of anything
/// inside its entries are refused, and the same one is made once.
#[test]
fn two_different_changes_of_what_is_decided_as_a_whole_are_refused() {
    let all = crowd();
    let o = &all.1;
    let e = Do(o);
    let of = |name: &str| o[name].clone();
    let refused = |what: &'static str, one: Edit, other: Edit| -> Pair { (what, vec![], [vec![one], vec![other]], Want::Refused("model_order")) };
    // The values of a stereotype's property are set as a slot made anew, which there may be one of.
    let anew = |what: &'static str, one: Edit, other: Edit| -> Pair { (what, vec![], [vec![one], vec![other]], Want::Refused("model_claim")) };
    let same = |what: &'static str, edit: Edit| -> Pair { (what, vec![], [vec![edit.clone()], vec![edit]], clean()) };
    let apart = |what: &'static str, one: Edit, other: Edit| -> Pair { (what, vec![], [vec![one], vec![other]], clean()) };
    let money = |amount: &str, currency: &str| json!({ "fields": { "amount": amount, "currency": currency } });
    let end =
        |association: &str, n: usize, role: &str| ("uml.association.set-end", json!({ "association": of(association), "end": n, "role": role }));
    let route = |x: f64| ("diagram.route", json!({ "edge": of("line"), "points": [{ "x": x, "y": 90.0 }] }));
    let argument = |to: &str| ("uml.template-binding.set", json!({ "binding": of("binding"), "arguments": { "T": of(to) } }));
    let argument_of =
        |parameter: &str, to: &str| ("uml.template-binding.set", json!({ "binding": of("binding"), "arguments": { parameter: of(to) } }));
    let first_argument = |to: &str| ("uml.template-binding.set", json!({ "binding": "$bound", "arguments": { "T": of(to) } }));
    let new_end = |class: &str| ("uml.association.add-end", json!({ "association": of("meet"), "class": of(class), "role": format!("new{class}") }));
    let parameter = |of_: &str, name: &str| ("uml.template-parameter.set", json!({ "parameter": of(of_), "name": name }));
    let new_parameter =
        |name: &str| ("uml.template-parameter.add", json!({ "classifier": of("Pair"), "name": name, "kind": "class", "default": of("C") }));
    let qualifier = |name: &str| ("uml.qualifier.add", json!({ "association": of("knows"), "end": 0, "name": name }));
    let pocket = |one: &str, two: &str| e.slot("stock", "pockets", json!([{ "fields": { "held": [money(one, "EUR"), money(two, "EUR")] } }]));
    let mut pairs: Vec<Pair> = vec![
        refused("17 parameters of one operation", e.parameters("f", &["p", "q", "x"]), e.parameters("f", &["p", "q", "y"])),
        refused("67 two parameters of one operation renamed", e.parameters("f", &["one", "q"]), e.parameters("f", &["p", "other"])),
        apart("17 parameters of two operations", e.parameters("f", &["x"]), e.parameters("g", &["y"])),
        refused("17 template parameters added", new_parameter("X"), new_parameter("Y")),
        refused("67 two template parameters renamed", parameter("T", "X"), parameter("V", "Y")),
        refused("64 an argument for one parameter / another", argument("A"), argument("D")),
        (
            "64 a first argument for one parameter / another",
            vec![
                e.class("R", "Ready"),
                ("uml.template-parameter.add", json!({ "classifier": "$Ready", "name": "T", "kind": "class", "default": of("C") })),
                ("uml.template-binding.add", json!({ "bound": of("A"), "template": "$Ready", "as": "bound" })),
            ],
            [vec![first_argument("A")], vec![first_argument("D")]],
            Want::Refused("model_order"),
        ),
        refused("17 arguments for two parameters", argument_of("T", "A"), argument_of("V", "A")),
        refused("17 a key's columns", e.key(&["c1", "c2"]), e.key(&["c1", "c3"])),
        refused("49 an index's first column dropped / its last", e.index(&["c2", "c3"]), e.index(&["c1", "c2"])),
        refused("17 an index's columns reordered / one dropped", e.index(&["c3", "c2", "c1"]), e.index(&["c1", "c2"])),
        refused("17 a unique constraint's columns", e.unique(&["c1"]), e.unique(&["c2"])),
        refused("17 an association's ends added", new_end("D"), new_end("Moves")),
        refused("67 two ends the association owns", end("meet", 0, "first"), end("meet", 1, "second")),
        refused("17 a route's points", route(1.0), route(2.0)),
        refused("17 qualifiers of one end", qualifier("x"), qualifier("y")),
        refused("17 a slot's values", e.slot("stock", "marks", json!(["1", "2", "3"])), e.slot("stock", "marks", json!(["1", "2", "4"]))),
        refused(
            "66 one value of a unique slot to 3 / another to 3",
            e.slot("stock", "marks", json!(["3", "2"])),
            e.slot("stock", "marks", json!(["1", "3"])),
        ),
        anew("67 two values of one stereotype property", e.grades(&["3", "2"]), e.grades(&["1", "4"])),
        anew("66 two values of a unique stereotype property to 3", e.grades(&["3", "2"]), e.grades(&["1", "3"])),
        refused("65 an ER literal / another", e.sizes(&["s", "m", "l"]), e.sizes(&["s", "m", "xl"])),
        refused("65 an ER literal / the same in another place", e.sizes(&["s", "m", "l"]), e.sizes(&["l", "s", "m"])),
        refused("65 each takes the other's literal out", e.sizes(&["s"]), e.sizes(&["m"])),
        refused("17 two descriptions", e.describe("List", "one"), e.describe("List", "two")),
        apart("17 descriptions of two elements", e.describe("List", "one"), e.describe("Moves", "two")),
        refused(
            "70 fields of two data values of a unique slot, both equal then",
            e.slot("stock", "prices", json!([money("3", "EUR"), money("2", "EUR")])),
            e.slot("stock", "prices", json!([money("1", "EUR"), money("3", "EUR")])),
        ),
        refused(
            "67 two fields of the data values of one slot",
            e.slot("stock", "prices", json!([money("1", "USD"), money("2", "EUR")])),
            e.slot("stock", "prices", json!([money("1", "EUR"), money("5", "EUR")])),
        ),
        refused("70 data values inside a data value", pocket("3", "2"), pocket("1", "3")),
        apart(
            "70 two slots of one object",
            e.slot("stock", "prices", json!([money("3", "EUR"), money("2", "EUR")])),
            e.slot("stock", "marks", json!(["1", "7"])),
        ),
        same("68 a value of a slot changed the same", e.slot("stock", "marks", json!(["1", "7"]))),
        same("65 the same ER literal", e.sizes(&["s", "m", "l"])),
        same("68 a field of a data value changed the same", e.slot("stock", "prices", json!([money("1", "EUR"), money("9", "EUR")]))),
        same("17 a key's columns changed the same", e.key(&["c1", "c2"])),
        (
            "a value changed and changed back by hand / another value",
            vec![],
            [
                vec![e.slot("stock", "marks", json!(["5", "2"])), e.slot("stock", "marks", json!(["1", "2"]))],
                vec![e.slot("stock", "marks", json!(["1", "3"]))],
            ],
            Want::Refused("model_order"),
        ),
        (
            "a value changed and undone / another value",
            vec![],
            [vec![e.slot("stock", "marks", json!(["5", "2"])), save(), undo()], vec![e.slot("stock", "marks", json!(["1", "3"]))]],
            clean(),
        ),
    ];
    // An end that becomes a shared whole must not be one to navigate to, whichever list says so.
    let end_of = |n: usize, what: &str, value: Json| {
        let mut p = json!({ "association": "$has", "end": n });
        p[what] = value;
        ("uml.association.set-end", p)
    };
    pairs.push((
        "82 one end of an association made navigable / the other a shared whole",
        vec![
            ("uml.association.add", json!({ "from": of("A"), "to": of("B"), "name": "has" })),
            end_of(0, "role", json!("a")),
            end_of(1, "role", json!("b")),
        ],
        [vec![end_of(0, "navigable", json!(true))], vec![end_of(1, "aggregation", json!("shared"))]],
        Want::Refused("model_order"),
    ));
    // What is said of two dependencies goes to the import both are converted into, whose list of
    // comments was not there when either was changed.
    let depends = |on: &str, name: &str| ("uml.dependency.add", json!({ "client": of("P"), "supplier": of(on), "name": name }));
    let convert = |it: &str| {
        let p = json!({ "relationship": it, "target_kind": "package_import", "visibility": "public", "survivor": "$import" });
        ("convert", p)
    };
    let one_import = || {
        let p = json!({ "relationship": "$second", "end": "target", "class": of("Q") });
        vec![convert("$first"), ("uml.relationship.reconnect", p), convert("$second")]
    };
    let said = || {
        let import = json!({ "importing_package": of("P"), "imported_package": of("Q"), "visibility": "public", "as": "import" });
        vec![
            ("uml.package-import.add", import),
            depends("Q", "first"),
            depends("R", "second"),
            e.describe("$first", "one"),
            e.describe("$second", "two"),
        ]
    };
    let after = |edits: Vec<Edit>| [edits, one_import()].concat();
    pairs.extend([
        (
            "83 the description of one dependency / of another, then both made one import",
            said(),
            [after(vec![e.describe("$first", "new")]), after(vec![e.describe("$second", "new")])],
            Want::Refused("model_order"),
        ),
        (
            "83 the description of one dependency / none, then both made one import",
            said(),
            [after(vec![e.describe("$first", "new")]), after(vec![])],
            Want::Refused("model_order"),
        ),
        ("83 the same", said(), [after(vec![]), after(vec![])], clean()),
    ]);
    // A foreign key of two columns, whose key the common version made.
    pairs.push((
        "17 a foreign key's columns",
        vec![
            e.table("from"),
            e.column("$from", "f1"),
            e.column("$from", "f2"),
            e.column("$from", "f3"),
            ("er.unique.add", json!({ "entity": of("wide"), "columns": [of("c1"), of("c2")], "name": "pk" })),
            ("er.foreign-key.add", json!({ "entity": "$from", "key": "$pk", "columns": ["$f1", "$f2"], "name": "fk" })),
        ],
        [
            vec![("er.foreign-key.set-key", json!({ "foreign_key": "$fk", "key": "$pk", "columns": ["$f1", "$f3"] }))],
            vec![("er.foreign-key.set-key", json!({ "foreign_key": "$fk", "key": "$pk", "columns": ["$f3", "$f2"] }))],
        ],
        Want::Refused("model_order"),
    ));
    // A stereotype's property of a data type takes each value as an expression's text.
    let costs = |one: &str, two: &str| {
        let p = json!({ "element": of("Graded"), "stereotype": of("Rated"), "property": "costs", "values": [one, two] });
        ("uml.stereotype.set-value", p)
    };
    let property = ("uml.attribute.add", json!({ "class": of("Rated"), "name": "costs", "type": of("Money"), "multiplicity": "*" }));
    pairs.push((
        "70 two values of a stereotype's property of a data type, both equal then",
        vec![property, costs("1", "2")],
        [vec![costs("3", "2")], vec![costs("1", "3")]],
        Want::Refused("model_claim"),
    ));
    // An object is not inside the value that names it.
    let object = |name: &str| ("uml.object.add", json!({ "package": of("R"), "name": name, "classifiers": ["$Being"] }));
    let friends = |names: [&str; 2]| e.slot("$ann", "friends", json!(names));
    pairs.push((
        "70 a value of an object that a value names / another value beside it",
        vec![
            e.class("R", "Being"),
            e.typed("$Being", "size", "Integer"),
            ("uml.attribute.add", json!({ "class": "$Being", "name": "friends", "type": "$Being", "multiplicity": "*" })),
            object("ann"),
            object("bob"),
            object("cid"),
            object("dan"),
            e.slot("$bob", "size", json!(["1"])),
            friends(["$bob", "$cid"]),
        ],
        [vec![e.slot("$bob", "size", json!(["2"]))], vec![friends(["$bob", "$dan"])]],
        clean(),
    ));
    hold("merge-whole", &all, &pairs);
}

/// What a single property holds, such as a default value, a bound or a primary key, has no place of
/// its own: it comes and goes with its holder's value, so two branches that both change it, or one
/// that changes it while the other removes its holder, are refused, and a holder moved, reordered or
/// renamed beside it is not.
#[test]
fn what_a_single_property_holds_merges_with_its_holder() {
    let all = crowd();
    let o = &all.1;
    let e = Do(o);
    let of = |name: &str| o[name].clone();
    let set = |what: &str, value: &str| e.attribute_set("$n", what, value);
    let number = || vec![e.attribute("Moves", "m0"), e.typed("Moves", "n", "Integer"), set("default", "1"), set("multiplicity", "2..5")];
    let attributes = |names: &'static str| reads(json!(of("Moves")), class::OWNED_ATTRIBUTE, names);
    let in_front = ("uml.attribute.add", json!({ "class": of("Moves"), "name": "front", "at": 0 }));
    let pair = |what: &'static str, one: Edit, other: Edit, want: Want| -> Pair { (what, number(), [vec![one], vec![other]], want) };
    let to = |at: usize| e.attribute_to("$n", at);
    let none = |what: &'static str, one: Edit, other: Edit, want: Want| -> Pair { (what, vec![], [vec![one], vec![other]], want) };
    let key = |name: &str| ("er.primary-key.set", json!({ "entity": of("t1"), "columns": [of("t1 key")], "name": name }));
    let unkeyed = || ("er.primary-key.remove", json!({ "entity": of("t1") }));
    let table = |name: &str| ("er.entity.rename", json!({ "entity": of("t1"), "name": name }));
    let pairs: Vec<Pair> = vec![
        pair("a default / another", set("default", "2"), set("default", "3"), Want::Refused("uml_property")),
        pair("a default / the same", set("default", "2"), set("default", "2"), Want::Refused("uml_property")),
        pair("a default taken away / another", set("default", ""), set("default", "3"), Want::Refused("uml_property")),
        pair("a default taken away / the attribute reordered", set("default", ""), to(0), attributes("n m0")),
        pair("a default / an attribute added before it", set("default", "2"), in_front, attributes("front m0 n")),
        pair("a default / the attribute removed", set("default", "2"), e.remove("$n"), Want::Refused("uml_property")),
        pair("a default / the attribute renamed", set("default", "2"), set("name", "m"), clean()),
        pair("a default / its class to another package", set("default", "2"), e.class_to("Moves", "Q"), clean()),
        pair("a default / its class removed", set("default", "2"), e.remove("Moves"), Want::Refused("uml_property")),
        pair("a default / its class's package removed, so it goes up", set("default", "2"), e.remove("R"), clean()),
        pair("a default / a bound", set("default", "2"), set("multiplicity", "3..5"), clean()),
        pair("bounds / other bounds", set("multiplicity", "3..5"), set("multiplicity", "2..6"), Want::Refused("uml_property")),
        pair("a bound / another", set("multiplicity", "3..5"), set("multiplicity", "4..5"), Want::Refused("uml_property")),
        pair("bounds taken away / the class renamed", set("multiplicity", ""), e.class_named("Moves", "Goes"), clean()),
        none("a first default each", e.attribute_set("a1", "default", "x"), e.attribute_set("a1", "default", "y"), Want::Refused("uml_property")),
        none("a key's name / another", key("one"), key("other"), Want::Refused("er_primary_key")),
        none("a key taken away / its name", unkeyed(), key("other"), Want::Refused("model_part")),
        none("a key taken away / its table renamed", unkeyed(), table("new"), clean()),
        none("a key's name / its table renamed", key("one"), table("new"), clean()),
        none("a key's name / its table removed", key("one"), ("er.entity.remove", json!({ "entity": of("t1") })), Want::Refused("model_part")),
        none(
            "a key's columns / its table removed",
            e.key(&["c1", "c2"]),
            ("er.entity.remove", json!({ "entity": of("wide") })),
            Want::Refused("model_order"),
        ),
    ];
    hold("merge-singles", &all, &pairs);
}

/// Packages at the top and one inside another named Types, primitive types of the built-in names and
/// others, and no package Types that would hold the built-in ones.
pub(super) fn kinds() -> (Session, Named) {
    let mut s = archforge_notations::NOTATIONS.new_project_session("Kinds", ids(0)).unwrap();
    let mut o = Named::new();
    for (name, parent) in [("Kinds", ""), ("Outer", ""), ("Else", "")] {
        o.insert(name, run(&mut s, "uml.package.add", json!({ "name": name, "parent": parent })));
    }
    let inner = |s: &mut Session, name: &str, parent: &str| run(s, "uml.package.add", json!({ "name": name, "parent": parent }));
    o.insert("inner Types", inner(&mut s, "Types", &o["Outer"]));
    o.insert("beside", inner(&mut s, "Beside", &o["Outer"]));
    o.insert("Holder", run(&mut s, "uml.class.add", json!({ "package": o["Else"], "name": "Holder" })));
    for (name, package) in [("Number", "Kinds"), ("inner Number", "inner Types")] {
        o.insert(name, run(&mut s, "uml.primitive-type.add", json!({ "package": o[package], "name": "Number" })));
    }
    let loose = [("Integer", "loose Integer"), ("String", "loose String"), ("Boolean", "loose Boolean"), ("Real", "loose Real")];
    for (name, key) in loose.into_iter().chain([("UnlimitedNatural", "loose UnlimitedNatural")]) {
        o.insert(key, run(&mut s, "uml.primitive-type.add", json!({ "package": o["Else"], "name": name })));
    }
    assert_eq!(archforge_uml::members::types_package(s.doc()), None, "no package Types at the top yet");
    (s, o)
}

/// A type of the person's own never turns into a built-in one through a merge: whatever makes a
/// package Types on one branch meets whatever gives it a primitive type of a built-in name on the
/// other, undone and restored steps among them, for each of the built-in names.
#[test]
fn a_type_of_the_persons_own_never_becomes_a_built_in_one_through_a_merge() {
    let all = kinds();
    let e = Do(&all.1);
    // The three ways a package becomes Types, with the package and a primitive type it has.
    let ways: [(&str, &str, &str, fn(&Do) -> Edit); 3] = [
        ("renamed to Types", "Kinds", "Number", |e| e.package_named("Kinds", "Types")),
        ("a package Types moved to the top", "inner Types", "inner Number", |e| e.package_to("inner Types", "")),
        ("what holds a package Types removed", "inner Types", "inner Number", |e| e.remove("Outer")),
    ];
    let builtin = archforge_uml::members::BUILT_IN;
    let refused = || Want::Refused("model_rest");
    let mut pairs: Vec<Pair> = Vec::new();
    for (w, (_, package, number, becomes)) in ways.iter().enumerate() {
        let becomes = || vec![becomes(&e)];
        for (n, name) in builtin.into_iter().enumerate() {
            // Each way with each kind of step, and each name in some of them.
            let loose = format!("loose {name}");
            let steps: [(&str, Vec<Edit>, Vec<Edit>); 7] = [
                ("71 a package becomes Types / a type is added", vec![], vec![e.primitive(package, name)]),
                ("72 a package becomes Types / a type is renamed", vec![], vec![e.primitive_named(number, name)]),
                ("72 a package becomes Types / a type is moved in", vec![], vec![e.primitive_to(&loose, package)]),
                ("72 a package becomes Types / it is made a type's owner", vec![], vec![e.owner(&loose, package)]),
                (
                    "72 a package becomes Types / an added type is brought back by undo",
                    vec![e.primitive(package, name), e.remove(&format!("${name}"))],
                    vec![undo()],
                ),
                (
                    "72 a package becomes Types / one is brought back by restoring",
                    vec![e.primitive(package, name), save(), e.remove(&format!("${name}"))],
                    vec![restore(1)],
                ),
                (
                    "78 a package becomes Types / a renamed type's removal is undone",
                    vec![e.primitive_named(number, name), e.remove(number)],
                    vec![undo()],
                ),
            ];
            for (k, (what, common, step)) in steps.into_iter().enumerate() {
                if (k + w) % builtin.len() == n {
                    // The side that undoes goes on in the session that made the common version.
                    pairs.push((what, common, [step, becomes()], refused()));
                }
            }
        }
    }
    // The package becomes Types by undo or restore of its other name.
    let away = || vec![e.package_named("Kinds", "Types"), save(), e.package_named("Kinds", "X")];
    for (what, back) in
        [("77 the name Types back by undo / a type added", undo()), ("77 the name Types back by restoring / a type added", restore(1))]
    {
        pairs.push((what, away(), [vec![back.clone()], vec![e.primitive("Kinds", "Integer")]], refused()));
        pairs.push((what, away(), [vec![back], vec![e.primitive_to("loose Real", "Kinds")]], refused()));
    }
    let with = |name: &str| vec![e.primitive("Kinds", name)];
    pairs.extend([
        ("73 adds Integer / renames the package", vec![], [with("Integer"), vec![e.package_named("Kinds", "Sorts")]], refused()),
        ("73 adds Integer / moves the package", vec![], [with("Integer"), vec![e.package_to("Kinds", "Else")]], refused()),
        (
            "73 moves one out / renames the package",
            with("Integer"),
            [vec![e.primitive_to("$Integer", "beside")], vec![e.package_named("Kinds", "Sorts")]],
            refused(),
        ),
        ("73 removes one / renames the package", with("Integer"), [vec![e.remove("$Integer")], vec![e.package_named("Kinds", "Sorts")]], refused()),
        (
            "73 gives one another name / renames the package",
            with("Integer"),
            [vec![e.primitive_named("$Integer", "Whole")], vec![e.package_named("Kinds", "Sorts")]],
            refused(),
        ),
        // One built-in type's name for another's changes nothing of what the type is: it was the person's own
        // and is, as the package is Types on neither.
        (
            "73 gives Integer the name String / renames the package",
            with("Integer"),
            [vec![e.primitive_named("$Integer", "String")], vec![e.package_named("Kinds", "Sorts")]],
            clean(),
        ),
        (
            "73 makes another package one's owner / moves the package",
            with("Integer"),
            [vec![e.owner("$Integer", "beside")], vec![e.package_to("Kinds", "Else")]],
            refused(),
        ),
    ]);
    pairs.extend([
        ("79 adds Integer / adds String", vec![], [with("Integer"), with("String")], clean()),
        (
            "79 moves one out / removes another",
            [with("Integer"), with("Real")].concat(),
            [vec![e.primitive_to("$Integer", "beside")], vec![e.remove("$Real")]],
            clean(),
        ),
        ("79 adds Integer / renames String there", with("String"), [with("Integer"), vec![e.primitive_named("$String", "Text")]], clean()),
        ("79 adds Integer / moves String out", with("String"), [with("Integer"), vec![e.primitive_to("$String", "beside")]], clean()),
        ("adds a type of another name / renames the package", vec![], [with("Whole"), vec![e.package_named("Kinds", "Sorts")]], clean()),
        ("reorders beside / adds Integer", vec![e.class("Kinds", "C")], [with("Integer"), vec![e.class_named("$C", "D")]], clean()),
        (
            "75 adds a class Integer / the package becomes Types",
            vec![],
            [vec![e.class("Kinds", "Integer")], vec![e.package_named("Kinds", "Types")]],
            clean(),
        ),
        ("75 adds a type integer / the package becomes Types", vec![], [with("integer"), vec![e.package_named("Kinds", "Types")]], clean()),
        (
            "74 a first use of Integer, Types being there / of String",
            vec![e.typed("Holder", "r", "Real")],
            [vec![e.typed("Holder", "n", "Integer")], vec![e.typed("Holder", "t", "String")]],
            clean(),
        ),
        (
            "74 a first use of Integer / another class beside Types",
            vec![e.typed("Holder", "r", "Real")],
            [vec![e.typed("Holder", "n", "Integer")], vec![e.package("", "More")]],
            clean(),
        ),
    ]);
    for name in builtin {
        let first_use = || vec![e.typed("Holder", "n", name)];
        for (what, away) in [
            ("76 a first use in an empty Types / Types renamed", e.package_named("$Types", "Sorts")),
            ("76 a first use in an empty Types / Types moved", e.package_to("$Types", "Else")),
            ("76 a first use in an empty Types / Types removed", e.remove("$Types")),
        ] {
            pairs.push((what, vec![e.package("", "Types")], [first_use(), vec![away]], refused()));
        }
    }
    hold("merge-kinds", &all, &pairs);
}

/// The one way a clean merge leaves a built-in type out of reach, and the way back. A class, or a type
/// in another case, stands where the built-in one would: using that is refused, naming what is in the
/// way, until it is renamed.
#[test]
fn a_built_in_type_a_merge_put_out_of_reach_is_used_again() {
    let schema = schema();
    let merged = |name: &str, edits: [Edit; 2]| {
        let (s, o) = kinds();
        let env = Env::new(name);
        let first = rows_of(s.doc(), &schema);
        let project = project_of(&env, &schema, "Again", &first);
        let mut lines = [("one", 1 << 40), ("other", 1 << 41)]
            .map(|(branch, start)| Line::new(&project, &schema, branch, "main", std::slice::from_ref(&first), start));
        for (line, edit) in lines.iter_mut().zip(&edits) {
            line.does(edit);
            line.save();
        }
        let sides = [&lines[0].versions[1], &lines[1].versions[1]];
        let found = joined(&project, &schema, &Base::One(first.clone()), sides, ["one", "other"]).unwrap().unwrap();
        project.close().unwrap();
        (found.session, o)
    };
    let (_, o) = kinds();
    let e = Do(&o);
    let named = |s: &Session, class: ClassId, name: &str| -> Vec<Obj> {
        s.doc().alive().filter(|x| s.doc().class_of(*x) == Ok(class) && archforge_core::name_of(s.doc(), *x) == name).collect()
    };
    let built_in = |s: &Session, o: &Obj| archforge_uml::members::is_built_in(s.doc(), *o);
    let id = |s: &Session, o: Obj| s.doc().uuid(o).unwrap().to_string();

    for (way, stands) in [("class", e.class("Kinds", "Integer")), ("case", e.primitive("Kinds", "integer"))] {
        let (mut s, o) = merged(&format!("merge-again-{way}"), [stands, e.package_named("Kinds", "Types")]);
        let (command, p) = e.typed("Holder", "n", "Integer");
        let refused = s.execute(command, &p).unwrap_err().to_string();
        assert!(refused.to_lowercase().contains("integer") && refused.contains("Types"), "{refused}");
        let in_the_way =
            if way == "class" { named(&s, archforge_uml::CLASS, "Integer") } else { named(&s, archforge_uml::PRIMITIVE_TYPE, "integer") };
        let at = id(&s, in_the_way[0]);
        let (rename, key) = if way == "class" { ("uml.class.rename", "class") } else { ("uml.primitive-type.rename", "primitive_type") };
        let mut p = json!({ "name": "Whole" });
        p[key] = json!(at);
        run(&mut s, rename, p);
        let (command, p) = e.typed("Holder", "n", "Integer");
        run(&mut s, command, p);
        let made = named(&s, archforge_uml::PRIMITIVE_TYPE, "Integer");
        let kinds = Uuid::parse(&o["Kinds"]).unwrap();
        let there = |x: &&Obj| s.doc().container(**x).unwrap().is_some_and(|(p, _)| s.doc().uuid(p) == Ok(kinds));
        assert!(made.iter().find(there).is_some_and(|x| built_in(&s, x)), "the built-in type, in the package that became Types");
    }
}

/// An entry put between two that both branches added at one place, and that so have one rank, stays
/// between them, on two branches at once too, and a third merge takes both on.
#[test]
fn entries_between_two_of_one_rank_stay_between_them() {
    let env = Env::new("merge-between");
    let schema = schema();
    let (s, o) = crowd();
    let e = Do(&o);
    let first = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Between", &first);
    let mut lines = [("one", 1 << 40), ("other", 1 << 41)]
        .map(|(branch, start)| Line::new(&project, &schema, branch, "main", std::slice::from_ref(&first), start));
    for (line, name) in lines.iter_mut().zip(["X", "Y"]) {
        line.does(&e.attribute("List", name));
        line.save();
    }
    let sides = [&lines[0].versions[1], &lines[1].versions[1]];
    let level = joined(&project, &schema, &Base::One(first.clone()), sides, ["one", "other"]).unwrap().unwrap().rows;
    let mut lines = [("one-more", 1 << 42), ("other-more", 1 << 43)]
        .map(|(branch, start)| Line::new(&project, &schema, branch, "one-takes-other", std::slice::from_ref(&level), start));
    // X stands at 8, after the class's eight attributes, and Y after it.
    for (line, names) in lines.iter_mut().zip([["M1", "M2"], ["N1", "N2"]]) {
        for (name, at) in names.into_iter().zip(9..) {
            line.does(&("uml.attribute.add", json!({ "class": o["List"], "name": name, "at": at })));
        }
        line.save();
    }
    let sides = [&lines[0].versions[1], &lines[1].versions[1]];
    let found = joined(&project, &schema, &Base::One(level.clone()), sides, ["one-more", "other-more"]).unwrap().unwrap();
    let st = found.session.doc();
    let list = st.by_uuid(Uuid::parse(&o["List"]).unwrap()).unwrap();
    let names: Vec<String> =
        st.list(list, class::OWNED_ATTRIBUTE).unwrap().iter().filter_map(Value::as_ref).map(|a| archforge_core::name_of(st, a)).collect();
    assert_eq!(names[8..], ["X", "M1", "N1", "M2", "N2", "Y"]);
    project.close().unwrap();
}

/// Two people each draw a package's first structure diagram, on a branch of its own: both diagrams
/// stay, the project opens with the finding that there is more than one default diagram, and choosing
/// either of them clears it. Saved and opened again, all is there.
#[test]
fn two_first_diagrams_of_one_package_merge_and_one_is_chosen() {
    let env = Env::new("merge-first");
    let schema = schema();
    let (s, o) = crowd();
    let e = Do(&o);
    let first = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "First", &first);
    let mut lines = [("one", 1 << 40), ("other", 1 << 41)]
        .map(|(branch, start)| Line::new(&project, &schema, branch, "main", std::slice::from_ref(&first), start));
    for (line, name) in lines.iter_mut().zip(["X", "Y"]) {
        line.does(&e.diagram("P", name));
        line.save();
    }
    let sides = [&lines[0].versions[1], &lines[1].versions[1]];
    let found = joined(&project, &schema, &Base::One(first.clone()), sides, ["one", "other"]).unwrap().unwrap();
    assert_eq!(found.findings, ["default_diagram_duplicate"]);
    let path = project.path().to_path_buf();
    project.set_current_branch(SafeBranch::typed("one-takes-other").unwrap());
    for chosen in [&lines[0].made["X"], &lines[1].made["Y"]] {
        let mut s = archforge_notations::NOTATIONS.session_from_rows(&found.rows, ids(1 << 57)).unwrap();
        let at = json!({ "history": s.history(), "revision": s.revision() });
        run(&mut s, "uml.package.default.set", json!({ "package": o["P"], "diagram": chosen, "expected_revision": at }));
        project.write_model(&schema, &rows_of(s.doc(), &schema)).unwrap();
        assert!(project.commit("Chosen").unwrap());
        let read = project.read_model(&schema).unwrap();
        let mut again = archforge_notations::NOTATIONS.session_from_rows_diagnosed(&read, ids(1 << 56), |_| {}).unwrap();
        assert_eq!(again.problems, [], "chosen");
        let default = again.session.execute("uml.package.default.get", &json!({ "package": o["P"] })).unwrap().value;
        assert_eq!(default["diagram"]["id"].as_str().or(default["diagram"].as_str()), Some(chosen.as_str()), "{default}");
    }
    assert!(path.exists());
    project.close().unwrap();
}

/// Two branches that each add the last one a limit allows end one over it: the merge is clean, the
/// project opens and saves, one can be removed, and none can be added.
#[test]
fn two_last_entries_of_a_limit_merge_to_one_over_it() {
    let env = Env::new("merge-limits");
    let schema = schema();
    let (mut s, mut o) = crowd();
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Full" }));
    let stereotype = |s: &mut Session, name: String| run(s, "uml.stereotype.add", json!({ "profile": profile, "name": name, "extends": ["Class"] }));
    let made: Vec<String> = (0..255).map(|n| stereotype(&mut s, format!("s{n}"))).collect();
    let enumeration = run(&mut s, "uml.enumeration.add", json!({ "package": o["R"], "name": "Full" }));
    for n in 0..255 {
        run(&mut s, "uml.literal.add", json!({ "enumeration": enumeration, "name": format!("l{n}") }));
    }
    run(&mut s, "uml.profile.apply", json!({ "package": o["R"], "profile": profile }));
    for id in &made[..31] {
        run(&mut s, "uml.stereotype.apply", json!({ "element": o["Moves"], "stereotype": id }));
    }
    o.insert("Full", enumeration);
    let first = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Limits", &first);
    let last = |name: &str, n: usize| -> Vec<Edit> {
        vec![
            ("uml.literal.add", json!({ "enumeration": o["Full"], "name": name })),
            ("uml.stereotype.add", json!({ "profile": profile, "name": format!("s{name}"), "extends": ["Class"] })),
            ("uml.stereotype.apply", json!({ "element": o["Moves"], "stereotype": made[n] })),
        ]
    };
    let mut lines = [("one", 1 << 40), ("other", 1 << 41)]
        .map(|(branch, start)| Line::new(&project, &schema, branch, "main", std::slice::from_ref(&first), start));
    for (line, edits) in lines.iter_mut().zip([last("x", 40), last("y", 41)]) {
        edits.iter().for_each(|edit| line.does(edit));
        for (command, p) in last("z", 42) {
            line.s.execute(command, &p).expect_err("the limit is reached");
        }
        line.save();
    }
    let sides = [&lines[0].versions[1], &lines[1].versions[1]];
    let mut found = joined(&project, &schema, &Base::One(first.clone()), sides, ["one", "other"]).unwrap().unwrap();
    let s = &mut found.session;
    for (command, p) in last("z", 42) {
        s.execute(command, &p).expect_err("one over the limit");
    }
    // The literals of the enumeration, the profile's stereotypes, each with what it extends, and the
    // stereotypes applied to one class.
    let counted = |s: &mut Session| {
        let applied = s.execute("uml.stereotype.list-applied", &json!({ "element": o["Moves"] })).unwrap().value;
        let applied = applied.as_object().and_then(|v| v.values().find_map(Json::as_array)).map(Vec::len);
        let st = s.doc();
        let of = |id: &str, list: PropId| st.list_len(st.by_uuid(Uuid::parse(id).unwrap()).unwrap(), list).unwrap();
        (of(&o["Full"], enumeration::OWNED_LITERAL), of(&profile, package::PACKAGED_ELEMENT), applied)
    };
    assert_eq!(counted(s), (257, 2 * 257, Some(33)));
    for name in ["x", "sx"] {
        run(s, "element.remove", json!({ "ids": [lines[0].made[name]] }));
    }
    run(s, "uml.stereotype.unapply", json!({ "element": o["Moves"], "stereotype": made[41] }));
    project.set_current_branch(SafeBranch::typed("one-takes-other").unwrap());
    project.write_model(&schema, &rows_of(s.doc(), &schema)).unwrap();
    assert!(project.commit("One less").unwrap());
    let mut again = archforge_notations::NOTATIONS.session_from_rows(&project.read_model(&schema).unwrap(), ids(1 << 57)).unwrap();
    assert_eq!(counted(&mut again), (256, 2 * 256, Some(32)));
    project.close().unwrap();
}

/// What no command does is done here by hand, on a branch of its own from main, whose rows are
/// `base`: each of `steps` is one command and is saved as a version.
fn by_hand(project: &Project, schema: &ModelSchema, branch: &str, base: &rows::Rows, start: u64, steps: &[&dyn Fn(&mut Store)]) -> rows::Rows {
    working(project).query_drop(format!("CALL DOLT_BRANCH('{branch}')")).unwrap();
    let empty = archforge_notations::NOTATIONS.store(ids(start)).unwrap();
    let mut st = rows::restore_into_empty(empty, base, schema.tables(), &schema.junctions()).unwrap();
    project.set_current_branch(SafeBranch::typed(branch).unwrap());
    for step in steps {
        st.transaction(|st| {
            step(st);
            Ok(())
        })
        .unwrap();
        project.write_model(schema, &rows_of(&st, schema)).unwrap();
        assert!(project.commit(branch).unwrap());
    }
    project.set_current_branch(SafeBranch::default());
    rows_of(&st, schema)
}

/// No command changes any but the first comment of an element, so a file's second one is changed
/// here by hand: two comments of one element are one list, and two changes in it are refused.
#[test]
fn two_comments_of_one_element_are_one_list() {
    let env = Env::new("merge-comments");
    let schema = schema();
    let (s, o) = crowd();
    let list = Uuid::parse(&o["List"]).unwrap();
    let project = project_of(&env, &schema, "Comments", &rows_of(s.doc(), &schema));
    let comments = |st: &mut Store| {
        let owner = st.by_uuid(list).unwrap();
        for text in ["first", "second"] {
            let comment = st.create(archforge_uml::COMMENT).unwrap();
            st.set(comment, archforge_uml::comment::BODY, Value::str(text)).unwrap();
            st.push(owner, archforge_uml::element::OWNED_COMMENT, Value::Ref(comment)).unwrap();
        }
    };
    let base = by_hand(&project, &schema, "both", &rows_of(s.doc(), &schema), 1 << 30, &[&comments]);
    merge(&project, "both").unwrap();
    for (branch, at, start) in [("one", 0, 1 << 40), ("other", 1, 1 << 41)] {
        let said = |st: &mut Store| {
            let owner = st.by_uuid(list).unwrap();
            let comment = st.list(owner, archforge_uml::element::OWNED_COMMENT).unwrap()[at].as_ref().unwrap();
            st.set(comment, archforge_uml::comment::BODY, Value::str(branch)).unwrap();
        };
        by_hand(&project, &schema, branch, &base, start, &[&said]);
    }
    for (into, from) in [("one", "other"), ("other", "one")] {
        assert_eq!(stops(&project, into, from), (BTreeSet::from(["model_order".to_string()]), BTreeSet::new()));
        merged(&project, &schema, into, from).expect_err("two changes of one list");
    }
    project.close().unwrap();
}

/// 28: one branch gives a list another order, the other takes an entry out of it, saves, and puts it
/// back in another place: two orders of one list, and the merge is refused. No command puts an entry
/// that left a list back where it is to go, so it is done here by hand. Put back beside an addition,
/// it stands where it was put.
#[test]
fn an_entry_taken_out_and_put_back_elsewhere_is_another_order() {
    let env = Env::new("merge-back");
    let schema = schema();
    let (s, o) = crowd();
    let [list, loose, a1, a5] = ["List", "Loose", "a1", "a5"].map(|name| Uuid::parse(&o[name]).unwrap());
    let base = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Back", &base);
    let attributes = class::OWNED_ATTRIBUTE;
    let puts = |st: &mut Store, what: Uuid, into: Uuid, at: u32| {
        let [what, into] = [what, into].map(|id| st.by_uuid(id).unwrap());
        st.insert(into, attributes, at, Value::Ref(what)).unwrap();
    };
    let reordered = |st: &mut Store| {
        let (list, a5) = (st.by_uuid(list).unwrap(), st.by_uuid(a5).unwrap());
        let at = st.list(list, attributes).unwrap().iter().position(|v| v.as_ref() == Some(a5)).unwrap();
        st.move_item(list, attributes, at as u32, 0).unwrap();
    };
    let added = |st: &mut Store| {
        let new = st.create(archforge_uml::PROPERTY).unwrap();
        st.set(new, archforge_uml::named_element::NAME, Value::str("X")).unwrap();
        st.push(st.by_uuid(list).unwrap(), attributes, Value::Ref(new)).unwrap();
    };
    by_hand(&project, &schema, "reorders", &base, 1 << 40, &[&reordered]);
    by_hand(&project, &schema, "adds", &base, 1 << 41, &[&added]);
    by_hand(&project, &schema, "back", &base, 1 << 42, &[&|st| puts(st, a1, loose, 1), &|st| puts(st, a1, list, 2)]);
    for (into, from) in [("reorders", "back"), ("back", "reorders")] {
        assert_eq!(stops(&project, into, from), (BTreeSet::from(["model_order".to_string()]), BTreeSet::new()));
        merged(&project, &schema, into, from).expect_err("two orders of one list");
    }
    let opened = merged_alike(&project, &schema, "adds", "back");
    let st = opened.doc();
    let names: Vec<String> =
        st.list(st.by_uuid(list).unwrap(), attributes).unwrap().iter().filter_map(Value::as_ref).map(|a| archforge_core::name_of(st, a)).collect();
    assert_eq!(names, ["a2", "a3", "a1", "a4", "a5", "marks", "prices", "pockets", "X"]);
    project.close().unwrap();
}

/// Every table a project has of its model now, but for the marks of unsaved work, which are new with
/// each write: its hash, which says that nothing at all differs, and its cells, a row as text, which
/// say what does.
fn stored(project: &Project) -> BTreeMap<String, (String, BTreeSet<String>)> {
    let mut c = working(project);
    let tables: Vec<String> = c.query("SHOW TABLES").unwrap();
    let of = |table: String| {
        let hash: String = c.query_first(format!("SELECT DOLT_HASHOF_TABLE('{table}')")).unwrap().unwrap();
        let rows: Vec<mysql::Row> = c.query(format!("SELECT * FROM `{table}`")).unwrap();
        let text = |row: mysql::Row| row.unwrap().iter().map(|cell| cell.as_sql(true)).collect::<Vec<_>>().join(", ");
        (table, (hash, rows.into_iter().map(text).collect()))
    };
    tables.into_iter().filter(|table| table != "model_work").map(of).collect()
}

/// What is stored beside the model's own cells, places, marks, digests, claims, anchors and rests, is
/// what the model says and nothing of the way there: edits undone leave nothing unsaved, redone they
/// are what was saved, and a version restored is stored as it was, cell by cell. What a step makes
/// under a fixed id is the same again too, after its undo and after it was taken back.
#[test]
fn undo_redo_and_a_restored_version_store_the_same_rows_again() {
    let (_, o) = crowd();
    let e = Do(&o);
    let edits = vec![
        e.attribute("List", "X"),
        e.attribute_to("a5", 0),
        e.class_to("A", "Q"),
        e.package_to("Q", "R"),
        e.remove("P"),
        e.slot("stock", "marks", json!(["7", "2"])),
        e.sizes(&["s"]),
        e.primitive("R", "Real"),
        e.primitive("Shown", "Integer"),
        e.package_named("R", "Rest"),
        e.package_to("Shown", "R"),
        e.typed("Loose", "first use", "UnlimitedNatural"),
        ("uml.stereotype.set", json!({ "stereotype": o["Entity"], "extends": ["Class", "Package"] })),
        ("uml.stereotype.set", json!({ "stereotype": o["Entity"], "name": "Renamed" })),
        ("uml.stereotype.set", json!({ "stereotype": o["Entity"], "profile": o["Other"] })),
        e.object_named("nobody", "N"),
        e.drop_diagram("Typed"),
        e.retype("Untyped", "package"),
        e.remove("stock"),
        e.remove("List"),
        e.remove("R"),
    ];
    store_the_same_again("same-again", crowd(), &edits);
    let (_, o) = same_step::unused();
    let e = Do(&o);
    let flags =
        |unique: bool| ("er.attribute.set-flags", json!({ "attribute": o["mail"], "primary_key": false, "nullable": "auto", "unique": unique }));
    let extends = |metaclasses: &[&str]| ("uml.stereotype.set", json!({ "stereotype": o["First"], "extends": metaclasses }));
    let edits = vec![
        extends(&["Class"]),
        flags(true),
        ("er.relationship.collapse", json!({ "entity": o["between"] })),
        extends(&[]),
        flags(false),
        extends(&["Class", "Association"]),
        ("er.unique.add", json!({ "entity": o["left"], "columns": [o["phone"]] })),
        flags(true),
        e.remove("First"),
    ];
    store_the_same_again("same-step-again", same_step::unused(), &edits);
}

/// Does `edits` one by one in a project that holds the model of `s`, saves each, undoes all, does all
/// again and restores the first version: at each step the project has the cells it had there before.
fn store_the_same_again(name: &str, (s, _): (Session, Named), edits: &[Edit]) {
    let env = Env::new(name);
    let schema = schema();
    let first = rows_of(s.doc(), &schema);
    let project = project_of(&env, &schema, "Again", &first);
    type Stored = BTreeMap<String, (String, BTreeSet<String>)>;
    let stored = |s: &Session| {
        project.write_model(&schema, &rows_of(s.doc(), &schema)).unwrap();
        stored(&project)
    };
    let same = |now: &Stored, then: &Stored, what: &str| {
        for (table, (_, rows)) in then {
            assert_eq!(now.get(table).map(|(_, rows)| rows), Some(rows), "{what}: {table}");
        }
        assert!(now == then, "{what}: a table more, or one made in another way");
    };
    let mut s = archforge_notations::NOTATIONS.session_from_rows(&first, ids(1 << 40)).unwrap();
    let (before, version) = (stored(&s), head_of(&project));
    assert!(before["model_anchor"].1.len() > 2 && before.contains_key("model_rest"));
    let mut after = Vec::new();
    for edit in edits {
        make(&mut s, std::slice::from_ref(edit));
        after.push(stored(&s));
    }
    assert_eq!(after.iter().collect::<BTreeSet<_>>().len(), edits.len(), "each edit is stored");
    for table in ["model_part", "model_claim", "model_order", "model_anchor", "model_rest"] {
        let states: BTreeSet<_> = after.iter().map(|tables| &tables[table]).collect();
        assert!(states.len() > 1, "the edits change {table}");
    }
    for n in (0..edits.len()).rev() {
        s.undo().unwrap();
        same(&stored(&s), n.checked_sub(1).map_or(&before, |n| &after[n]), &format!("{} undone", edits[n].0));
    }
    assert!(!project.has_unsaved().unwrap(), "undone, nothing is left unsaved");
    for (edit, after) in edits.iter().zip(&after) {
        s.redo().unwrap();
        same(&stored(&s), after, &format!("{} redone", edit.0));
    }
    assert!(project.commit("All").unwrap());
    let last = head_of(&project);
    for (version, was) in [(version, &before), (last, &after[edits.len() - 1])] {
        let rows = project.read_model_at(&schema, &version).unwrap();
        let restored = archforge_notations::NOTATIONS.session_from_rows(&rows, ids(1 << 41)).unwrap();
        // A table a version has stays, empty, and in the list of the tables in use.
        let held = |mut tables: Stored| {
            tables.retain(|table, (_, rows)| table != "model_tables" && !rows.is_empty());
            tables
        };
        same(&held(stored(&restored)), &held(was.clone()), "a version restored");
    }
    project.close().unwrap();
}

/// `rows` in the order a project gives them: by element, and each list by its owner.
pub(super) fn sorted(rows: &rows::Rows) -> rows::Rows {
    let mut rows = rows.clone();
    let id = |row: &Vec<rows::Cell>| if let rows::Cell::Id(id) = row[0] { id } else { Uuid([0; 16]) };
    rows.tables.iter_mut().for_each(|table| table.sort_by_key(id));
    for (entries, ranks) in rows.junctions.iter_mut().zip(&mut rows.order.ranks) {
        let mut both: Vec<_> = entries.drain(..).zip(ranks.drain(..).map(Some).chain(std::iter::repeat(None))).collect();
        both.sort_by_key(|((owner, at, _), _)| (*owner, *at));
        for (entry, rank) in both {
            entries.push(entry);
            ranks.extend(rank);
        }
    }
    rows.order.marks.iter_mut().for_each(|marks| marks.sort_by_key(|(owner, _)| *owner));
    rows
}

/// Where two versions' rows differ, for a failure to say.
fn apart(schema: &ModelSchema, one: &rows::Rows, other: &rows::Rows) -> String {
    let mut said = Vec::new();
    for (n, table) in schema.tables().iter().enumerate() {
        for (a, b) in one.tables[n].iter().zip(&other.tables[n]).filter(|(a, b)| a != b) {
            said.push(format!("{}: {a:?} / {b:?}", table.name));
        }
        if one.tables[n].len() != other.tables[n].len() {
            said.push(format!("{}: {} rows / {}", table.name, one.tables[n].len(), other.tables[n].len()));
        }
    }
    for (n, junction) in schema.junctions().iter().enumerate() {
        if one.junctions[n] != other.junctions[n] {
            said.push(format!("{}: {:?} / {:?}", junction.name, one.junctions[n], other.junctions[n]));
        }
        if one.order.ranks[n] != other.order.ranks[n] {
            said.push(format!("{}'s ranks: {:?} / {:?}", junction.name, one.order.ranks[n], other.order.ranks[n]));
        }
        if one.order.marks[n] != other.order.marks[n] {
            said.push(format!("{}'s marks: {:?} / {:?}", junction.name, one.order.marks[n], other.order.marks[n]));
        }
    }
    if one.order.tree != other.order.tree {
        said.push(format!("the tree's mark: {:?} / {:?}", one.order.tree, other.order.tree));
    }
    said.join("\n")
}
