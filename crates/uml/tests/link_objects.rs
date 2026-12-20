#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::collections::BTreeSet;

use archforge_diagram::figure::{Line, Text};
use archforge_diagram::{Notation, ProjectView};
use archforge_engine::{CommandError, EndMend, EngineError, Options, Reason, Session, SlotRule, ValueMisfit};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::values::{self, Value as Given};
use archforge_uml::{
    ALONE, INSTANCE_SPECIFICATION, SLOT, STRUCTURE_DIAGRAM, UmlNotation, figures, instance_specification, instance_value, links, nary, objects,
    registry, slot,
};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

fn ids(start: u64) -> Box<dyn FnMut() -> Uuid + Send> {
    let mut n = start;
    Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    })
}

fn session() -> S {
    session_shaped(|_| {})
}

fn store(start: u64) -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = archforge_diagram::with_slabs(
        CompositeSlabs::new()
            .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
            .unwrap()
            .with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default()))
            .unwrap(),
    )
    .unwrap();
    Store::new(universe, Box::new(slabs), ids(start))
}

fn session_shaped(shape: impl FnOnce(&mut Store)) -> S {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Work")).unwrap();
    shape(&mut st);
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// A session over what `s` holds after `edit`, as a file edited by hand opens.
fn reopened(s: &S, edit: impl FnOnce(&mut Store)) -> S {
    let tables: Vec<_> = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect();
    let junctions: Vec<_> = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(1 << 40);
    rows::restore(&mut st, &saved, &tables, &junctions).unwrap();
    edit(&mut st);
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

fn picture(st: &Store) -> Vec<String> {
    let u = st.universe();
    st.alive()
        .map(|o| {
            let class = st.class_of(o).unwrap();
            let values: Vec<String> = u
                .info(class)
                .unwrap()
                .stored
                .iter()
                .map(|p| format!("{:?}", st.list(o, *p).ok().or_else(|| st.get(o, *p).ok().map(|v| vec![v]))))
                .collect();
            format!("{o:?} {class:?} {:?} {values:?}", st.container(o).unwrap())
        })
        .collect()
}

fn one_step(s: &mut S, cmd: &str, p: Json) -> String {
    let before = picture(s.doc());
    let id = run(s, cmd, p);
    let after = picture(s.doc());
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo of {cmd}");
    s.redo().unwrap();
    assert_eq!(picture(s.doc()), after, "redo of {cmd}");
    id
}

fn refusal(s: &mut S, cmd: &str, p: Json) -> CommandError {
    let before = picture(s.doc());
    match s.execute(cmd, &p) {
        Err(EngineError::Failed { error, .. }) => {
            assert_eq!(picture(s.doc()), before, "{cmd} {p} changed nothing");
            error
        }
        Err(other) => panic!("{cmd} {p}: not a refusal: {other}"),
        Ok(_) => panic!("{cmd} {p} was carried out; it should be refused"),
    }
}

fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

fn id_of(st: &Store, o: Obj) -> String {
    st.uuid(o).unwrap().to_string()
}

fn count(st: &Store, class: archforge_mof::ClassId) -> usize {
    st.alive().filter(|o| st.class_of(*o).ok() == Some(class)).count()
}

struct Work {
    work: String,
    home: String,
    job: String,
    knows: String,
    employee: String,
    employer: String,
    salary: String,
    don: String,
    jim: String,
    acme: String,
}

fn work(s: &mut S) -> Work {
    let work = run(s, "uml.package.add", json!({ "name": "Work" }));
    let home = run(s, "uml.package.add", json!({ "name": "Home" }));
    let person = run(s, "uml.class.add", json!({ "package": work, "name": "Person" }));
    let company = run(s, "uml.class.add", json!({ "package": work, "name": "Company" }));
    let job = run(s, "uml.association-class.add", json!({ "from": person, "to": company, "name": "Job" }));
    run(s, "uml.association.set-end", json!({ "association": job, "end": 0, "role": "employee" }));
    run(s, "uml.association.set-end", json!({ "association": job, "end": 1, "role": "employer" }));
    let salary = run(s, "uml.attribute.add", json!({ "class": job, "name": "salary", "type": "Integer" }));
    run(s, "uml.attribute.add", json!({ "class": job, "name": "phones", "type": "String", "multiplicity": "*" }));
    let knows = run(s, "uml.association.add", json!({ "from": person, "to": company, "name": "knows" }));
    let object =
        |s: &mut S, name: &str, classifier: &str| run(s, "uml.object.add", json!({ "package": work, "name": name, "classifiers": [classifier] }));
    let (don, jim, acme) = (object(s, "don", &person), object(s, "jim", &person), object(s, "acme", &company));
    let st = s.doc();
    let ends = nary::ends(st, obj(st, &job));
    let (employee, employer) = (id_of(st, ends[0]), id_of(st, ends[1]));
    Work { work, home, job, knows, employee, employer, salary, don, jim, acme }
}

fn features(st: &Store, o: Obj) -> Vec<String> {
    objects::slots(st, o).into_iter().filter_map(|s| st.get(s, slot::DEFINING_FEATURE).unwrap().as_ref()).map(|f| id_of(st, f)).collect()
}

fn listed(s: &mut S, cmd: &str, key: &str, p: Json) -> Vec<String> {
    let out = s.execute(cmd, &p).unwrap().value;
    out[key].as_array().unwrap().iter().map(|item| item["id"].as_str().unwrap().to_string()).collect()
}

/// A link of the association class Job joins don and acme as one undo step, and takes the value of
/// its attribute salary as another: one InstanceSpecification more, a link and an object both,
/// holding a slot for each end and one for salary. Listed as a link and as an object, it reads
/// `: Job` as an object and by its ends as a link. A plain association's link and an object of
/// Person are no link objects.
#[test]
fn a_link_object_holds_its_ends_and_its_attributes_on_one_element() {
    let mut s = session();
    let w = work(&mut s);
    let before = count(s.doc(), INSTANCE_SPECIFICATION);
    let job = one_step(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme] }));
    one_step(&mut s, "uml.slot.set", json!({ "object": job, "feature": "salary", "values": ["1000"] }));
    let plain = run(&mut s, "uml.link.add", json!({ "association": w.knows, "ends": [w.don, w.acme] }));
    let st = s.doc();
    let l = obj(st, &job);
    assert_eq!(count(st, INSTANCE_SPECIFICATION), before + 2, "one element each, the link object and the plain link");
    assert!(links::is_link(st, l) && objects::is_object(st, l) && links::is_link_object(st, l), "a link and an object");
    assert_eq!(features(st, l), [w.employee.clone(), w.employer.clone(), w.salary.clone()], "its ends' slots, then salary's");
    let ends: Vec<String> = links::link_ends(st, l).into_iter().map(|(_, o)| objects::header(st, o.unwrap())).collect();
    assert_eq!(ends, ["don : Person", "acme : Company"]);
    assert_eq!((objects::header(st, l), links::row_text(st, l)), (": Job".to_string(), "don —employee/employer— acme".to_string()));
    assert!(!links::is_link_object(st, obj(st, &plain)) && !objects::is_object(st, obj(st, &plain)), "a plain link is no object");
    assert!(!links::is_link_object(st, obj(st, &w.don)), "an object of a class is no link");
    assert_eq!(listed(&mut s, "uml.link.list", "links", json!({ "package": w.work })), [job.clone(), plain]);
    assert!(listed(&mut s, "uml.object.list", "objects", json!({ "package": w.work })).contains(&job), "listed as an object too");
}

fn diagram(s: &mut S, package: &str, shown: &[&str]) -> (String, Vec<String>) {
    let d = run(s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": package, "name": "Jobs" }));
    let nodes =
        shown.iter().enumerate().map(|(i, o)| run(s, "diagram.place", json!({ "diagram": d, "element": o, "x": 400 * i, "y": 400 }))).collect();
    (d, nodes)
}

fn draw(s: &mut S, d: &str, job: &str, from: &str, to: &str) -> (String, String) {
    let line = run(s, "diagram.connect", json!({ "diagram": d, "element": job, "source": from, "target": to }));
    let card = run(s, "diagram.place", json!({ "diagram": d, "element": job, "x": 200, "y": 0 }));
    (line, card)
}

fn rows(s: &S, element: &str, d: &str) -> Vec<String> {
    let st = s.doc();
    let card = figures::card(st, obj(st, element), obj(st, d)).unwrap();
    card.compartments.iter().flatten().map(|r| r.text.clone()).collect()
}

fn line(s: &S, element: &str) -> Line {
    UmlNotation.line(s.doc(), obj(s.doc(), element)).unwrap()
}

fn edges(s: &S, element: &str) -> Vec<[String; 2]> {
    use archforge_diagram::{edge, node};
    let st = s.doc();
    let shown = |e: Obj, prop| id_of(st, st.get(st.get(e, prop).unwrap().as_ref().unwrap(), node::ELEMENT).unwrap().as_ref().unwrap());
    archforge_diagram::views_of(st, obj(st, element)).1.into_iter().map(|e| [shown(e, edge::SOURCE), shown(e, edge::TARGET)]).collect()
}

/// A link object on a diagram is its link's line and its card, Link object in its eyebrow and its
/// package beside it on another package's diagram, its header `: Job`; where the line joins the
/// objects its ends name, the card's rows are its attributes' slots alone, and off the line its
/// ends' too. Its line keeps its end handles beside its card.
#[test]
fn a_link_object_is_drawn_as_its_line_and_its_card() {
    let mut s = session();
    let w = work(&mut s);
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme] }));
    let (d, cards) = diagram(&mut s, &w.work, &[&w.don, &w.acme]);
    let (edge, node) = draw(&mut s, &d, &job, &cards[0], &cards[1]);
    let height = |s: &S| archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &node)).height;
    let (bare, reach) = (height(&s), figures::link_object_reach(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d)));
    run(&mut s, "uml.slot.set", json!({ "object": job, "feature": "phones", "values": ["555"] }));
    run(&mut s, "uml.slot.set", json!({ "object": job, "feature": "salary", "values": ["1000"] }));
    assert!(bare < reach && height(&s) == reach, "its values grow its card to its reach: {bare} {reach} {}", height(&s));
    run(&mut s, "uml.slot.clear", json!({ "object": job, "feature": "phones" }));
    let st = s.doc();
    let card = figures::card(st, obj(st, &job), obj(st, &d)).unwrap();
    assert_eq!((card.eyebrow, card.title.text().into_owned()), (Text::said("Link object"), ": Job".to_string()));
    assert_eq!(rows(&s, &job, &d), ["salary = 1000"], "the line says its ends");
    assert_eq!(edges(&s, &job), [[w.don.clone(), w.acme.clone()]]);
    assert!(UmlNotation.line_handles(s.doc(), obj(s.doc(), &job)), "its line's ends move beside its card");
    run(&mut s, "diagram.disconnect", json!({ "edge": edge }));
    assert_eq!(rows(&s, &job, &d), ["employee = don", "employer = acme", "salary = 1000"], "without its line, its card says its ends");
    let (elsewhere, _) = diagram(&mut s, &w.home, &[&job]);
    let st = s.doc();
    let away = figures::card(st, obj(st, &job), obj(st, &elsewhere)).unwrap().eyebrow;
    assert_eq!(away, Text::Said("Link object · {package}", vec![("package", "Work".to_string())]));
    let st = s.doc();
    let object = figures::card(st, obj(st, &w.don), obj(st, &d)).unwrap().eyebrow;
    assert_eq!(object, Text::said("Object"), "an object of a class stays an Object");
}

/// A link's name rule, its header underlined at its line's middle while exactly one end is adorned,
/// is a link object's too, but its line leaves the name to its card: the line writes it on a
/// diagram that does not draw its card. A plain link's line writes it itself.
#[test]
fn a_link_objects_line_leaves_its_name_to_its_card() {
    let mut s = session();
    let w = work(&mut s);
    run(&mut s, "uml.association.set-end", json!({ "association": w.job, "end": 0, "role": "" }));
    run(&mut s, "uml.association.set-end", json!({ "association": w.knows, "end": 1, "role": "client" }));
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme] }));
    let plain = run(&mut s, "uml.link.add", json!({ "association": w.knows, "ends": [w.don, w.acme] }));
    let (d, cards) = diagram(&mut s, &w.work, &[&w.don, &w.acme]);
    run(&mut s, "diagram.connect", json!({ "diagram": d, "element": job, "source": cards[0], "target": cards[1] }));
    run(&mut s, "diagram.connect", json!({ "diagram": d, "element": plain, "source": cards[0], "target": cards[1] }));
    let title = |s: &S, l: &str| figures::link_title(s.doc(), obj(s.doc(), l)).map(|t| t.text().into_owned());
    assert_eq!((line(&s, &job).title, title(&s, &job)), (None, Some(": Job".to_string())));
    assert_eq!(line(&s, &plain).title.map(|t| t.text().into_owned()), Some(": knows".to_string()));
    run(&mut s, "uml.association.set-end", json!({ "association": w.job, "end": 0, "role": "employee" }));
    assert_eq!(title(&s, &job), None, "both ends adorned, the line names no link");
}

/// A link object removed takes its line and its card along, as one undo step, and so does an
/// object at one of its ends; its card taken off its diagram takes its line along, as an association
/// class's does, the model keeping it.
#[test]
fn removing_a_link_object_removes_its_line_and_its_card() {
    let mut s = session();
    let w = work(&mut s);
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme] }));
    let (d, cards) = diagram(&mut s, &w.work, &[&w.don, &w.acme]);
    let views = |s: &S| [archforge_diagram::NODE, archforge_diagram::EDGE].map(|class| count(s.doc(), class));
    let bare = views(&s);
    let (_, card) = draw(&mut s, &d, &job, &cards[0], &cards[1]);
    assert_eq!(views(&s), [bare[0] + 1, bare[1] + 1], "its card and its line");
    one_step(&mut s, "element.remove", json!({ "ids": [job] }));
    assert_eq!(views(&s), bare, "both went");
    assert!(!s.doc().by_uuid(Uuid::parse(&job).unwrap()).is_some_and(|l| s.doc().is_alive(l)));
    s.undo().unwrap();
    one_step(&mut s, "element.remove", json!({ "ids": [w.acme] }));
    assert_eq!(views(&s), [bare[0] - 1, bare[1]], "acme's card, the link object's card and its line");
    s.undo().unwrap();
    one_step(&mut s, "diagram.unplace", json!({ "nodes": [card] }));
    assert_eq!(views(&s), bare);
    assert!(links::is_link_object(s.doc(), obj(s.doc(), &job)));
}

/// The ends of an association class drawn with no roles, two of Person, are each said by its type's
/// name, numbered where they read alike, `Person 1` and `Person 2`, wherever a link object's end is
/// named: its card's rows, its slots as Models writes them, `uml.slot.list`, a refusal; and
/// `uml.slot.set` finds an end by that name. Ends of two types need no number (AR-946).
#[test]
fn a_link_objects_ends_without_roles_are_named_by_their_types() {
    let mut s = session();
    let w = work(&mut s);
    let (person, company) = (obj_classifier(&s, &w.don), obj_classifier(&s, &w.acme));
    let pair = run(&mut s, "uml.association-class.add", json!({ "from": person, "to": person, "name": "Pair" }));
    let hire = run(&mut s, "uml.association-class.add", json!({ "from": person, "to": company, "name": "Hire" }));
    let link = run(&mut s, "uml.link.add", json!({ "association": pair, "ends": [w.don, w.jim] }));
    let hired = run(&mut s, "uml.link.add", json!({ "association": hire, "ends": [w.don, w.acme] }));
    let (d, _) = diagram(&mut s, &w.work, &[&link, &hired]);
    assert_eq!(rows(&s, &link, &d), ["Person 1 = don", "Person 2 = jim"], "its card");
    assert_eq!(rows(&s, &hired, &d), ["Person = don", "Company = acme"], "ends of two types need no number");
    let st = s.doc();
    let models: Vec<String> = objects::slots(st, obj(st, &link)).into_iter().map(|slot| objects::slot_text(st, slot)).collect();
    assert_eq!(models, ["Person 1 = don", "Person 2 = jim"], "as Models writes its slots");
    let out = s.execute("uml.slot.list", &json!({ "object": link })).unwrap().value;
    let names: Vec<&str> = out["features"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Person 1", "Person 2"], "uml.slot.list");
    let e = refusal(&mut s, "uml.slot.set", json!({ "object": link, "feature": "Person 2", "values": [w.don, w.jim] }));
    assert!(e.message.starts_with("the multiplicity of Person 2, [1], does not allow 2 values"), "{e}");
    one_step(&mut s, "uml.slot.set", json!({ "object": link, "feature": "Person 2", "values": [w.don] }));
    assert_eq!(links::row_text(s.doc(), obj(s.doc(), &link)), "don —Pair— don", "set by its name");
}

/// A link with the link object job at an end goes with job, whichever removal takes job: job removed,
/// or don, at job's end, which takes job along. Each takes the same: job, the link at it and the
/// links at that, so no link is left half made, an end naming nothing (AR-946).
#[test]
fn a_link_at_a_link_object_goes_with_it_whichever_removal_takes_it() {
    let mut s = session();
    let w = work(&mut s);
    let company = obj_classifier(&s, &w.acme);
    let audits = run(&mut s, "uml.association-class.add", json!({ "from": w.job, "to": company, "name": "Audit" }));
    let checks = run(&mut s, "uml.association.add", json!({ "from": audits, "to": company, "name": "checks" }));
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme] }));
    let audit = run(&mut s, "uml.link.add", json!({ "association": audits, "ends": [job, w.acme] }));
    let check = run(&mut s, "uml.link.add", json!({ "association": checks, "ends": [audit, w.acme] }));
    let alive = |s: &S, id: &str| s.doc().by_uuid(Uuid::parse(id).unwrap()).is_some_and(|o| s.doc().is_alive(o));
    let don = obj(s.doc(), &w.don);
    let mut left = Vec::new();
    for removed in [&job, &w.don] {
        one_step(&mut s, "element.remove", json!({ "ids": [removed] }));
        for gone in [&job, &audit, &check] {
            assert!(!alive(&s, gone), "{removed} removed: {gone} went too");
        }
        assert!(found(&mut s, "link.end.shape").is_empty(), "{removed} removed: no link left half made");
        // What stands but don, whom the second removal names.
        left.push(s.doc().alive().filter(|o| *o != don).collect::<Vec<Obj>>());
        s.undo().unwrap();
    }
    assert_eq!(left[0], left[1], "both removals leave the same");
}

/// A link object's end set on another object moves its line onto that object's card, as one undo
/// step, and cleared, keeps the line where it is, its card staying; its attributes are set and
/// cleared as an object's.
#[test]
fn an_end_set_on_a_link_object_moves_its_line() {
    let mut s = session();
    let w = work(&mut s);
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme] }));
    let (d, cards) = diagram(&mut s, &w.work, &[&w.don, &w.acme, &w.jim]);
    draw(&mut s, &d, &job, &cards[0], &cards[1]);
    one_step(&mut s, "uml.slot.set", json!({ "object": job, "feature": w.employee, "values": [w.jim] }));
    assert_eq!(edges(&s, &job), [[w.jim.clone(), w.acme.clone()]]);
    assert_eq!(links::row_text(s.doc(), obj(s.doc(), &job)), "jim —employee/employer— acme");
    one_step(&mut s, "uml.slot.clear", json!({ "object": job, "feature": w.employee }));
    assert_eq!(edges(&s, &job), [[w.jim.clone(), w.acme.clone()]], "an end names nobody: the line stays where it was");
    assert!(rows(&s, &job, &d).is_empty(), "its card stays, its line still saying employer");
    run(&mut s, "uml.slot.set", json!({ "object": job, "feature": "phones", "values": ["1", "2"] }));
    run(&mut s, "uml.slot.clear", json!({ "object": job, "feature": "phones" }));
    assert_eq!(features(s.doc(), obj(s.doc(), &job)), std::slice::from_ref(&w.employer));
}

/// An end of a link object takes one object, whatever the end's multiplicity, which counts the links
/// at an object: two objects or null are refused, changing nothing, an object and a null, or two
/// nulls, counted as the two values they are, and one other object is taken, at an end of `0`, whose bound allows no
/// value, as at one of `2..*`.
#[test]
fn an_end_of_a_link_object_takes_one_object_whatever_its_multiplicity() {
    let mut s = session();
    let w = work(&mut s);
    run(&mut s, "uml.association.set-end", json!({ "association": w.job, "end": 0, "multiplicity": "0" }));
    run(&mut s, "uml.association.set-end", json!({ "association": w.job, "end": 1, "multiplicity": "2..*" }));
    let company = obj_classifier(&s, &w.acme);
    let acme2 = run(&mut s, "uml.object.add", json!({ "package": w.work, "name": "acme2", "classifiers": [company] }));
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme] }));
    for values in [json!([w.don, w.jim]), json!([null])] {
        let refused = refusal(&mut s, "uml.slot.set", json!({ "object": job, "feature": w.employee, "values": values }));
        assert!(matches!(refused.reason, Some(Reason::Values(_))), "{values}: {refused}");
    }
    // Every entry of a list counts, two nulls as two values; only a lone null gives none.
    for values in [json!([w.jim, null]), json!([null, null])] {
        let refused = refusal(&mut s, "uml.slot.set", json!({ "object": job, "feature": w.employee, "values": values }));
        let two = ValueMisfit::Count { given: 2, lower: 1, upper: Some(1) };
        assert!(matches!(&refused.reason, Some(Reason::Values(v)) if v.misfit == two), "{values}: {refused}");
        assert!(refused.message.ends_with("does not allow 2 values"), "{values}: {}", refused.message);
    }
    one_step(&mut s, "uml.slot.set", json!({ "object": job, "feature": w.employee, "values": [w.jim] }));
    one_step(&mut s, "uml.slot.set", json!({ "object": job, "feature": w.employer, "values": [acme2] }));
    assert_eq!(links::row_text(s.doc(), obj(s.doc(), &job)), "jim —employee/employer— acme2");
}

/// An id given alone keeps the value a slot holds as it is, one rule for a data value (AR-949) and an
/// object, a link object's end's among them (AR-946): `{"id": don}` at the end don holds changes
/// nothing, but mends a line a file left at another card; an attribute holding jim keeps him alike;
/// an id alone of an object the slot does not hold is refused as not held, changing nothing.
#[test]
fn an_id_alone_keeps_the_object_a_slot_or_a_link_objects_end_holds() {
    let mut s = session();
    let w = work(&mut s);
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut s, &w.work, &[&w.don, &w.acme, &w.jim]);
    draw(&mut s, &d, &job, &nodes[0], &nodes[1]);
    let kept = |s: &mut S, object: &str, feature: &str, id: &str| {
        let before = picture(s.doc());
        run(s, "uml.slot.set", json!({ "object": object, "feature": feature, "values": [{ "id": id }] }));
        assert_eq!(picture(s.doc()), before, "{feature} kept as it is");
    };
    kept(&mut s, &job, "employee", &w.don);
    let not_held = |s: &mut S, object: &str, feature: &str, id: &str| {
        let refused = refusal(s, "uml.slot.set", json!({ "object": object, "feature": feature, "values": [{ "id": id }] }));
        let misfit = ValueMisfit::NotHeld { value: id.to_string() };
        assert!(matches!(&refused.reason, Some(Reason::Values(v)) if v.misfit == misfit), "{feature}: {refused}");
        assert!(refused.message.contains(&format!("is the id of no value {feature} holds")), "{}", refused.message);
    };
    not_held(&mut s, &job, "employee", &w.jim);
    let person = obj_classifier(&s, &w.don);
    run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "mentor", "type": person }));
    run(&mut s, "uml.slot.set", json!({ "object": w.don, "feature": "mentor", "values": [w.jim] }));
    kept(&mut s, &w.don, "mentor", &w.jim);
    not_held(&mut s, &w.don, "mentor", &w.don);
    let mut s = reopened(&s, |st| {
        let line = archforge_diagram::views_of(st, obj(st, &job)).1[0];
        st.set(line, archforge_diagram::edge::SOURCE, Value::Ref(obj(st, &nodes[2]))).unwrap();
    });
    assert_eq!(edges(&s, &job), [[w.jim.clone(), w.acme.clone()]], "the file's line at jim");
    one_step(&mut s, "uml.slot.set", json!({ "object": job, "feature": "employee", "values": [{ "id": w.don }] }));
    assert_eq!(edges(&s, &job), [[w.don.clone(), w.acme.clone()]], "kept, its line mended onto don");
}

fn obj_classifier(s: &S, o: &str) -> String {
    let st = s.doc();
    id_of(st, objects::classifiers_of(st, obj(st, o))[0])
}

fn ternary_job(st: &mut Store) {
    use archforge_uml::{ASSOCIATION_CLASS, CLASS, PACKAGE, PROPERTY, association, named_element, package, typed_element};
    let named = |st: &mut Store, class, name: &str| {
        let o = st.create(class).unwrap();
        st.set(o, named_element::NAME, Value::str(name)).unwrap();
        o
    };
    let firm = named(st, PACKAGE, "Firm");
    let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
    st.push(model, archforge_core::model::MEMBER, Value::Ref(firm)).unwrap();
    let classes = ["Person", "Company", "Site", "Job"].map(|name| {
        let c = named(st, if name == "Job" { ASSOCIATION_CLASS } else { CLASS }, name);
        st.push(firm, package::PACKAGED_ELEMENT, Value::Ref(c)).unwrap();
        c
    });
    for (ty, role) in [(classes[0], "employee"), (classes[1], "employer"), (classes[2], "site")] {
        let end = named(st, PROPERTY, role);
        st.set(end, typed_element::TYPE, Value::Ref(ty)).unwrap();
        st.push(classes[3], association::MEMBER_END, Value::Ref(end)).unwrap();
        st.push(classes[3], association::OWNED_END, Value::Ref(end)).unwrap();
    }
}

fn named(s: &S, name: &str) -> String {
    let st = s.doc();
    id_of(st, st.alive().find(|o| archforge_core::name_of(st, *o) == name).unwrap())
}

fn ternary_objects(s: &mut S) -> [String; 4] {
    let firm = named(s, "Firm");
    [("don", "Person"), ("acme", "Company"), ("here", "Site"), ("there", "Site")].map(|(name, class)| {
        let class = named(s, class);
        run(s, "uml.object.add", json!({ "package": firm, "name": name, "classifiers": [class] }))
    })
}

/// An association class of three ends, as only a file makes one, is offered no link to draw: the
/// Link tool draws a link object as a line between two objects.
#[test]
fn objects_are_offered_no_link_of_an_association_class_of_three_ends() {
    let mut s = session_shaped(ternary_job);
    let objects = ternary_objects(&mut s);
    let st = s.doc();
    let picked: Vec<Obj> = objects[..3].iter().map(|o| obj(st, o)).collect();
    assert!(links::offers(st, &picked).is_empty());
}

/// An edit of a link object's end grows only a card whose rows it changed: drawn on diagrams A and B,
/// its card on B shortened by hand and its line on A left by a merge at jim's card where its end
/// names don, setting the end to don, by `uml.slot.set` or `uml.link.reconnect`, mends A's line and
/// keeps B's card at its size, as B's line was right; moving the end onto jim moves both lines, the
/// cards listing what they did, and B's card keeps its size again. Taking the end away keeps both
/// lines where they are, so no card lists other rows, and B's keeps its size.
#[test]
fn an_end_edit_grows_only_the_cards_whose_rows_it_changed() {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    run(&mut start, "uml.slot.set", json!({ "object": job, "feature": "salary", "values": ["52000"] }));
    let (a, at_a) = diagram(&mut start, &w.work, &[&w.don, &w.acme, &w.jim]);
    let (line_a, _) = draw(&mut start, &a, &job, &at_a[0], &at_a[1]);
    let b = run(&mut start, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.work, "name": "Jobs B" }));
    let at_b: Vec<String> = [&w.don, &w.acme, &w.jim]
        .iter()
        .enumerate()
        .map(|(i, o)| run(&mut start, "diagram.place", json!({ "diagram": b, "element": o, "x": 400 * i, "y": 400 })))
        .collect();
    let (_, card_b) = draw(&mut start, &b, &job, &at_b[0], &at_b[1]);
    let size = |s: &S, card: &str| {
        let r = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), card));
        (r.width, r.height)
    };
    let full = size(&start, &card_b);
    run(&mut start, "diagram.resize", json!({ "node": card_b, "width": full.0, "height": 70 }));
    let shortened = size(&start, &card_b);
    assert!(shortened.1 < full.1, "B's card made shorter than its rows by hand");
    let stale = |st: &mut Store| st.set(obj(st, &line_a), archforge_diagram::edge::SOURCE, Value::Ref(obj(st, &at_a[2]))).unwrap();
    for (cmd, p) in [
        ("uml.slot.set", json!({ "object": job, "feature": "employee", "values": [w.don] })),
        ("uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.don })),
    ] {
        let mut s = reopened(&start, stale);
        assert_eq!(edges(&s, &job), [[w.jim.clone(), w.acme.clone()], [w.don.clone(), w.acme.clone()]], "{cmd}: A's line at jim");
        one_step(&mut s, cmd, p);
        assert_eq!(edges(&s, &job), [[w.don.clone(), w.acme.clone()], [w.don.clone(), w.acme.clone()]], "{cmd}: A's line mended");
        assert_eq!(size(&s, &card_b), shortened, "{cmd}: B's card, whose line was right, keeps its size");
    }
    for (cmd, p) in [
        ("uml.slot.set", json!({ "object": job, "feature": "employee", "values": [w.jim] })),
        ("uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.jim })),
    ] {
        let mut s = reopened(&start, |_| {});
        one_step(&mut s, cmd, p);
        assert_eq!(edges(&s, &job), [[w.jim.clone(), w.acme.clone()], [w.jim.clone(), w.acme.clone()]], "{cmd}: both lines at jim");
        assert_eq!(size(&s, &card_b), shortened, "{cmd}: B's card lists what it did and keeps its size");
    }
    let mut s = reopened(&start, |_| {});
    one_step(&mut s, "uml.slot.clear", json!({ "object": job, "feature": "employee" }));
    assert_eq!(edges(&s, &job), [[w.don.clone(), w.acme.clone()], [w.don.clone(), w.acme.clone()]], "both lines stay without the end");
    assert_eq!(size(&s, &card_b), shortened, "B's card lists what it did and keeps its size");
}

/// `uml.slot.set` refuses an object at a link object's end that the end does not take under `values`,
/// the input that gave it, and `uml.link.reconnect` under `object`, its own.
#[test]
fn an_object_an_end_does_not_take_is_refused_under_the_input_that_gave_it() {
    let mut s = session();
    let w = work(&mut s);
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    for (cmd, p, key) in [
        ("uml.slot.set", json!({ "object": job, "feature": "employee", "values": [w.acme] }), "values"),
        ("uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.acme }), "object"),
    ] {
        let refused = refusal(&mut s, cmd, p);
        assert!(matches!(refused.reason, Some(Reason::EndMisfit(_))), "{cmd}: {refused}");
        assert_eq!(refused.key.as_deref(), Some(key), "{cmd}: {refused}");
    }
}

/// A link object's card, placed as wide as its header, widens to show a value set on it whole,
/// `salary = 52000`, as it grows taller for it, in the value's undo step, so one undo gives back its
/// size with the value; a card made wider by hand keeps the room it was given beyond its rows as a
/// shorter value narrows them; and a row its lines give back, an end
/// a merge left its line at another card for, never widens it, as it never makes it taller (AR-946).
#[test]
fn a_link_objects_card_widens_for_a_value_set_on_it() {
    let mut start = session();
    let w = work(&mut start);
    let person = obj_classifier(&start, &w.don);
    let long = run(&mut start, "uml.object.add", json!({ "package": w.work, "name": "theLongestNamedEmployeeOfTheYear", "classifiers": [person] }));
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [long, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&long, &w.acme, &w.don]);
    let (line, card) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let size = |s: &S| {
        let b = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &card));
        (b.width, b.height)
    };
    let rows_width = |s: &S| f64::from(figures::card(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d)).unwrap().rows_width());
    let mut s = reopened(&start, |_| {});
    let placed = size(&s);
    let salary = json!({ "object": job, "feature": "salary", "values": ["52000"] });
    one_step(&mut s, "uml.slot.set", salary.clone());
    assert_eq!(rows(&s, &job, &d), ["salary = 52000"]);
    let wide = rows_width(&s);
    assert!(wide > placed.0, "the row is wider than the card placed, {} to {wide}", placed.0);
    assert_eq!(size(&s).0, wide.ceil(), "as wide as the row, whole");
    assert!(size(&s).1 > placed.1, "taller for the row too");
    s.undo().unwrap();
    assert_eq!((size(&s), rows(&s, &job, &d)), (placed, Vec::<String>::new()), "one undo: the size and the value");
    s.redo().unwrap();
    let height = size(&s).1;
    run(&mut s, "diagram.resize", json!({ "node": card, "width": 500, "height": height }));
    run(&mut s, "uml.slot.set", json!({ "object": job, "feature": "salary", "values": ["1"] }));
    let narrower = figures::fitted_size(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d)).unwrap().0;
    assert!(narrower < wide.ceil(), "a shorter value asks less, {narrower} from {wide}");
    assert_eq!(size(&s).0, narrower + (500.0 - wide.ceil()), "made wider by hand: the room it was given beyond its rows kept");
    let mut s = reopened(&start, |st| st.set(obj(st, &line), archforge_diagram::edge::SOURCE, Value::Ref(obj(st, &nodes[2]))).unwrap());
    assert_eq!(rows(&s, &job, &d), ["employee = theLongestNamedEmployeeOfTheYear"], "the row its line gives back");
    run(&mut s, "uml.slot.set", salary);
    let own = figures::card(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d)).unwrap().compartments[0]
        .iter()
        .find(|r| r.text == "salary = 52000")
        .unwrap()
        .width();
    assert_eq!(size(&s).0, f64::from(own).ceil(), "as wide as its own row, not the one given back, {}", rows_width(&s));
}

/// A link object's end cleared keeps its drawing as an end of any other shape does: its line, its bend
/// and the note linked to it stay as they were, and its card keeps its size, the line `link.end.line`
/// at that end; set again, by `uml.slot.set` or `uml.link.reconnect`, the end mends the line in place,
/// its bend and its note kept, and nothing is found (AR-946).
#[test]
fn a_cleared_end_keeps_the_drawing_until_it_is_set_again() {
    let (start, w, d, _, [job, _], [job_line, _], _) = drawn_with_bends_and_a_note();
    let card = |s: &S| {
        let st = s.doc();
        let b = archforge_diagram::grid::bounds_of(st, archforge_diagram::views_of(st, obj(st, &job)).2[0]);
        (b.width, b.height)
    };
    for (cmd, p) in [
        ("uml.slot.set", json!({ "object": job, "feature": w.employee, "values": [w.don] })),
        ("uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.don })),
    ] {
        let mut s = reopened(&start, |_| {});
        let before = (drawing(&s, &d), card(&s));
        one_step(&mut s, "uml.slot.clear", json!({ "object": job, "feature": w.employee }));
        assert_eq!((drawing(&s, &d), card(&s)), before, "{cmd}: cleared, every line, bend and note link, and the card, as they were");
        let at_end = [job.clone(), w.employee.clone(), job_line.clone()];
        assert!(found(&mut s, "link.end.line").iter().any(|f| f.starts_with(&at_end)), "{cmd}: its line found at the end cleared");
        one_step(&mut s, cmd, p);
        assert_eq!(drawing(&s, &d), before.0, "{cmd}: set again, the line mended in place");
        assert_eq!(found(&mut s, "link.end.line"), Vec::<Vec<String>>::new(), "{cmd}: nothing found");
    }
}

/// A link object's line taken away by the diagram commands, disconnected or with an end's card
/// unplaced, leaves its ends to its card, which grows to list them in the same undo step.
#[test]
fn a_link_objects_card_grows_when_the_diagram_takes_its_line_away() {
    let mut s = session();
    let w = work(&mut s);
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme] }));
    let (d, cards) = diagram(&mut s, &w.work, &[&w.don, &w.acme]);
    let line = run(&mut s, "diagram.connect", json!({ "diagram": d, "element": job, "source": cards[0], "target": cards[1] }));
    let (width, height) = figures::object_size(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d));
    let card = run(&mut s, "diagram.place", json!({ "diagram": d, "element": job, "x": 200, "y": 0, "width": width, "height": height }));
    let stored = |s: &S| archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &card)).height;
    let asked = |s: &S| f64::from(figures::card(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d)).unwrap().height());
    assert_eq!(stored(&s), height, "drawn at the height its line leaves it");
    one_step(&mut s, "diagram.disconnect", json!({ "edge": line }));
    assert_eq!(rows(&s, &job, &d), ["employee = don", "employer = acme"]);
    assert!(stored(&s) > height && stored(&s) >= asked(&s), "disconnected: {} for {}", stored(&s), asked(&s));
    s.undo().unwrap();
    assert_eq!(stored(&s), height);
    one_step(&mut s, "diagram.unplace", json!({ "nodes": [cards[1]] }));
    assert!(stored(&s) > height && stored(&s) >= asked(&s), "acme unplaced: {} for {}", stored(&s), asked(&s));
}

/// A link object's card is stored at one size, the one its own rows ask (`figures::fitted_size`),
/// wherever it is sized (AR-946): placed after a value is set, as wide as that row, not its title;
/// placed where its line is not drawn, as wide and tall as its end rows; its line then drawn, by
/// `diagram.connect` or `diagram.connect-all`, shorter and narrower again, as its end rows go;
/// disconnected or with an end's card unplaced, taller and wider for them, each in one undo step. A
/// card made larger by hand keeps the room it was given beyond its rows as they come and go, by a line
/// taken and drawn again and by a value set and cleared, so it is never left under its hand size.
#[test]
fn a_link_objects_card_is_sized_by_its_own_rows_wherever_it_is_placed_drawn_or_left() {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    run(&mut start, "uml.slot.set", json!({ "object": job, "feature": "salary", "values": ["52000"] }));
    let (d, cards) = diagram(&mut start, &w.work, &[&w.don, &w.acme]);
    let size = |s: &S, n: &str| {
        let b = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), n));
        (b.width, b.height)
    };
    let own = |s: &S| {
        let card = figures::card(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d)).unwrap();
        (f64::from(card.rows_width()).ceil(), f64::from(card.height()))
    };
    let place = |s: &mut S| run(s, "diagram.place", json!({ "diagram": d, "element": job, "x": 200, "y": 0 }));
    // Placed where its line is drawn: its title is narrower than `salary = 52000`.
    let mut s = reopened(&start, |_| {});
    run(&mut s, "diagram.connect", json!({ "diagram": d, "element": job, "source": cards[0], "target": cards[1] }));
    let card = place(&mut s);
    assert_eq!(rows(&s, &job, &d), ["salary = 52000"]);
    assert_eq!(size(&s, &card), own(&s), "placed with its line: as wide and tall as its own row");
    // Placed with no line: it lists its ends, then a line drawn takes them back.
    for cmd in ["diagram.connect", "diagram.connect-all"] {
        let mut s = reopened(&start, |_| {});
        let card = place(&mut s);
        assert_eq!(rows(&s, &job, &d), ["employee = don", "employer = acme", "salary = 52000"]);
        let listing = own(&s);
        assert_eq!(size(&s, &card), listing, "{cmd}: placed with no line, as wide and tall as its end rows");
        let p = match cmd {
            "diagram.connect" => json!({ "diagram": d, "element": job, "source": cards[0], "target": cards[1] }),
            _ => json!({ "diagram": d }),
        };
        let line = one_step(&mut s, cmd, p);
        assert_eq!(rows(&s, &job, &d), ["salary = 52000"]);
        assert_eq!(size(&s, &card), own(&s), "{cmd}: its line drawn, back to its own row");
        assert!(own(&s).1 < listing.1, "{cmd}: shorter, {:?} from {listing:?}", own(&s));
        s.undo().unwrap();
        assert_eq!(size(&s, &card), listing, "{cmd}: one undo gives its size back");
        if cmd != "diagram.connect" {
            continue;
        }
        s.redo().unwrap();
        let drawn = size(&s, &card);
        one_step(&mut s, "diagram.disconnect", json!({ "edge": line }));
        assert_eq!(size(&s, &card), listing, "disconnected: as wide and tall as its end rows again");
        s.undo().unwrap();
        one_step(&mut s, "diagram.unplace", json!({ "nodes": [cards[1]] }));
        assert_eq!(size(&s, &card), listing, "acme unplaced: as wide and tall as its end rows again");
        s.undo().unwrap();
        assert_eq!(size(&s, &card), drawn);
        // Made larger by hand: the room it was given beyond its rows kept as its end rows come and go.
        let hand = (drawn.0 + 40.0, drawn.1 + 14.0);
        run(&mut s, "diagram.resize", json!({ "node": card, "width": hand.0, "height": hand.1 }));
        one_step(&mut s, "diagram.disconnect", json!({ "edge": line }));
        assert_eq!(size(&s, &card), (listing.0 + 40.0, listing.1 + 14.0), "by hand: its end rows and its room");
        run(&mut s, "diagram.connect", json!({ "diagram": d, "element": job, "source": cards[0], "target": cards[1] }));
        assert_eq!(size(&s, &card), hand, "by hand: its line drawn again, the size it was made");
        run(&mut s, "diagram.unplace", json!({ "nodes": [cards[1]] }));
        assert_eq!(size(&s, &card), (listing.0 + 40.0, listing.1 + 14.0), "by hand: acme unplaced, its end rows and its room");
    }
    // Made larger by hand, then a value set and cleared: its room kept both ways, the value's row
    // counted once.
    let fitted = |s: &S| figures::fitted_size(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d)).unwrap();
    let salary = json!({ "object": job, "feature": "salary" });
    let mut s = reopened(&start, |_| {});
    run(&mut s, "diagram.connect", json!({ "diagram": d, "element": job, "source": cards[0], "target": cards[1] }));
    let card = place(&mut s);
    one_step(&mut s, "uml.slot.clear", salary.clone());
    let bare = fitted(&s);
    assert_eq!(size(&s, &card), bare, "the value cleared: its card follows its rows");
    let hand = (bare.0 + 40.0, bare.1 + 14.0);
    run(&mut s, "diagram.resize", json!({ "node": card, "width": hand.0, "height": hand.1 }));
    let mut set = salary.clone();
    set["values"] = json!(["5200000000"]);
    one_step(&mut s, "uml.slot.set", set);
    let valued = fitted(&s);
    assert!(valued.0 > bare.0 && valued.1 > bare.1, "the value's row asks more, {valued:?} from {bare:?}");
    assert_eq!(size(&s, &card), (valued.0 + 40.0, valued.1 + 14.0), "by hand: the value's row and its room");
    one_step(&mut s, "uml.slot.clear", salary);
    assert_eq!(size(&s, &card), hand, "by hand: the value cleared, the size it was made");
}

/// Every UML command that changes what a link object's card lists sizes the card by its own rows, in
/// the command's own undo step (AR-946): a name its title or a row says, a role, the type an end with
/// no role is named by, a literal a value names, a type shown, a value set or cleared, an end's object,
/// and a line taken with the card it ended at, by `element.remove`.
/// A command that changes nothing the card lists leaves its size as it is.
#[test]
fn every_change_to_what_a_link_objects_card_lists_sizes_it_by_its_rows() {
    let mut start = session();
    let w = work(&mut start);
    let long = "theLongestNamedOneOfTheYearAndMore";
    let person = obj_classifier(&start, &w.don);
    let other = run(&mut start, "uml.object.add", json!({ "package": w.work, "name": long, "classifiers": [person] }));
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    run(&mut start, "uml.slot.set", json!({ "object": job, "feature": "salary", "values": ["52000"] }));
    let grade = run(&mut start, "uml.enumeration.add", json!({ "package": w.work, "name": "Grade" }));
    let senior = run(&mut start, "uml.literal.add", json!({ "enumeration": grade, "name": "senior" }));
    run(&mut start, "uml.attribute.add", json!({ "class": w.job, "name": "grade", "type": grade }));
    run(&mut start, "uml.slot.set", json!({ "object": job, "feature": "grade", "values": ["senior"] }));
    let place = run(&mut start, "uml.data-type.add", json!({ "package": w.work, "name": "Place" }));
    let street = run(&mut start, "uml.attribute.add", json!({ "class": place, "name": "street", "type": "String" }));
    run(&mut start, "uml.attribute.add", json!({ "class": w.job, "name": "site", "type": place }));
    // A second Job, whose salary the card tells apart from Job's by their owners' names.
    let hr = run(&mut start, "uml.package.add", json!({ "name": "hr" }));
    let far = run(&mut start, "uml.package.add", json!({ "name": "theDepartmentOfTheLongestNames" }));
    let other_job = run(&mut start, "uml.class.add", json!({ "package": hr, "name": "Job" }));
    let other_salary = run(&mut start, "uml.attribute.add", json!({ "class": other_job, "name": "salary", "type": "Integer" }));
    let two_jobs = || {
        vec![
            ("uml.object.set", json!({ "object": job, "classifiers": [w.job, other_job] })),
            ("uml.slot.set", json!({ "object": job, "feature": other_salary, "values": ["1"] })),
        ]
    };
    let (d, cards) = diagram(&mut start, &w.work, &[&w.don, &w.acme]);
    let card = run(&mut start, "diagram.place", json!({ "diagram": d, "element": job, "x": 200, "y": 0 }));
    let size = |s: &S| {
        let b = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &card));
        (b.width, b.height)
    };
    let fitted = |s: &S| figures::fitted_size(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d)).unwrap();
    let line = json!({ "diagram": d, "element": job, "source": cards[0], "target": cards[1] });
    let cleared = json!({ "object": job, "feature": "employee" });
    let table: Vec<(&str, Vec<(&str, Json)>, &str, Json)> = vec![
        ("an end's object renamed", vec![], "uml.object.rename", json!({ "object": w.don, "name": "donaldTheLongestNamedOfThemAll" })),
        ("the link object renamed", vec![], "uml.object.rename", json!({ "object": job, "name": "theJobOfTheLongestNamedKindThereIs" })),
        (
            "its association class renamed",
            vec![],
            "uml.association-class.rename",
            json!({ "association_class": w.job, "name": "EmploymentOfTheLongestKind" }),
        ),
        ("an attribute renamed", vec![], "uml.attribute.set", json!({ "attribute": w.salary, "name": "salaryInWholeEurosBeforeTax" })),
        ("an end's role renamed", vec![], "uml.association.set-end", json!({ "association": w.job, "end": 0, "role": "employeeOfTheMonth" })),
        (
            "the type of an end with no role renamed",
            vec![("uml.association.set-end", json!({ "association": w.job, "end": 0, "role": "" }))],
            "uml.class.rename",
            json!({ "class": person, "name": "PersonOfTheLongestName" }),
        ),
        ("a literal a value names renamed", vec![], "uml.literal.rename", json!({ "literal": senior, "name": "seniorPrincipalOfStaff" })),
        (
            "a field of a data value it holds renamed",
            vec![("uml.slot.set", json!({ "object": job, "feature": "site", "values": [{ "fields": { "street": "1" } }] }))],
            "uml.attribute.set",
            json!({ "attribute": street, "name": "streetNameAndNumberOfTheHouse" }),
        ),
        (
            "the package that tells two features apart renamed",
            two_jobs(),
            "uml.package.rename",
            json!({ "package": hr, "name": "humanResourcesOfTheYear" }),
        ),
        ("the classifier that tells two features apart moved", two_jobs(), "uml.class.move", json!({ "class": other_job, "package": far })),
        ("a slot's type shown", vec![], "uml.slot.show-type", json!({ "diagram": d, "object": job, "feature": "salary", "show": true })),
        ("a value set", vec![], "uml.slot.set", json!({ "object": job, "feature": "salary", "values": ["5200000000"] })),
        ("a value cleared", vec![], "uml.slot.clear", json!({ "object": job, "feature": "salary" })),
        ("an end reconnected", vec![], "uml.link.reconnect", json!({ "link": job, "end": 0, "object": other })),
        (
            "the card a cleared end's line ends at removed",
            vec![("diagram.connect", line), ("uml.slot.clear", cleared)],
            "element.remove",
            json!({ "ids": [w.don] }),
        ),
    ];
    for (said, before_it, cmd, p) in table {
        let mut s = reopened(&start, |_| {});
        for (c, q) in before_it {
            run(&mut s, c, q);
        }
        let was = fitted(&s);
        assert_eq!(size(&s), was, "{said}: at the size its rows ask first");
        one_step(&mut s, cmd, p);
        let now = fitted(&s);
        assert_ne!(now, was, "{said}: its rows ask another size");
        assert_eq!(size(&s), now, "{said}: sized by its rows");
        s.undo().unwrap();
        assert_eq!(size(&s), was, "{said}: one undo gives its size back");
    }
    let mut s = reopened(&start, |_| {});
    let was = size(&s);
    one_step(&mut s, "uml.object.rename", json!({ "object": w.jim, "name": "jimTheLongestNamedOfThemAll" }));
    assert_eq!(size(&s), was, "an object it does not list renamed: its size as it was");
}

/// A card follows its object becoming a link object, or ceasing to be one, in the command's own undo
/// step (AR-946): an object's card, at the size an object's card is placed at, given an association
/// class by `uml.object.set`, takes the size a link object's rows ask; a link object's card, left
/// shorter than its rows as a file may leave it, its association class taken, follows an object's
/// rule, grown to its rows, its width kept. Each fails without the fit, and the full scan refuses it.
#[test]
fn a_card_follows_its_object_becoming_a_link_object_or_ceasing_to_be_one() {
    enum Then {
        Fitted,
        Grown,
    }
    type Made = (S, String, String, String, Json);
    let given = || -> Made {
        let mut s = session();
        let w = work(&mut s);
        let person = obj_classifier(&s, &w.don);
        let sam = run(&mut s, "uml.object.add", json!({ "package": w.work, "name": "sam", "classifiers": [person] }));
        let (d, cards) = diagram(&mut s, &w.work, &[&sam]);
        let size = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &cards[0]));
        let placed = figures::object_size(s.doc(), obj(s.doc(), &sam), obj(s.doc(), &d));
        assert_eq!((size.width, size.height), placed, "placed at an object's size");
        (s, sam.clone(), d, cards[0].clone(), json!({ "object": sam, "classifiers": [w.job] }))
    };
    let taken = || -> Made {
        let mut s = session();
        let w = work(&mut s);
        let person = obj_classifier(&s, &w.don);
        let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
        let (d, cards) = diagram(&mut s, &w.work, &[&job]);
        for end in ["employee", "employer"] {
            run(&mut s, "uml.slot.clear", json!({ "object": job, "feature": end }));
        }
        let card = cards[0].clone();
        let s = reopened(&s, |st| st.set(obj(st, &card), archforge_diagram::node::HEIGHT, Value::Real(12.0)).unwrap());
        (s, job.clone(), d, card, json!({ "object": job, "classifiers": [person] }))
    };
    let table: [(&str, &dyn Fn() -> Made, Then); 2] =
        [("an object given an association class", &given, Then::Fitted), ("a link object's association class taken", &taken, Then::Grown)];
    for (said, made, then) in table {
        let (mut s, o, d, card, p) = made();
        let size = |s: &S| {
            let b = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &card));
            (b.width, b.height)
        };
        let was = size(&s);
        one_step(&mut s, "uml.object.set", p);
        let (st, l, diagram) = (s.doc(), obj(s.doc(), &o), obj(s.doc(), &d));
        match then {
            Then::Fitted => {
                let fitted = figures::fitted_size(st, l, diagram).expect("a link object now");
                assert_ne!(fitted, was, "{said}: its rows ask another size");
                assert_eq!(size(&s), fitted, "{said}: sized by a link object's rows");
            }
            Then::Grown => {
                assert!(!links::is_link_object(st, l), "{said}: an object now");
                let rows = figures::object_size(st, l, diagram).1;
                assert!(rows > was.1, "{said}: its rows are taller than it was left");
                assert_eq!(size(&s), (was.0, rows), "{said}: grown to its rows, its width kept");
            }
        }
        s.undo().unwrap();
        assert_eq!(size(&s), was, "{said}: one undo gives its size back");
    }
}

/// A link object's card follows a classifier whatever number of classifiers specialize it (AR-946):
/// of 70 classes specializing Staff, the link object is an instance of the last, so Staff given back
/// its general, whose attribute a slot the link object kept holds, marks that row inherited again,
/// `^badge…`, and the card widens for it in the command's own step.
#[test]
fn a_link_objects_card_follows_a_classifier_however_many_specialize_it() {
    let mut s = session();
    let w = work(&mut s);
    let badged = run(&mut s, "uml.class.add", json!({ "package": w.work, "name": "Badged" }));
    run(&mut s, "uml.attribute.add", json!({ "class": badged, "name": "badgeNumberOfTheLongestKindThereIs", "type": "Integer" }));
    let staff = run(&mut s, "uml.class.add", json!({ "package": w.work, "name": "Staff" }));
    let general = run(&mut s, "uml.generalization.add", json!({ "specific": staff, "general": badged }));
    let specifics: Vec<String> = (0..70)
        .map(|i| {
            let c = run(&mut s, "uml.class.add", json!({ "package": w.work, "name": format!("Staff{i}") }));
            run(&mut s, "uml.generalization.add", json!({ "specific": c, "general": staff }));
            c
        })
        .collect();
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    run(&mut s, "uml.object.set", json!({ "object": job, "classifiers": [w.job, specifics[69]] }));
    run(&mut s, "uml.slot.set", json!({ "object": job, "feature": "badgeNumberOfTheLongestKindThereIs", "values": ["7"] }));
    let d = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.work, "name": "Jobs" }));
    let card = run(&mut s, "diagram.place", json!({ "diagram": d, "element": job, "x": 0, "y": 0 }));
    // As a file may leave it: Staff without its general, the slot kept, the card at its rows' size.
    let mut s = reopened(&s, |st| {
        st.destroy(obj(st, &general)).unwrap();
        let (n, l, d) = (obj(st, &card), obj(st, &job), obj(st, &d));
        let (width, height) = figures::fitted_size(st, l, d).unwrap();
        st.set(n, archforge_diagram::node::WIDTH, Value::Real(width)).unwrap();
        st.set(n, archforge_diagram::node::HEIGHT, Value::Real(height)).unwrap();
    });
    let size = |s: &S| {
        let b = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &card));
        (b.width, b.height)
    };
    let fitted = |s: &S| figures::fitted_size(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d)).unwrap();
    let was = fitted(&s);
    assert_eq!(size(&s), was, "at the size its rows ask first");
    one_step(&mut s, "uml.generalization.add", json!({ "specific": staff, "general": badged }));
    let now = fitted(&s);
    assert!(now.0 > was.0, "the inherited row is wider: {now:?} against {was:?}");
    assert_eq!(size(&s), now, "sized by its rows");
    s.undo().unwrap();
    assert_eq!(size(&s), was, "one undo gives its size back");
}

/// A link object's card follows the rows another element says for it, in the command's own undo
/// step (AR-946): the stereotype values its diagram is set to show, a data value one of them holds,
/// an object a value names by its classifiers' names, and an end's name its sibling end numbers. Each fails without the reach from
/// that element to the card.
#[test]
fn a_link_objects_card_follows_rows_another_element_says() {
    type Made = (S, String, String, String, &'static str, Json);
    // Its diagram shows the values of a stereotype applied to it, as a file may apply one.
    let shown = || -> Made {
        let mut s = session();
        let w = work(&mut s);
        let audit = run(&mut s, "uml.profile.add", json!({ "name": "Audit" }));
        let audited = run(&mut s, "uml.stereotype.add", json!({ "profile": audit, "name": "Audited", "extends": ["Class"] }));
        let reviewer = run(&mut s, "uml.attribute.add", json!({ "class": audited, "name": "reviewer", "type": "String" }));
        let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
        let d = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.work, "name": "Jobs" }));
        let card = run(&mut s, "diagram.place", json!({ "diagram": d, "element": job, "x": 0, "y": 0 }));
        let s = reopened(&s, |st| {
            let (stereotype, element, property) = (obj(st, &audited), obj(st, &job), obj(st, &reviewer));
            let model = archforge_uml::commands::model(st).unwrap();
            let app = st.create(INSTANCE_SPECIFICATION).unwrap();
            st.push(app, instance_specification::CLASSIFIER, Value::Ref(stereotype)).unwrap();
            st.push(model, archforge_core::model::MEMBER, Value::Ref(app)).unwrap();
            archforge_core::link(st, model, archforge_uml::profiles::APPLICATION_LINK, app, element, None).unwrap();
            let long = Given::String("Margaret Hamilton of the Apollo Guidance Computer".into());
            archforge_uml::applications::set_values(st, app, property, &[long]).unwrap();
        });
        (s, job, d.clone(), card, "uml.stereotype.show-values", json!({ "diagram": d, "show": true }))
    };
    // A value names an object without a name, `mentor = : Employee`, by its classifier's name.
    let anonymous = || -> Made {
        let mut s = session();
        let w = work(&mut s);
        let person = obj_classifier(&s, &w.don);
        let employee = run(&mut s, "uml.class.add", json!({ "package": w.work, "name": "Employee" }));
        run(&mut s, "uml.generalization.add", json!({ "specific": employee, "general": person }));
        run(&mut s, "uml.attribute.add", json!({ "class": w.job, "name": "mentor", "type": person }));
        let nobody = run(&mut s, "uml.object.add", json!({ "package": w.work, "name": "", "classifiers": [employee] }));
        let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
        run(&mut s, "uml.slot.set", json!({ "object": job, "feature": "mentor", "values": [nobody] }));
        let d = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.work, "name": "Jobs" }));
        let card = run(&mut s, "diagram.place", json!({ "diagram": d, "element": job, "x": 0, "y": 0 }));
        (s, job, d, card, "uml.class.rename", json!({ "class": employee, "name": "EmployeeOfTheLongestNameThereIs" }))
    };
    // An end without a role is named by its type, numbered once its sibling reads alike: the end
    // cleared has no slot, so only its association reaches the card.
    let numbered = || -> Made {
        let mut s = session();
        let w = work(&mut s);
        let person = obj_classifier(&s, &w.don);
        let mentoring = run(&mut s, "uml.association-class.add", json!({ "from": person, "to": person, "name": "Mentoring" }));
        run(&mut s, "uml.association.set-end", json!({ "association": mentoring, "end": 1, "role": "mentee" }));
        let donald = run(&mut s, "uml.object.add", json!({ "package": w.work, "name": "donaldTheLongestNamedOne", "classifiers": [person] }));
        let link = run(&mut s, "uml.link.add", json!({ "association": mentoring, "ends": [donald, w.jim], "package": w.work }));
        run(&mut s, "uml.slot.clear", json!({ "object": link, "feature": "mentee" }));
        let d = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.work, "name": "Jobs" }));
        let card = run(&mut s, "diagram.place", json!({ "diagram": d, "element": link, "x": 0, "y": 0 }));
        (s, link, d, card, "uml.association.set-end", json!({ "association": mentoring, "end": 1, "role": "" }))
    };
    // A stereotype's value holds a data value, as a file may give it, whose field is renamed.
    let held = || -> Made {
        let mut s = session();
        let w = work(&mut s);
        let place = run(&mut s, "uml.data-type.add", json!({ "package": w.work, "name": "Place" }));
        let street = run(&mut s, "uml.attribute.add", json!({ "class": place, "name": "street", "type": "String" }));
        let audit = run(&mut s, "uml.profile.add", json!({ "name": "Audit" }));
        let audited = run(&mut s, "uml.stereotype.add", json!({ "profile": audit, "name": "Audited", "extends": ["Class"] }));
        let site = run(&mut s, "uml.attribute.add", json!({ "class": audited, "name": "site", "type": place }));
        let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
        let d = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.work, "name": "Jobs" }));
        let card = run(&mut s, "diagram.place", json!({ "diagram": d, "element": job, "x": 0, "y": 0 }));
        let mut s = reopened(&s, |st| {
            let (stereotype, element, site, place, street) = (obj(st, &audited), obj(st, &job), obj(st, &site), obj(st, &place), obj(st, &street));
            let model = archforge_uml::commands::model(st).unwrap();
            let app = st.create(INSTANCE_SPECIFICATION).unwrap();
            st.push(app, instance_specification::CLASSIFIER, Value::Ref(stereotype)).unwrap();
            st.push(model, archforge_core::model::MEMBER, Value::Ref(app)).unwrap();
            archforge_core::link(st, model, archforge_uml::profiles::APPLICATION_LINK, app, element, None).unwrap();
            let fields = vec![(street, vec![Given::String("1".into())])];
            let value = archforge_uml::data_values::DataValue { data_type: place, fields, kept: None, as_is: false };
            archforge_uml::applications::set_values(st, app, site, &[Given::Data(Box::new(value))]).unwrap();
        });
        run(&mut s, "uml.stereotype.show-values", json!({ "diagram": d, "show": true }));
        (s, job, d, card, "uml.attribute.set", json!({ "attribute": street, "name": "streetNameAndNumberOfTheHouseWhereItIs" }))
    };
    let table: [(&str, &dyn Fn() -> Made); 4] = [
        ("its diagram set to show its stereotype's values", &shown),
        ("a field of a data value its stereotype's value holds renamed", &held),
        ("the classifier of an object a value names without a name renamed", &anonymous),
        ("an end's sibling made to read as it does", &numbered),
    ];
    for (said, made) in table {
        let (mut s, l, d, card, cmd, p) = made();
        let size = |s: &S| {
            let b = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &card));
            (b.width, b.height)
        };
        let fitted = |s: &S| figures::fitted_size(s.doc(), obj(s.doc(), &l), obj(s.doc(), &d)).unwrap();
        let was = fitted(&s);
        assert_eq!(size(&s), was, "{said}: at the size its rows ask first");
        one_step(&mut s, cmd, p);
        let now = fitted(&s);
        assert_ne!(now, was, "{said}: its rows ask another size");
        assert_eq!(size(&s), now, "{said}: sized by its rows");
        s.undo().unwrap();
        assert_eq!(size(&s), was, "{said}: one undo gives its size back");
    }
}

/// Stereotype applications applied to each other, which no command makes but a damaged file may
/// hold beside one applied to a link object, end the reach of a change to their stereotype: each is
/// read once. Each link object's card the stereotype is applied to is reached, through any core link
/// from an application as the card reads it, not one more (AR-946).
#[test]
fn applications_applied_to_each_other_end_the_reach_of_a_change() {
    let mut s = session();
    let w = work(&mut s);
    let audit = run(&mut s, "uml.profile.add", json!({ "name": "Audit" }));
    let audited = run(&mut s, "uml.stereotype.add", json!({ "profile": audit, "name": "Audited", "extends": ["Class"] }));
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let other = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.jim, w.acme], "package": w.work }));
    let alone = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.home }));
    let d = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.work, "name": "Jobs" }));
    for (l, y) in [(&job, 0), (&other, 300), (&alone, 600)] {
        run(&mut s, "diagram.place", json!({ "diagram": d, "element": l, "x": 0, "y": y }));
    }
    let mut s = reopened(&s, |st| {
        let (stereotype, job, other) = (obj(st, &audited), obj(st, &job), obj(st, &other));
        let model = archforge_uml::commands::model(st).unwrap();
        let mut application = || {
            let app = st.create(INSTANCE_SPECIFICATION).unwrap();
            st.push(app, instance_specification::CLASSIFIER, Value::Ref(stereotype)).unwrap();
            st.push(model, archforge_core::model::MEMBER, Value::Ref(app)).unwrap();
            app
        };
        let (a, b) = (application(), application());
        let applied = archforge_uml::profiles::APPLICATION_LINK;
        for (from, to, kind) in [(a, job, applied), (a, b, applied), (b, a, applied), (a, other, archforge_core::LinkKind::Satisfaction)] {
            archforge_core::link(st, model, kind, from, to, None).unwrap();
        }
    });
    let was = archforge_uml::testing::cards_reached();
    s.execute("uml.stereotype.set", &json!({ "stereotype": audited, "name": "Checked" })).unwrap();
    assert_eq!(archforge_uml::testing::cards_reached() - was, 2, "the cards of job and other, and not alone's");
}

/// `uml.link.list` names each end of a link as `uml.slot.list` does, by the name `uml.slot.set` finds
/// it by: a link object's two ends without a role that read alike `Person 1` and `Person 2`, and a
/// plain link's ends without a role by their types (AR-946).
#[test]
fn uml_link_list_names_each_end_as_uml_slot_list_does() {
    let mut s = session();
    let w = work(&mut s);
    let person = obj_classifier(&s, &w.don);
    let pairing = run(&mut s, "uml.association-class.add", json!({ "from": person, "to": person, "name": "Pairing" }));
    let pair = run(&mut s, "uml.link.add", json!({ "association": pairing, "ends": [w.don, w.jim], "package": w.work }));
    let knows = run(&mut s, "uml.link.add", json!({ "association": w.knows, "ends": [w.don, w.acme], "package": w.work }));
    let ends = |s: &mut S, l: &str| -> Vec<(String, String)> {
        let out = s.execute("uml.link.list", &json!({ "package": w.work })).unwrap().value;
        let link = out["links"].as_array().unwrap().iter().find(|x| x["id"] == *l).unwrap().clone();
        link["ends"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| (e["end"]["id"].as_str().unwrap().into(), e["end"]["name"].as_str().unwrap().into()))
            .collect()
    };
    let listed = ends(&mut s, &pair);
    let slots = s.execute("uml.slot.list", &json!({ "object": pair })).unwrap().value;
    let named: Vec<(String, String)> = slots["features"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| listed.iter().any(|(id, _)| f["id"] == *id))
        .map(|f| (f["id"].as_str().unwrap().into(), f["name"].as_str().unwrap().into()))
        .collect();
    assert_eq!(listed.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>(), ["Person 1", "Person 2"]);
    assert_eq!(named, listed, "uml.slot.list names them alike");
    assert_eq!(ends(&mut s, &knows).into_iter().map(|(_, n)| n).collect::<Vec<_>>(), ["Person", "Company"], "a plain link's ends");
    run(&mut s, "uml.slot.set", json!({ "object": pair, "feature": listed[1].1, "values": [w.don] }));
    let out = s.execute("uml.link.list", &json!({ "package": w.work })).unwrap().value;
    let link = out["links"].as_array().unwrap().iter().find(|x| x["id"] == *pair).unwrap().clone();
    assert_eq!(link["ends"][1]["object"]["id"], json!(w.don), "the listed name sets that end");
}

/// The name `uml.slot.list` gives each feature of a link object is the one `uml.slot.set` and
/// `uml.slot.clear` find it by, and nothing else (AR-946): an end without a role by its type's name,
/// an attribute by its own, each exactly first and else whatever the case, ends and attributes alike;
/// a name two features answer to whatever the case is refused, naming both. Two ends that read alike
/// are `Company 1` and `Company 2`, and `Company` names neither.
#[test]
fn a_link_objects_features_are_found_by_the_names_uml_slot_list_gives_them_alone() {
    let mut start = session();
    let w = work(&mut start);
    let (person, company) = (obj_classifier(&start, &w.don), obj_classifier(&start, &w.acme));
    let globex = run(&mut start, "uml.object.add", json!({ "package": w.work, "name": "globex", "classifiers": [company] }));
    let hire = run(&mut start, "uml.association-class.add", json!({ "from": person, "to": company, "name": "Hire" }));
    let attribute = run(&mut start, "uml.attribute.add", json!({ "class": hire, "name": "company", "type": "String" }));
    let link = run(&mut start, "uml.link.add", json!({ "association": hire, "ends": [w.don, w.acme], "package": w.work }));
    run(&mut start, "uml.slot.set", json!({ "object": link, "feature": "company", "values": ["Acme Inc"] }));
    let ends = |s: &S| nary::ends(s.doc(), obj(s.doc(), &hire)).into_iter().map(|e| id_of(s.doc(), e)).collect::<Vec<_>>();
    let listed = |s: &mut S| -> Vec<(String, String)> {
        let out = s.execute("uml.slot.list", &json!({ "object": link })).unwrap().value;
        out["features"].as_array().unwrap().iter().map(|f| (f["name"].as_str().unwrap().into(), f["id"].as_str().unwrap().into())).collect()
    };
    let holds = |s: &S| features(s.doc(), obj(s.doc(), &link));
    let mut s = reopened(&start, |_| {});
    let names: Vec<String> = listed(&mut s).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["company", "Person", "Company"]);
    // Each listed name, given back, finds that feature and no other.
    for (name, id) in listed(&mut s) {
        let mut s = reopened(&start, |_| {});
        one_step(&mut s, "uml.slot.clear", json!({ "object": link, "feature": name }));
        let left = holds(&s);
        assert!(!left.contains(&id) && left.len() == 2, "{name}: its slot alone cleared, {left:?}");
    }
    one_step(&mut s, "uml.slot.set", json!({ "object": link, "feature": "Company", "values": [globex] }));
    let employer = obj(s.doc(), &ends(&s)[1]);
    assert_eq!(links::end_object(s.doc(), obj(s.doc(), &link), employer), Ok(obj(s.doc(), &globex)), "Company: the end");
    let company_said = s.execute("uml.slot.list", &json!({ "object": link })).unwrap().value["features"][0]["values"].clone();
    assert_eq!(company_said, json!(["Acme Inc"]), "the attribute company as it was");
    one_step(&mut s, "uml.slot.set", json!({ "object": link, "feature": "PERSON", "values": [w.jim] }));
    let employee = obj(s.doc(), &ends(&s)[0]);
    assert_eq!(links::end_object(s.doc(), obj(s.doc(), &link), employee), Ok(obj(s.doc(), &w.jim)), "an end's name whatever the case");
    let e = refusal(&mut s, "uml.slot.set", json!({ "object": link, "feature": "COMPANY", "values": ["x"] }));
    assert!(matches!(e.reason, Some(Reason::SlotRefused { why: SlotRule::SharedName, .. })), "{:?}", e.reason);
    assert!(e.message.contains("may have 2 features named COMPANY: company of Hire and the end Company of Hire;"), "{}", e.message);
    refusal(&mut s, "uml.slot.clear", json!({ "object": link, "feature": "COMPANY" }));
    // A role that reads as the other end's type: the two are numbered, and the name alone is neither.
    let mut s = reopened(&start, |_| {});
    run(&mut s, "uml.slot.clear", json!({ "object": link, "feature": "company" }));
    run(&mut s, "element.remove", json!({ "ids": [attribute] }));
    run(&mut s, "uml.association.set-end", json!({ "association": hire, "end": 0, "role": "Company" }));
    let names: Vec<String> = listed(&mut s).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["Company 1", "Company 2"]);
    one_step(&mut s, "uml.slot.set", json!({ "object": link, "feature": "company 2", "values": [globex] }));
    let employer = obj(s.doc(), &ends(&s)[1]);
    assert_eq!(links::end_object(s.doc(), obj(s.doc(), &link), employer), Ok(obj(s.doc(), &globex)), "company 2: the second end");
    one_step(&mut s, "uml.slot.set", json!({ "object": link, "feature": "Company 1", "values": [w.jim] }));
    let employee = obj(s.doc(), &ends(&s)[0]);
    assert_eq!(links::end_object(s.doc(), obj(s.doc(), &link), employee), Ok(obj(s.doc(), &w.jim)), "Company 1: the first end");
    let e = refusal(&mut s, "uml.slot.set", json!({ "object": link, "feature": "Company", "values": [w.acme] }));
    assert!(matches!(e.reason, Some(Reason::SlotRefused { why: SlotRule::NotItsFeature, .. })), "Company names neither end, {:?}", e.reason);
}

/// A link object's line whose end card is nested in another card goes when that card is unplaced,
/// and the link object's card, left on the diagram, grows to list its ends.
#[test]
fn a_link_objects_card_grows_when_a_card_holding_an_end_is_unplaced() {
    let mut s = session();
    let w = work(&mut s);
    let inner = run(&mut s, "uml.package.add", json!({ "name": "Inner", "parent": w.work }));
    run(&mut s, "uml.object.move", json!({ "object": w.don, "package": inner }));
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let d = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.work, "name": "Jobs" }));
    let holder = run(&mut s, "diagram.place", json!({ "diagram": d, "element": inner, "x": 0, "y": 300, "width": 400, "height": 300 }));
    let don = run(&mut s, "diagram.place", json!({ "diagram": d, "element": w.don, "x": 40, "y": 380, "parent": holder }));
    let acme = run(&mut s, "diagram.place", json!({ "diagram": d, "element": w.acme, "x": 800, "y": 380 }));
    run(&mut s, "diagram.connect", json!({ "diagram": d, "element": job, "source": don, "target": acme }));
    let (width, height) = figures::object_size(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d));
    let card = run(&mut s, "diagram.place", json!({ "diagram": d, "element": job, "x": 500, "y": 0, "width": width, "height": height }));
    let stored = |s: &S| archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &card)).height;
    let asked = |s: &S| f64::from(figures::card(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d)).unwrap().height());
    assert_eq!(archforge_diagram::node_tree(s.doc(), obj(s.doc(), &holder)), [obj(s.doc(), &holder), obj(s.doc(), &don)], "don's card is nested");
    one_step(&mut s, "diagram.unplace", json!({ "nodes": [holder] }));
    assert!(edges(&s, &job).is_empty(), "the line went with don's card");
    assert!(stored(&s) > height && stored(&s) >= asked(&s), "{} for {}", stored(&s), asked(&s));
}

/// An end of the association class that the class at the other end owns, as a file may have it, is a
/// link object's feature as the association class's own ends are: `uml.slot.set` names it by its id and
/// moves it, and the link object lists its slot.
#[test]
fn a_link_objects_end_a_class_owns_is_set_by_its_id() {
    use archforge_uml::{association, class};
    let mut s = session();
    let w = work(&mut s);
    let person = obj_classifier(&s, &w.don);
    let mut s = reopened(&s, |st| {
        let (job, end, person) = (obj(st, &w.job), obj(st, &w.employer), obj(st, &person));
        st.remove_value(job, association::OWNED_END, &Value::Ref(end)).unwrap();
        st.push(person, class::OWNED_ATTRIBUTE, Value::Ref(end)).unwrap();
        // memberEnd, which ownedEnd subsets, lost it too.
        st.push(job, association::MEMBER_END, Value::Ref(end)).unwrap();
    });
    let st = s.doc();
    assert_eq!(st.container(obj(st, &w.employer)).unwrap().map(|(c, _)| id_of(st, c)), Some(person), "Person owns employer");
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme] }));
    let company = obj_classifier(&s, &w.acme);
    let acme2 = run(&mut s, "uml.object.add", json!({ "package": w.work, "name": "acme2", "classifiers": [company] }));
    one_step(&mut s, "uml.slot.set", json!({ "object": job, "feature": w.employer, "values": [acme2] }));
    assert_eq!(links::row_text(s.doc(), obj(s.doc(), &job)), "don —employee/employer— acme2");
    assert!(listed(&mut s, "uml.slot.list", "features", json!({ "object": job })).contains(&w.employer), "listed");
}

/// A link object whose file holds two slots for one end is refused a new object at that end, as the
/// end's shape (`link.end.shape`), by uml.slot.set and by uml.link.reconnect alike, even onto the
/// object there already; its card lists both while its line is drawn, the line showing one,
/// so that what to clear is in sight; uml.slot.clear takes both, and the end is set again.
#[test]
fn a_link_objects_end_with_two_slots_is_cleared_before_it_is_set() {
    let mut s = session();
    let w = work(&mut s);
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut s, &w.work, &[&w.don, &w.acme]);
    draw(&mut s, &d, &job, &nodes[0], &nodes[1]);
    let mut s = reopened(&s, |st| {
        let (l, end, jim) = (obj(st, &job), obj(st, &w.employee), obj(st, &w.jim));
        let v = values::make(st, &Given::Instance(jim), None).unwrap();
        let extra = st.create(SLOT).unwrap();
        st.set(extra, slot::DEFINING_FEATURE, Value::Ref(end)).unwrap();
        st.push(extra, slot::VALUE, Value::Ref(v)).unwrap();
        st.push(l, instance_specification::SLOT, Value::Ref(extra)).unwrap();
    });
    assert_eq!(rows(&s, &job, &d), ["employee = don", "employee = jim"], "both slots of the doubled end, the other end left to the line");
    let e = refusal(&mut s, "uml.slot.set", json!({ "object": job, "feature": "employee", "values": [w.jim] }));
    assert!(matches!(&e.reason, Some(Reason::SlotRefused { why: SlotRule::EndShape(EndMend::Clear), .. })), "{e}");
    assert!(
        e.message.ends_with("has 2 slots for its end employee, where it has one (link.end.shape); take them away with uml.slot.clear first"),
        "{e}"
    );
    for onto in [&w.don, &w.jim] {
        let moved = refusal(&mut s, "uml.link.reconnect", json!({ "link": job, "end": 0, "object": onto }));
        assert!(matches!(&moved.reason, Some(Reason::SlotRefused { why: SlotRule::EndShape(EndMend::Clear), .. })), "{onto}: {moved}");
        assert_eq!((moved.message.as_str(), moved.key.as_deref()), (e.message.as_str(), Some("end")), "onto {onto}, as uml.slot.set says it");
    }
    one_step(&mut s, "uml.slot.clear", json!({ "object": job, "feature": "employee" }));
    one_step(&mut s, "uml.slot.set", json!({ "object": job, "feature": "employee", "values": [w.jim] }));
    assert_eq!(links::row_text(s.doc(), obj(s.doc(), &job)), "jim —employee/employer— acme");
}

/// A link object's end slot that a file gives a second object is left with one alone when the end is
/// set, by uml.slot.set or uml.link.reconnect, even to the object its first value names already.
#[test]
fn a_link_objects_end_slot_with_two_objects_keeps_one_when_set_to_its_first() {
    let mut s = session();
    let w = work(&mut s);
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let mut s = reopened(&s, |st| {
        let (l, end, jim) = (obj(st, &job), obj(st, &w.employee), obj(st, &w.jim));
        let held = objects::slots(st, l).into_iter().find(|x| st.get(*x, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(end)).unwrap();
        let v = values::make(st, &Given::Instance(jim), None).unwrap();
        st.push(held, slot::VALUE, Value::Ref(v)).unwrap();
    });
    let named = |s: &S| {
        let st = s.doc();
        let (l, end) = (obj(st, &job), obj(st, &w.employee));
        let held = objects::slots(st, l).into_iter().find(|x| st.get(*x, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(end)).unwrap();
        let values = st.list(held, slot::VALUE).unwrap();
        values.iter().map(|v| id_of(st, st.get(v.as_ref().unwrap(), instance_value::INSTANCE).unwrap().as_ref().unwrap())).collect::<Vec<_>>()
    };
    assert_eq!(named(&s), [w.don.clone(), w.jim.clone()], "the file's two objects at one end");
    run(&mut s, "uml.slot.set", json!({ "object": job, "feature": "employee", "values": [w.don] }));
    assert_eq!(named(&s), vec![w.don.clone()], "uml.slot.set leaves don alone");
    s.undo().unwrap();
    assert_eq!(named(&s), [w.don.clone(), w.jim.clone()], "one undo step gives both back");
    run(&mut s, "uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.don }));
    assert_eq!(named(&s), vec![w.don.clone()], "uml.link.reconnect leaves don alone");
}

/// A link object's end whose object its line does not show there keeps its row on the card, as a merge
/// leaves it when one side moved the end and the other drew the line to the old object; the end its
/// line shows is left to the line.
#[test]
fn a_link_objects_end_its_line_shows_another_object_at_stays_on_its_card() {
    let mut s = session();
    let w = work(&mut s);
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut s, &w.work, &[&w.don, &w.acme]);
    draw(&mut s, &d, &job, &nodes[0], &nodes[1]);
    assert_eq!(rows(&s, &job, &d), Vec::<String>::new(), "its line says both ends");
    let s = reopened(&s, |st| {
        let (l, end, jim) = (obj(st, &job), obj(st, &w.employee), obj(st, &w.jim));
        let held = objects::slots(st, l).into_iter().find(|x| st.get(*x, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(end)).unwrap();
        let value = st.list(held, slot::VALUE).unwrap()[0].as_ref().unwrap();
        st.set(value, instance_value::INSTANCE, Value::Ref(jim)).unwrap();
    });
    assert_eq!(links::row_text(s.doc(), obj(s.doc(), &job)), "jim —employee/employer— acme");
    assert_eq!(edges(&s, &job), [[w.don.clone(), w.acme.clone()]], "its line still at don");
    assert_eq!(rows(&s, &job, &d), ["employee = jim"], "the end the line shows wrongly, on the card");
}

/// A link object's end slot that a file gives a second object beside the one its line shows keeps its
/// row on the card, both values in sight, where the line would hide the second (AR-946).
#[test]
fn a_link_objects_end_slot_with_a_second_object_keeps_its_row_on_its_card() {
    let mut s = session();
    let w = work(&mut s);
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut s, &w.work, &[&w.don, &w.acme]);
    draw(&mut s, &d, &job, &nodes[0], &nodes[1]);
    let s = reopened(&s, |st| {
        let (l, end, jim) = (obj(st, &job), obj(st, &w.employee), obj(st, &w.jim));
        let held = objects::slots(st, l).into_iter().find(|x| st.get(*x, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(end)).unwrap();
        let v = values::make(st, &Given::Instance(jim), None).unwrap();
        st.push(held, slot::VALUE, Value::Ref(v)).unwrap();
    });
    let listed = rows(&s, &job, &d);
    assert!(listed.len() == 1 && listed[0].starts_with("employee = ") && ["don", "jim"].iter().all(|o| listed[0].contains(o)), "{listed:?}");
}

/// A file's instance that both an association and an association class classify stays a link of
/// the association, whichever it names first: never a link object.
#[test]
fn an_association_before_an_association_class_keeps_a_link_its_own() {
    use archforge_uml::{ASSOCIATION, ASSOCIATION_CLASS, CLASS, INSTANCE_SPECIFICATION, PACKAGE, PROPERTY};
    use archforge_uml::{association, instance_specification, named_element, package, typed_element};
    let s = session_shaped(|st| {
        let named = |st: &mut Store, class, name: &str| {
            let o = st.create(class).unwrap();
            st.set(o, named_element::NAME, Value::str(name)).unwrap();
            o
        };
        let firm = named(st, PACKAGE, "Firm");
        let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(firm)).unwrap();
        let classes = [(CLASS, "Person"), (CLASS, "Company"), (ASSOCIATION_CLASS, "Job"), (ASSOCIATION, "knows")].map(|(class, name)| {
            let c = named(st, class, name);
            st.push(firm, package::PACKAGED_ELEMENT, Value::Ref(c)).unwrap();
            c
        });
        for a in [classes[2], classes[3]] {
            for ty in [classes[0], classes[1]] {
                let end = st.create(PROPERTY).unwrap();
                st.set(end, typed_element::TYPE, Value::Ref(ty)).unwrap();
                st.push(a, association::MEMBER_END, Value::Ref(end)).unwrap();
                st.push(a, association::OWNED_END, Value::Ref(end)).unwrap();
            }
        }
        let both = named(st, INSTANCE_SPECIFICATION, "both");
        st.push(both, instance_specification::CLASSIFIER, Value::Ref(classes[2])).unwrap();
        st.push(both, instance_specification::CLASSIFIER, Value::Ref(classes[3])).unwrap();
        st.push(firm, package::PACKAGED_ELEMENT, Value::Ref(both)).unwrap();
    });
    let (both, knows) = (named(&s, "both"), named(&s, "knows"));
    let st = s.doc();
    assert_eq!(links::association_of(st, obj(st, &both)).map(|a| id_of(st, a)), Some(knows));
    assert!(links::is_link(st, obj(st, &both)) && !links::is_link_object(st, obj(st, &both)));
}

/// `uml.link.add` tells an agent how to draw what it makes: a diamond with legs for a link of an
/// association of three ends or more, and for a link object of an association class of as many,
/// which only a file makes, its card alone.
#[test]
fn link_add_says_a_link_object_of_three_ends_is_drawn_as_its_card() {
    let specs = links::specs();
    let add = specs.iter().find(|c| c.id == "uml.link.add").unwrap();
    assert!(add.params.contains("a link of an association of three ends or more a diamond"), "{}", add.params);
    assert!(add.params.contains("a link object of an association class of three ends or more, which only a file makes, is drawn as its card alone"));
}

/// A link of an association class of three ends, as only a file makes one, is a link object but no
/// n-ary link: its slots draw no legs, and an end set takes one object in one undo step.
#[test]
fn a_link_object_of_three_ends_draws_no_legs_and_its_end_takes_one_object() {
    let mut s = session_shaped(ternary_job);
    let (work, job) = (named(&s, "Firm"), named(&s, "Job"));
    let [don, acme, here, there] = ternary_objects(&mut s);
    let made = s.execute("uml.link.add", &json!({ "association": job, "ends": [don, acme, here] })).unwrap().value;
    let (link, site) = (made["id"].as_str().unwrap().to_string(), made["slots"][2].as_str().unwrap().to_string());
    let st = s.doc();
    assert!(links::is_link_object(st, obj(st, &link)) && !links::is_nary(st, obj(st, &link)), "an association class is never n-ary");
    let (d, cards) = diagram(&mut s, &work, &[&don, &acme, &here, &there]);
    let card = run(&mut s, "diagram.place", json!({ "diagram": d, "element": link, "x": 400, "y": 0 }));
    refusal(&mut s, "diagram.connect", json!({ "diagram": d, "element": site, "source": card, "target": cards[2] }));
    one_step(&mut s, "uml.slot.set", json!({ "object": link, "feature": "site", "values": [there] }));
    assert_eq!(links::row_text(s.doc(), obj(s.doc(), &link)), "Job(don, acme, there)");
    refusal(&mut s, "uml.slot.set", json!({ "object": link, "feature": "site", "values": [here, there] }));
    assert!(s.doc().alive().all(|o| s.doc().class_of(o).ok() != Some(archforge_diagram::EDGE)), "no leg anywhere");
}

/// A row a slot's path takes off a link object's card is never among the rows its line gives back: a
/// merge that leaves an end its line does not say gives back what that end's row needs, just what the
/// card grew by, while the path keeps another row off it (AR-951).
#[test]
fn a_row_a_path_takes_off_is_never_given_back() {
    let mut s = session();
    let w = work(&mut s);
    let person = id_of(s.doc(), objects::classifiers_of(s.doc(), obj(s.doc(), &w.don))[0]);
    run(&mut s, "uml.attribute.add", json!({ "class": w.job, "name": "mentor", "type": person }));
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    run(&mut s, "uml.slot.set", json!({ "object": job, "feature": "mentor", "values": [w.jim] }));
    let (d, cards) = diagram(&mut s, &w.work, &[&w.don, &w.acme, &w.jim]);
    draw(&mut s, &d, &job, &cards[0], &cards[1]);
    run(&mut s, "uml.slot.show-path", json!({ "diagram": d, "object": job, "feature": "mentor", "show": true }));
    let height = |s: &S| figures::card(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d)).unwrap().height();
    let given_back = |s: &S| UmlNotation.card_rows_given_back(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d));
    assert_eq!((rows(&s, &job, &d), given_back(&s)), (Vec::<String>::new(), 0.0), "the line says both ends, the path mentor");
    let before = height(&s);
    let s = reopened(&s, |st| {
        let (l, end, jim) = (obj(st, &job), obj(st, &w.employee), obj(st, &w.jim));
        let held = objects::slots(st, l).into_iter().find(|x| st.get(*x, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(end)).unwrap();
        let v = st.list(held, slot::VALUE).unwrap()[0].as_ref().unwrap();
        st.set(v, instance_value::INSTANCE, Value::Ref(jim)).unwrap();
    });
    assert_eq!(rows(&s, &job, &d), ["employee = jim"], "the end's row is back, mentor's still off");
    assert!(given_back(&s) > 0.0 && (given_back(&s) - (height(&s) - before)).abs() < 0.01, "{} given back", given_back(&s));
}

/// Whatever draws a path of a link object's slot, moves it or takes it away, its card keeps the size
/// its own rows ask, in the command's own undo step (AR-951): `uml.slot.show-path` both ways,
/// `diagram.disconnect`, the card at its end unplaced, `uml.slot.set` to an object the diagram does
/// not show and to one it does, `uml.slot.clear`, and `element.remove` of the object its value names. A
/// card made larger by hand keeps the room it was given beyond its rows. An end of the link is drawn as
/// no path, nor taken off as one, refused for a reason of its own: its line says it.
#[test]
fn a_link_objects_card_follows_its_rows_as_its_paths_come_and_go() {
    let mut start = session();
    let w = work(&mut start);
    let person = id_of(start.doc(), objects::classifiers_of(start.doc(), obj(start.doc(), &w.don))[0]);
    run(&mut start, "uml.attribute.add", json!({ "class": w.job, "name": "mentor", "type": person }));
    let tall = "a person with a name far wider than the card's title";
    let off = run(&mut start, "uml.object.add", json!({ "package": w.work, "name": tall, "classifiers": [person] }));
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    run(&mut start, "uml.slot.set", json!({ "object": job, "feature": "mentor", "values": [w.jim] }));
    let (d, cards) = diagram(&mut start, &w.work, &[&w.don, &w.acme, &w.jim]);
    let (_, card) = draw(&mut start, &d, &job, &cards[0], &cards[1]);
    let size = |s: &S| {
        let b = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &card));
        (b.width, b.height)
    };
    let fitted = |s: &S| figures::fitted_size(s.doc(), obj(s.doc(), &job), obj(s.doc(), &d)).unwrap();
    let show = |on: bool| json!({ "diagram": d, "object": job, "feature": "mentor", "show": on });
    let set = |to: &str| json!({ "object": job, "feature": "mentor", "values": [to] });
    let path = |s: &S| {
        let st = s.doc();
        let on_job =
            |e: &Obj| archforge_uml::slot_paths::is_drawn(st, obj(st, &d), st.get(*e, archforge_diagram::edge::ELEMENT).unwrap().as_ref().unwrap());
        st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_diagram::EDGE)).find(on_job).map(|e| id_of(st, e))
    };
    let listing = fitted(&start);
    assert_eq!((size(&start), rows(&start, &job, &d)), (listing, vec!["mentor = jim".to_string()]), "its row listed");
    for on in [true, false] {
        let e = refusal(&mut start, "uml.slot.show-path", json!({ "diagram": d, "object": job, "feature": "employee", "show": on }));
        let end = Reason::SlotRefused { object: ": Job".into(), feature: "employee".into(), why: SlotRule::LineEnd };
        assert_eq!((e.key.as_deref(), e.reason), (Some("feature"), Some(end)), "an end is its line's to say, shown {on}");
    }
    one_step(&mut start, "uml.slot.show-path", show(true));
    let drawn = fitted(&start);
    assert_eq!((size(&start), rows(&start, &job, &d)), (drawn, Vec::new()), "the row given to the path");
    assert!(drawn.1 < listing.1, "shorter, {drawn:?} from {listing:?}");
    let edge = path(&start).expect("the path to jim");
    let taken: [(&str, Json, &[&str]); 6] = [
        ("uml.slot.show-path", show(false), &["mentor = jim"]),
        ("diagram.disconnect", json!({ "edge": edge }), &["mentor = jim"]),
        ("diagram.unplace", json!({ "nodes": [cards[2]] }), &["mentor = jim"]),
        ("uml.slot.set", set(&off), &["mentor = a person with a name far wider than the card's title"]),
        ("uml.slot.clear", json!({ "object": job, "feature": "mentor" }), &[]),
        ("element.remove", json!({ "ids": [w.jim] }), &[]),
    ];
    for by_hand in [(0.0, 0.0), (40.0, 14.0)] {
        for (cmd, p, left) in &taken {
            let mut s = reopened(&start, |_| {});
            if by_hand != (0.0, 0.0) {
                run(&mut s, "diagram.resize", json!({ "node": card, "width": drawn.0 + by_hand.0, "height": drawn.1 + by_hand.1 }));
            }
            one_step(&mut s, cmd, p.clone());
            assert_eq!(path(&s), None, "{cmd}: no path left");
            assert_eq!(rows(&s, &job, &d), *left, "{cmd}");
            let asked = fitted(&s);
            assert_eq!(size(&s), (asked.0 + by_hand.0, asked.1 + by_hand.1), "{cmd}: its rows and the room it was given");
            if *cmd == "uml.slot.set" {
                assert!(asked.0 > listing.0, "{cmd}: wider for the longer name, {asked:?}");
            }
        }
    }
    run(&mut start, "diagram.place", json!({ "diagram": d, "element": off, "x": 400, "y": 800 }));
    one_step(&mut start, "uml.slot.set", set(&off));
    assert_eq!((path(&start), size(&start)), (Some(edge), fitted(&start)), "moved to another object's card, the path's edge and the card stay");
}

/// The findings of `rule` that `uml.object.findings` lists, each by its subjects.
fn found(s: &mut S, rule: &str) -> Vec<Vec<String>> {
    let out = s.execute("uml.object.findings", &json!({})).unwrap().value;
    let of_rule = out["findings"].as_array().unwrap().iter().filter(|f| f["rule"] == rule);
    of_rule.map(|f| f["subjects"].as_array().unwrap().iter().map(|u| u.as_str().unwrap().to_string()).collect()).collect()
}

/// A link object's line that a merge left at jim's card, where its end names don, is `link.end.line`
/// until the end is set to don, by uml.link.reconnect or uml.slot.set, which moves it back to don's
/// card in one step; its line on another diagram, at the right cards, keeps its bends, and setting the
/// end to don again changes nothing.
#[test]
fn a_links_line_at_another_card_goes_back_when_its_end_is_set_to_the_object_it_names() {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme, &w.jim]);
    let (stale, _) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let other = run(&mut start, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.work, "name": "More jobs" }));
    let more: Vec<String> =
        [&w.don, &w.acme].iter().map(|o| run(&mut start, "diagram.place", json!({ "diagram": other, "element": o, "x": 0, "y": 0 }))).collect();
    let (kept, _) = draw(&mut start, &other, &job, &more[0], &more[1]);
    start.execute("diagram.route", &json!({ "edge": kept, "points": [{ "x": 100, "y": 900 }] })).unwrap();
    let bends = |s: &S| s.doc().list(obj(s.doc(), &kept), archforge_diagram::edge::WAYPOINT).unwrap().len();
    for (cmd, p) in [
        ("uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.don })),
        ("uml.slot.set", json!({ "object": job, "feature": "employee", "values": [w.don] })),
    ] {
        let mut s = reopened(&start, |st| st.set(obj(st, &stale), archforge_diagram::edge::SOURCE, Value::Ref(obj(st, &nodes[2]))).unwrap());
        assert_eq!(
            found(&mut s, "link.end.line"),
            [[job.clone(), w.employee.clone(), stale.clone(), nodes[2].clone(), w.don.clone(), w.jim.clone()]],
            "{cmd}"
        );
        one_step(&mut s, cmd, p.clone());
        assert_eq!(edges(&s, &job), [[w.don.clone(), w.acme.clone()], [w.don.clone(), w.acme.clone()]], "{cmd}: back at don's card");
        assert_eq!((found(&mut s, "link.end.line").len(), bends(&s)), (0, 1), "{cmd}: the right line keeps its bend");
        let before = picture(s.doc());
        run(&mut s, cmd, p);
        assert_eq!(picture(s.doc()), before, "{cmd} onto don again changes nothing");
    }
}

/// Setting a cleared end of a link object draws what setting it directly draws (AR-946): the end is
/// set as it is set from the object whose card its line is drawn at. With jim's card on the diagram,
/// the line moves onto it; with none, the line goes and the card lists the end; set to don, at whose
/// card the line is drawn, nothing moves. Each by `uml.slot.set` and by `uml.link.reconnect`, against
/// the same set made directly, the lines, their bends, the card's rows and size and what is found
/// alike. Set directly to the object it names already, an end keeps a line a merge left at another
/// card as it is, found as `link.end.line`, and changes nothing.
#[test]
fn setting_a_cleared_end_draws_what_setting_it_directly_draws() {
    use archforge_diagram::edge;
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme]);
    let (line, card) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    start.execute("diagram.route", &json!({ "edge": line, "points": [{ "x": 300, "y": 900 }] })).unwrap();
    let at_start = drawing(&start, &d);
    let size = |s: &S| {
        let b = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &card));
        (b.width, b.height)
    };
    let table: Vec<(&str, bool, &str)> =
        vec![("jim's card shown", true, &w.jim), ("no card of jim", false, &w.jim), ("don, at whose card it is", false, &w.don)];
    for (said, shown, to) in table {
        let set = ("uml.slot.set", json!({ "object": job, "feature": "employee", "values": [to] }));
        let reconnect = ("uml.link.reconnect", json!({ "link": job, "end": 0, "object": to }));
        for (cmd, p) in [set, reconnect] {
            let (mut direct, mut cleared) = (reopened(&start, |_| {}), reopened(&start, |_| {}));
            for s in [&mut direct, &mut cleared] {
                if shown {
                    run(s, "diagram.place", json!({ "diagram": d, "element": w.jim, "x": 800, "y": 400 }));
                }
            }
            one_step(&mut cleared, "uml.slot.clear", json!({ "object": job, "feature": "employee" }));
            // Set directly to don, it changes nothing, so it keeps no undo step.
            run(&mut direct, cmd, p.clone());
            one_step(&mut cleared, cmd, p);
            let alike = |s: &mut S| (drawing(s, &d), rows(s, &job, &d), size(s), found(s, "link.end.line"));
            let (that, this) = (alike(&mut direct), alike(&mut cleared));
            assert_eq!(this, that, "{said}, {cmd} after a clear: as a direct set draws it");
            match (shown, to == w.don) {
                (true, _) => assert_eq!(edges(&cleared, &job), [[w.jim.clone(), w.acme.clone()]], "{said}: onto jim's card"),
                (false, false) => assert!(
                    archforge_diagram::views_of(cleared.doc(), obj(cleared.doc(), &job)).1.is_empty()
                        && this.1.contains(&"employee = jim".to_string()),
                    "{said}: the line gone, the end listed: {:?}",
                    this.1
                ),
                (false, true) => assert_eq!(this.0, at_start, "{said}: nothing moved"),
            }
        }
    }
    let stale = |st: &mut Store| {
        let jim = node_in(st, obj(st, &d), obj(st, &w.jim), (800.0, 400.0, 120.0, 60.0));
        st.set(obj(st, &line), edge::SOURCE, Value::Ref(jim)).unwrap();
        st.destroy(obj(st, &nodes[0])).unwrap();
    };
    let mut s = reopened(&start, stale);
    let before = (drawing(&s, &d), found(&mut s, "link.end.line"));
    assert_eq!(before.1.len(), 1, "a line at jim's card where its end names don");
    run(&mut s, "uml.slot.set", json!({ "object": job, "feature": "employee", "values": [w.don] }));
    assert_eq!((drawing(&s, &d), found(&mut s, "link.end.line")), before, "set directly to don, which it names: nothing changes");
}

/// A link object's card whose line a merge left between the wrong cards at both ends lists both ends,
/// drawn taller than its node by what the line gives back; once that line is disconnected, its node
/// keeps the height the card was drawn at, so the rows still fit (AR-946).
#[test]
fn a_link_objects_card_keeps_the_rows_its_stale_line_gave_back_once_the_line_goes() {
    use archforge_diagram::edge;
    let mut s = session();
    let w = work(&mut s);
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut s, &w.work, &[&w.don, &w.acme]);
    let (line, card) = draw(&mut s, &d, &job, &nodes[0], &nodes[1]);
    let mut s = reopened(&s, |st| {
        st.set(obj(st, &line), edge::SOURCE, Value::Ref(obj(st, &nodes[1]))).unwrap();
        st.set(obj(st, &line), edge::TARGET, Value::Ref(obj(st, &nodes[0]))).unwrap();
    });
    let height = |s: &S| archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &card)).height;
    let (st, l, at) = (s.doc(), obj(s.doc(), &job), obj(s.doc(), &d));
    let (stored, back, asks) = (height(&s), f64::from(figures::rows_given_back(st, l, at)), f64::from(figures::card(st, l, at).unwrap().height()));
    assert!(back > 0.0 && stored + back >= asks, "drawn {stored} + {back} for the {asks} its rows ask");
    one_step(&mut s, "diagram.disconnect", json!({ "edge": line }));
    assert_eq!(height(&s), asks, "the card keeps the height it was drawn at, past the {stored} its node had");
}

/// The shapes a file may give the end `end` of the link `l` other than one slot of one value naming an
/// object, each with the edit that makes it, `other` the object a second value or slot names.
fn misshapen() -> Vec<(links::EndShape, fn(&mut Store, Obj, Obj, Obj))> {
    use links::EndShape::{NoObject, NoSlot, Slots, Values};
    fn held(st: &Store, l: Obj, end: Obj) -> Obj {
        objects::slots(st, l).into_iter().find(|x| st.get(*x, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(end)).unwrap()
    }
    fn only(st: &mut Store, l: Obj, end: Obj, given: &Given) {
        let s = held(st, l, end);
        for v in st.list(s, slot::VALUE).unwrap() {
            st.destroy(v.as_ref().unwrap()).unwrap();
        }
        let v = values::make(st, given, None).unwrap();
        st.push(s, slot::VALUE, Value::Ref(v)).unwrap();
    }
    vec![
        (NoSlot, |st, l, end, _| archforge_core::destroy_with_links(st, held(st, l, end)).map(drop).unwrap()),
        (Slots(2), |st, l, end, other| {
            let (extra, v) = (st.create(SLOT).unwrap(), values::make(st, &Given::Instance(other), None).unwrap());
            st.set(extra, slot::DEFINING_FEATURE, Value::Ref(end)).unwrap();
            st.push(extra, slot::VALUE, Value::Ref(v)).unwrap();
            st.push(l, instance_specification::SLOT, Value::Ref(extra)).unwrap();
        }),
        (Values(0), |st, l, end, _| {
            let s = held(st, l, end);
            for v in st.list(s, slot::VALUE).unwrap() {
                st.destroy(v.as_ref().unwrap()).unwrap();
            }
        }),
        (Values(2), |st, l, end, other| {
            let v = values::make(st, &Given::Instance(other), None).unwrap();
            st.push(held(st, l, end), slot::VALUE, Value::Ref(v)).unwrap();
        }),
        (NoObject, |st, l, end, _| only(st, l, end, &Given::Null)),
        (NoObject, |st, l, end, _| only(st, l, end, &Given::String("don".into()))),
    ]
}

/// Every shape a file may give a link's end other than one slot naming one object, at a link object
/// and at a plain link drawn with their lines: `link.end.shape` finds it, about the link and the end,
/// but an end without a slot, not given yet; and every command that reads or writes a link, its slots or its line, run on it, is refused typed
/// under a parameter or carried out, never a store error. A command that sets the end, by
/// uml.link.reconnect or a link object's uml.slot.set, leaves it naming the object given, its lines at
/// that object's card, but where it has several slots, which it refuses as `link.end.shape`.
#[test]
fn every_misshapen_end_is_found_and_each_link_command_refuses_or_mends_it() {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let knows = run(&mut start, "uml.link.add", json!({ "association": w.knows, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme, &w.jim]);
    let (job_line, _) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let knows_line = run(&mut start, "diagram.connect", json!({ "diagram": d, "element": knows, "source": nodes[0], "target": nodes[1] }));
    let knows_end = id_of(start.doc(), nary::ends(start.doc(), obj(start.doc(), &w.knows))[0]);
    for (shape, make) in misshapen() {
        for (l, end, line) in [(&job, &w.employee, &job_line), (&knows, &knows_end, &knows_line)] {
            let fresh = || reopened(&start, |st| make(st, obj(st, l), obj(st, end), obj(st, &w.jim)));
            let mut s = fresh();
            let held = |s: &S| links::end_object(s.doc(), obj(s.doc(), l), obj(s.doc(), end));
            assert_eq!(held(&s), Err(shape), "{shape:?} at {l}");
            // An end without a slot is not given yet, which is no finding.
            let expected = if shape == links::EndShape::NoSlot { vec![] } else { vec![vec![l.clone(), end.clone()]] };
            assert_eq!(found(&mut s, "link.end.shape"), expected, "{shape:?} at {l}");
            let sets = [
                ("uml.link.reconnect", json!({ "link": l, "end": 0, "object": w.jim })),
                ("uml.slot.set", json!({ "object": l, "feature": end, "values": [w.jim] })),
            ];
            let others = [
                ("uml.slot.clear", json!({ "object": l, "feature": end })),
                ("uml.slot.set", json!({ "object": l, "feature": w.salary, "values": ["5"] })),
                ("uml.slot.list", json!({ "object": l })),
                ("uml.slot.show-type", json!({ "object": l, "feature": end, "diagram": d, "show": true })),
                ("uml.link.list", json!({ "package": w.work })),
                ("uml.link.list", json!({ "object": w.don })),
                ("uml.object.findings", json!({})),
                ("uml.object.rename", json!({ "object": l, "name": "gig" })),
                ("uml.object.move", json!({ "object": l, "package": w.home })),
                ("uml.object.set", json!({ "object": l, "classifiers": [if l == &job { &w.job } else { &w.knows }] })),
                ("element.remove", json!({ "ids": [l] })),
                ("element.remove", json!({ "ids": [w.don] })),
                ("diagram.disconnect", json!({ "edge": line })),
                ("diagram.connect", json!({ "diagram": d, "element": l, "source": nodes[2], "target": nodes[1] })),
                ("diagram.unplace", json!({ "nodes": [nodes[0]] })),
                ("diagram.place", json!({ "diagram": d, "element": l, "x": 600, "y": 600 })),
            ];
            for (setting, (cmd, p)) in sets.iter().map(|c| (true, c)).chain(others.iter().map(|c| (false, c))) {
                let mut s = fresh();
                let said = format!("{shape:?} at {l}: {cmd} {p}");
                match s.execute(cmd, p) {
                    Ok(_) if setting => {
                        assert_eq!(held(&s), Ok(obj(s.doc(), &w.jim)), "{said}: the end names jim alone");
                        assert_eq!(links::stale_lines(s.doc(), obj(s.doc(), l)), [], "{said}: its lines at jim's card");
                        assert_ne!(shape, links::EndShape::Slots(2), "{said}: several slots are refused");
                    }
                    Ok(_) => {}
                    Err(EngineError::Failed { error, .. }) => {
                        assert!(error.key.is_some(), "{said}: a store error, {error}");
                        // A plain link has no slots for uml.slot.set to set.
                        let several = setting && shape == links::EndShape::Slots(2) && (cmd == &"uml.link.reconnect" || l == &job);
                        // What mends it: a link object's slots cleared, a plain link drawn again.
                        let mend = if l == &job { EndMend::Clear } else { EndMend::Redraw };
                        let typed = matches!(error.reason, Some(Reason::SlotRefused { why: SlotRule::EndShape(m), .. }) if m == mend);
                        assert!(!several || typed, "{said}: refused as link.end.shape, mended by {mend:?}, {error}");
                    }
                    Err(other) => panic!("{said}: {other}"),
                }
                found(&mut s, "link.end.shape");
            }
        }
    }
}

/// What the agents' manual, `uml.object.findings`' help and the README say of an end of several
/// slots is what the commands give (AR-946): `uml.link.reconnect` and `uml.slot.set` refuse it at a link
/// object as `EndShape(Clear)` and `uml.link.reconnect` at a plain link as `EndShape(Redraw)`, each
/// named where the finding is described, and none says the commands set it whole.
#[test]
fn the_docs_say_the_refusals_an_end_of_several_slots_gets() {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let knows = run(&mut start, "uml.link.add", json!({ "association": w.knows, "ends": [w.don, w.acme], "package": w.work }));
    let knows_end = id_of(start.doc(), nary::ends(start.doc(), obj(start.doc(), &w.knows))[0]);
    let (_, doubled) = misshapen().into_iter().find(|(shape, _)| *shape == links::EndShape::Slots(2)).unwrap();
    let mut given = Vec::new();
    for (l, end, cmd, p) in [
        (&job, &w.employee, "uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.jim })),
        (&job, &w.employee, "uml.slot.set", json!({ "object": job, "feature": w.employee, "values": [w.jim] })),
        (&knows, &knows_end, "uml.link.reconnect", json!({ "link": knows, "end": 0, "object": w.jim })),
    ] {
        let mut s = reopened(&start, |st| doubled(st, obj(st, l), obj(st, end), obj(st, &w.jim)));
        let e = refusal(&mut s, cmd, p);
        let Some(Reason::SlotRefused { why: SlotRule::EndShape(mend), .. }) = e.reason else { panic!("{cmd} at {l}: {e:?}") };
        given.push(mend);
    }
    assert_eq!(given, [EndMend::Clear, EndMend::Clear, EndMend::Redraw]);
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let manual = std::fs::read_to_string(format!("{root}/docs/manual/07-agents.md")).unwrap();
    let shape = manual.split("- `link.end.shape`").nth(1).unwrap().split("- `link.end.line`").next().unwrap();
    let readme = std::fs::read_to_string(format!("{root}/crates/uml/README.md")).unwrap();
    let help = archforge_uml::object_findings::specs()[0].params;
    for mend in [EndMend::Clear, EndMend::Redraw] {
        assert!(shape.contains(&format!("`{mend:?}`")), "the manual's link.end.shape names {mend:?}: {shape}");
        assert!(help.contains(&format!("{mend:?} at a")), "uml.object.findings' help names {mend:?}");
        assert!(readme.contains(&format!("EndShape(EndMend::{mend:?})")), "the README names {mend:?}");
    }
    assert!(!shape.contains("refuse to act on such an end"), "the manual says the commands set such an end whole");
    assert!(!help.contains("refuse to act on but to set whole"), "the help says the commands set such an end whole");
}

/// Every line on the diagram `d`, a note's link among them: its id, the ids of the two things it joins
/// and where its bends are.
fn drawing(s: &S, d: &str) -> Vec<(String, String, String, Vec<String>)> {
    use archforge_diagram::{diagram, edge, point};
    let st = s.doc();
    let lines = st.list(obj(st, d), diagram::EDGE).unwrap().into_iter().filter_map(|e| e.as_ref());
    let joins = |e: Obj, side| st.get(e, side).unwrap().as_ref().map(|o| id_of(st, o)).unwrap_or_default();
    let bends = |e: Obj| {
        let at = st.list(e, edge::WAYPOINT).unwrap().into_iter().filter_map(|w| w.as_ref());
        at.map(|w| format!("{:?} {:?}", st.get(w, point::X).unwrap(), st.get(w, point::Y).unwrap())).collect()
    };
    lines.map(|e| (id_of(st, e), joins(e, edge::SOURCE), joins(e, edge::TARGET), bends(e))).collect()
}

/// The work model with a link object, job, and a plain link, knows, both don to acme, each drawn from
/// don's card to acme's with a bend and a note linked to its line; jim's card beside them: the
/// session, the model, the diagram, its cards (don's, acme's, jim's), the two links, their lines and
/// knows's two ends.
type Drawn = (S, Work, String, Vec<String>, [String; 2], [String; 2], [String; 2]);

fn drawn_with_bends_and_a_note() -> Drawn {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let knows = run(&mut start, "uml.link.add", json!({ "association": w.knows, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme, &w.jim]);
    let (job_line, _) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let knows_line = run(&mut start, "diagram.connect", json!({ "diagram": d, "element": knows, "source": nodes[0], "target": nodes[1] }));
    let note = run(&mut start, "diagram.note", json!({ "diagram": d, "text": "Ask about jobs", "x": 0, "y": 900 }));
    for line in [&job_line, &knows_line] {
        start.execute("diagram.route", &json!({ "edge": line, "points": [{ "x": 300, "y": 900 }] })).unwrap();
        run(&mut start, "diagram.link-note", json!({ "diagram": d, "note": note, "target": line }));
    }
    let ends: Vec<String> = nary::ends(start.doc(), obj(start.doc(), &w.knows)).into_iter().map(|e| id_of(start.doc(), e)).collect();
    (start, w, d, nodes, [job, knows], [job_line, knows_line], [ends[0].clone(), ends[1].clone()])
}

/// A drawn binary link whose other end a file left of another shape, a link object or a plain link,
/// takes its end set to another object, by uml.link.reconnect and a link object's uml.slot.set, in one
/// step: as its one line could join nothing, every drawing of it stays as it was, its bend and the
/// note linked to it, and the line is `link.end.line` at that end; setting the other end then moves
/// the line onto both ends' cards, and nothing is found (AR-946).
#[test]
fn an_end_set_beside_an_end_of_another_shape_keeps_the_drawing_until_that_end_is_set() {
    let (start, w, d, nodes, [job, knows], [job_line, knows_line], knows_ends) = drawn_with_bends_and_a_note();
    for (shape, make) in misshapen() {
        for (l, [this, other], line) in [(&job, [&w.employee, &w.employer], &job_line), (&knows, [&knows_ends[0], &knows_ends[1]], &knows_line)] {
            let mut sets = vec![("uml.link.reconnect", json!({ "link": l, "end": 0, "object": w.jim }))];
            if l == &job {
                sets.push(("uml.slot.set", json!({ "object": l, "feature": this, "values": [w.jim] })));
            }
            for (cmd, p) in sets {
                let mut s = reopened(&start, |st| make(st, obj(st, l), obj(st, other), obj(st, &w.acme)));
                let said = format!("{shape:?} at the other end of {l}: {cmd}");
                let before = drawing(&s, &d);
                one_step(&mut s, cmd, p);
                assert_eq!(links::end_object(s.doc(), obj(s.doc(), l), obj(s.doc(), this)), Ok(obj(s.doc(), &w.jim)), "{said}: set");
                assert_eq!(drawing(&s, &d), before, "{said}: every line, bend and note link as it was");
                let at_this = vec![l.clone(), this.clone(), line.clone(), nodes[0].clone(), w.jim.clone(), w.don.clone()];
                assert!(found(&mut s, "link.end.line").contains(&at_this), "{said}: its line found at don's card");
                // Several slots are taken away, or the link drawn again, as link.end.shape says.
                if let links::EndShape::Slots(_) = shape {
                    continue;
                }
                one_step(&mut s, "uml.link.reconnect", json!({ "link": l, "end": 1, "object": w.acme }));
                assert_eq!(edges(&s, l), [[w.jim.clone(), w.acme.clone()]], "{said}: its line onto jim's card and acme's");
                let linked = drawing(&s, &d).into_iter().filter(|(_, _, target, _)| target == line).count();
                assert_eq!(linked, 1, "{said}: the note linked to it still");
                assert_eq!((found(&mut s, "link.end.line"), found(&mut s, "link.end.shape")), (vec![], vec![]), "{said}: nothing found");
            }
        }
    }
}

/// A link object drawn as its line on one diagram and as its card alone on another, Lone, its first
/// end left by a file without a slot and its second empty: its first end set, by uml.link.reconnect
/// or uml.slot.set, keeps every line as it was, as its line can join nothing yet, and grows its card
/// on Lone, sized while it listed no first end, for the row that end lists now (AR-946).
#[test]
fn an_end_set_beside_an_end_of_another_shape_grows_a_card_for_the_row_it_lists() {
    use links::EndShape::{NoSlot, Values};
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme]);
    let shaped = |shape| misshapen().into_iter().find(|(s, _)| *s == shape).unwrap().1;
    run(&mut start, "diagram.connect", json!({ "diagram": d, "element": job, "source": nodes[0], "target": nodes[1] }));
    let misshapen = |st: &mut Store| {
        shaped(NoSlot)(st, obj(st, &job), obj(st, &w.employee), obj(st, &w.acme));
        shaped(Values(0))(st, obj(st, &job), obj(st, &w.employer), obj(st, &w.acme));
    };
    for (cmd, p) in [
        ("uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.jim })),
        ("uml.slot.set", json!({ "object": job, "feature": "employee", "values": [w.jim] })),
    ] {
        let mut s = reopened(&start, misshapen);
        let lone = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.work, "name": "Lone" }));
        let card = run(&mut s, "diagram.place", json!({ "diagram": lone, "element": job, "x": 0, "y": 0 }));
        assert!(rows(&s, &job, &lone).iter().all(|r| !r.starts_with("employee")), "{cmd}: no first end listed");
        let (sized, _) = card_heights(&s, &job, &card, &lone);
        let before = drawing(&s, &d);
        one_step(&mut s, cmd, p);
        assert_eq!(drawing(&s, &d), before, "{cmd}: every line as it was");
        assert!(rows(&s, &job, &lone).contains(&"employee = jim".to_string()), "{cmd}: the first end listed");
        let st = s.doc();
        let asks = f64::from(figures::card(st, obj(st, &job), obj(st, &lone)).unwrap().height());
        assert!(asks > sized, "{cmd}: a row more than the {sized} it was sized for");
        assert_eq!(card_heights(&s, &job, &card, &lone), (asks, asks), "{cmd}: grown to the row it lists");
    }
}

/// A drawn binary link both of whose ends a file left of another shape, two empty slots among them,
/// takes one end set, then the other, each in one step, onto the objects whose cards its line joins
/// already: its drawing stays through both, its bend and the note linked to it, and nothing is found
/// after (AR-946).
#[test]
fn a_link_with_both_ends_of_another_shape_keeps_its_drawing_as_each_end_is_set() {
    let (start, w, d, _, [job, knows], _, knows_ends) = drawn_with_bends_and_a_note();
    let settable: Vec<_> = misshapen().into_iter().filter(|(shape, _)| !matches!(shape, links::EndShape::Slots(_))).collect();
    for (first, make_first) in &settable {
        for (second, make_second) in &settable {
            for (l, ends) in [(&job, [&w.employee, &w.employer]), (&knows, [&knows_ends[0], &knows_ends[1]])] {
                let mut s = reopened(&start, |st| {
                    make_first(st, obj(st, l), obj(st, ends[0]), obj(st, &w.jim));
                    make_second(st, obj(st, l), obj(st, ends[1]), obj(st, &w.jim));
                });
                let said = format!("{first:?} and {second:?} at {l}");
                let before = drawing(&s, &d);
                for (end, object) in [(0, &w.don), (1, &w.acme)] {
                    one_step(&mut s, "uml.link.reconnect", json!({ "link": l, "end": end, "object": object }));
                    assert_eq!(drawing(&s, &d), before, "{said}: end {end} set, every line, bend and note link as it was");
                }
                assert_eq!((found(&mut s, "link.end.line"), found(&mut s, "link.end.shape")), (vec![], vec![]), "{said}: nothing found");
            }
        }
    }
}

/// A link object's end whose one value names a plain link, as a file may give it, names no object: it
/// is `link.end.shape`, not an object of another type at the end, and the link reads no object there
/// (AR-946).
#[test]
fn a_links_end_naming_a_plain_link_names_no_object() {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let knows = run(&mut start, "uml.link.add", json!({ "association": w.knows, "ends": [w.don, w.acme], "package": w.work }));
    let mut s = reopened(&start, |st| {
        let (l, end) = (obj(st, &job), obj(st, &w.employee));
        let held = objects::slots(st, l).into_iter().find(|x| st.get(*x, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(end)).unwrap();
        let value = st.list(held, slot::VALUE).unwrap()[0].as_ref().unwrap();
        st.set(value, instance_value::INSTANCE, Value::Ref(obj(st, &knows))).unwrap();
    });
    let at = links::end_object(s.doc(), obj(s.doc(), &job), obj(s.doc(), &w.employee));
    assert_eq!(at, Err(links::EndShape::NoObject));
    assert_eq!(found(&mut s, "link.end.shape"), [[job.clone(), w.employee.clone()]]);
    assert_eq!(found(&mut s, "link.end.type"), Vec::<Vec<String>>::new(), "no object of another type");
    let (l, employee) = (obj(s.doc(), &job), obj(s.doc(), &w.employee));
    assert_eq!(links::link_ends(s.doc(), l).into_iter().find(|(end, _)| *end == employee), Some((employee, None)), "no object at employee");
}

/// A binary link's line is paired with its ends by side, its first end at the source and its second
/// at the target, whatever the first holds: with the first end left without a value by a file, the
/// line at the second end's object is no stale line (AR-946).
#[test]
fn a_links_line_keeps_its_second_end_at_the_target_whatever_the_first_holds() {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme]);
    draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let mut s = reopened(&start, |st| {
        let (l, end) = (obj(st, &job), obj(st, &w.employee));
        let held = objects::slots(st, l).into_iter().find(|x| st.get(*x, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(end)).unwrap();
        for v in st.list(held, slot::VALUE).unwrap() {
            st.destroy(v.as_ref().unwrap()).unwrap();
        }
    });
    assert_eq!(links::stale_lines(s.doc(), obj(s.doc(), &job)), []);
    assert_eq!(found(&mut s, "link.end.line"), Vec::<Vec<String>>::new());
    assert_eq!(found(&mut s, "link.end.shape"), [[job.clone(), w.employee.clone()]]);
}

/// Setting a link's end to the object it names already, with that end's line at another card on one
/// diagram, moves that end of that line alone: a line elsewhere at the other end keeps its card and its
/// bend. With the other end left without a value, so no line of the link can be drawn, it changes
/// nothing, every line kept, and setting that other end then moves both lines onto both ends' cards
/// (AR-946).
#[test]
fn setting_an_end_to_its_own_object_mends_only_that_ends_lines() {
    use archforge_diagram::edge;
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme, &w.jim]);
    let (here, _) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let (more, cards) = diagram(&mut start, &w.work, &[&w.don, &w.acme, &w.jim]);
    let (there, _) = draw(&mut start, &more, &job, &cards[0], &cards[1]);
    start.execute("diagram.route", &json!({ "edge": there, "points": [{ "x": 100, "y": 900 }] })).unwrap();
    let stale = |st: &mut Store| {
        st.set(obj(st, &here), edge::SOURCE, Value::Ref(obj(st, &nodes[2]))).unwrap();
        st.set(obj(st, &there), edge::TARGET, Value::Ref(obj(st, &cards[2]))).unwrap();
    };
    let bends = |s: &S| s.doc().list(obj(s.doc(), &there), edge::WAYPOINT).unwrap().len();
    for (cmd, p) in [
        ("uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.don })),
        ("uml.slot.set", json!({ "object": job, "feature": "employee", "values": [w.don] })),
    ] {
        let mut s = reopened(&start, stale);
        one_step(&mut s, cmd, p.clone());
        let moved = [[w.don.clone(), w.acme.clone()], [w.don.clone(), w.jim.clone()]];
        assert_eq!((edges(&s, &job), bends(&s)), (moved.to_vec(), 1), "{cmd}: the employee's line back at don, the employer's as it was");
        let mut s = reopened(&start, |st| {
            stale(st);
            let (l, end) = (obj(st, &job), obj(st, &w.employer));
            let held = objects::slots(st, l).into_iter().find(|x| st.get(*x, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(end)).unwrap();
            for v in st.list(held, slot::VALUE).unwrap() {
                st.destroy(v.as_ref().unwrap()).unwrap();
            }
        });
        let before = picture(s.doc());
        run(&mut s, cmd, p);
        assert_eq!(picture(s.doc()), before, "{cmd}: nothing changes while the employer names no object");
        one_step(&mut s, "uml.link.reconnect", json!({ "link": job, "end": 1, "object": w.acme }));
        let both = [[w.don.clone(), w.acme.clone()], [w.don.clone(), w.acme.clone()]];
        assert_eq!(edges(&s, &job), both, "{cmd}: once the employer is set, both lines at both ends' cards");
    }
}

/// A link's line at an object's card where its end is not given yet, as a merge or a file leaves it, is
/// `link.end.line` about the link, the end, the line, the card, the end again as what names no object
/// there, and the object the card shows; the same link undrawn is no finding (AR-946).
#[test]
fn a_links_line_at_an_end_not_given_yet_is_found() {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme]);
    let (line, _) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let ungiven = |st: &mut Store| {
        let (l, end) = (obj(st, &job), obj(st, &w.employee));
        let held = objects::slots(st, l).into_iter().find(|x| st.get(*x, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(end)).unwrap();
        st.destroy(held).unwrap();
    };
    let mut s = reopened(&start, ungiven);
    assert_eq!(
        found(&mut s, "link.end.line"),
        [[job.clone(), w.employee.clone(), line.clone(), nodes[0].clone(), w.employee.clone(), w.don.clone()]]
    );
    assert_eq!(found(&mut s, "link.end.shape"), Vec::<Vec<String>>::new(), "an end not given yet");
    let mut s = reopened(&start, |st| {
        ungiven(st);
        archforge_diagram::destroy_edge_with_links(st, obj(st, &line)).unwrap();
    });
    assert_eq!(found(&mut s, "link.end.line"), Vec::<Vec<String>>::new(), "undrawn");
}

/// A link's line drawn to a note at an end not given yet, as a merge may leave it, is `link.end.line`
/// about the link, the end, the line and the note, which shows nothing (AR-946).
#[test]
fn a_links_line_on_a_note_at_an_end_not_given_yet_is_found() {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme]);
    let (line, _) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let note = run(&mut start, "diagram.note", json!({ "diagram": d, "text": "Ask about jobs", "x": 600, "y": 0 }));
    let mut s = reopened(&start, |st| {
        let (l, end) = (obj(st, &job), obj(st, &w.employee));
        let held = objects::slots(st, l).into_iter().find(|x| st.get(*x, slot::DEFINING_FEATURE).unwrap().as_ref() == Some(end)).unwrap();
        st.destroy(held).unwrap();
        st.set(obj(st, &line), archforge_diagram::edge::SOURCE, Value::Ref(obj(st, &note))).unwrap();
    });
    assert_eq!(found(&mut s, "link.end.line"), [[job.clone(), w.employee.clone(), line.clone(), note.clone(), w.employee.clone()]]);
    assert_eq!(found(&mut s, "link.end.shape"), Vec::<Vec<String>>::new(), "an end not given yet");
}

/// A link a file gave no slot at all, its line drawn between two cards, is `link.end.line` at each end,
/// about the link, the end, the line, the card there and the object it shows; the same link undrawn is
/// no finding (AR-946).
#[test]
fn a_link_without_any_slot_is_found_only_where_its_line_is_drawn() {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme]);
    let (line, _) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let slotless = |st: &mut Store| {
        for s in objects::slots(st, obj(st, &job)) {
            st.destroy(s).unwrap();
        }
    };
    let mut s = reopened(&start, slotless);
    assert!(objects::slots(s.doc(), obj(s.doc(), &job)).is_empty(), "no slot at all");
    let at =
        |end: &str, card: &str, object: &str| vec![job.clone(), end.to_string(), line.clone(), card.to_string(), end.to_string(), object.to_string()];
    assert_eq!(found(&mut s, "link.end.line"), [at(&w.employee, &nodes[0], &w.don), at(&w.employer, &nodes[1], &w.acme)]);
    let mut s = reopened(&start, |st| {
        slotless(st);
        archforge_diagram::destroy_edge_with_links(st, obj(st, &line)).unwrap();
    });
    assert_eq!(found(&mut s, "link.end.line"), Vec::<Vec<String>>::new(), "undrawn");
}

/// A link object's end whose stale line is drawn to the card of the object the end holds, nested in a
/// package's card, goes to that nested card when the end is set to that object, as it ended at a
/// nested card before (AR-946).
#[test]
fn setting_an_end_to_its_own_object_mends_its_line_onto_a_nested_card() {
    use archforge_diagram::edge;
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.jim, &w.acme]);
    let holder = run(&mut start, "diagram.place", json!({ "diagram": d, "element": w.home, "x": 800, "y": 0, "width": 600, "height": 400 }));
    let don = run(&mut start, "diagram.place", json!({ "diagram": d, "element": w.don, "x": 840, "y": 60, "parent": holder }));
    let (line, _) = draw(&mut start, &d, &job, &don, &nodes[1]);
    let mut s = reopened(&start, |st| st.set(obj(st, &line), edge::SOURCE, Value::Ref(obj(st, &nodes[0]))).unwrap());
    assert_eq!(edges(&s, &job), [[w.jim.clone(), w.acme.clone()]], "a merge left it at jim");
    one_step(&mut s, "uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.don }));
    let st = s.doc();
    let source = st.get(obj(st, &line), edge::SOURCE).unwrap().as_ref().unwrap();
    assert_eq!(id_of(st, source), don, "back at don's card in the package's");
}

/// An n-ary link's leg that a merge left starting at another link's diamond, or at a note, though it
/// ends at the object its end names, is `link.end.line` about the card it starts at, the link itself as
/// what that side should show, and what the card shows; setting the end to the object it names puts the leg back on its own diamond in one step, its
/// other legs as they are (AR-946).
#[test]
fn an_nary_links_leg_at_another_links_diamond_is_found_and_mended() {
    use archforge_diagram::edge;
    let mut start = session();
    let w = work(&mut start);
    let (person, company) = (obj_classifier(&start, &w.don), obj_classifier(&start, &w.acme));
    let team = run(&mut start, "uml.association.add-nary", json!({ "classes": [person, person, company], "name": "team" }));
    let one = run(&mut start, "uml.link.add", json!({ "association": team, "ends": [w.don, w.jim, w.acme], "package": w.work }));
    let two = run(&mut start, "uml.link.add", json!({ "association": team, "ends": [w.jim, w.don, w.acme], "package": w.work }));
    let (d, cards) = diagram(&mut start, &w.work, &[&w.don, &w.jim, &w.acme]);
    let diamonds = [(&one, 100), (&two, 500)].map(|(l, x)| run(&mut start, "diagram.place", json!({ "diagram": d, "element": l, "x": x, "y": 100 })));
    let ends: Vec<String> = nary::ends(start.doc(), obj(start.doc(), &team)).into_iter().map(|e| id_of(start.doc(), e)).collect();
    let slots: Vec<String> = objects::slots(start.doc(), obj(start.doc(), &one)).into_iter().map(|o| id_of(start.doc(), o)).collect();
    let legs: Vec<String> = slots
        .iter()
        .zip(&cards)
        .map(|(slot, card)| run(&mut start, "diagram.connect", json!({ "diagram": d, "element": slot, "source": diamonds[0], "target": card })))
        .collect();
    let mut s = reopened(&start, |st| st.set(obj(st, &legs[0]), edge::SOURCE, Value::Ref(obj(st, &diamonds[1]))).unwrap());
    assert_eq!(found(&mut s, "link.end.line"), [vec![one.clone(), ends[0].clone(), legs[0].clone(), diamonds[1].clone(), one.clone(), two.clone()]]);
    let sides = |s: &S| {
        let st = s.doc();
        let at = |e: &str, side| id_of(st, st.get(obj(st, e), side).unwrap().as_ref().unwrap());
        legs.iter().map(|e| [at(e, edge::SOURCE), at(e, edge::TARGET)]).collect::<Vec<_>>()
    };
    one_step(&mut s, "uml.link.reconnect", json!({ "link": one, "end": 0, "object": w.don }));
    let own: Vec<[String; 2]> = cards.iter().map(|card| [diamonds[0].clone(), card.clone()]).collect();
    assert_eq!(sides(&s), own, "each leg from its own diamond to its object's card");
    assert_eq!(found(&mut s, "link.end.line"), Vec::<Vec<String>>::new());
    // At a note, which shows nothing, the leg is found by the note at its start and mended alike.
    let note = run(&mut start, "diagram.note", json!({ "diagram": d, "text": "Ask about teams", "x": 900, "y": 0 }));
    let mut s = reopened(&start, |st| st.set(obj(st, &legs[0]), edge::SOURCE, Value::Ref(obj(st, &note))).unwrap());
    assert_eq!(found(&mut s, "link.end.line"), [vec![one.clone(), ends[0].clone(), legs[0].clone(), note.clone(), one.clone()]]);
    one_step(&mut s, "uml.link.reconnect", json!({ "link": one, "end": 0, "object": w.don }));
    assert_eq!(sides(&s), own, "back on its own diamond from the note");
}

/// How a damaged file or a merge may leave a line of a link on its diagram ([`archforge_diagram::drawable`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineShape {
    /// Between the cards of the objects its ends name, a leg from its own diamond.
    Right,
    /// A side at nothing, as a store changed in memory may leave it; no file opens so.
    NoSource,
    NoTarget,
    /// A side at a card of another diagram, which a file may give.
    SourceElsewhere,
    TargetElsewhere,
    /// A side at another line, which a file may give.
    SourceAtLine,
    TargetAtLine,
    SourceAtNote,
    TargetAtNote,
    /// Both sides at jim's card, which no end names at either side.
    BothAtJim,
    /// A leg's start at another link's diamond.
    SourceAtAnotherDiamond,
}

/// The table's model: job, a link object, and knows, a plain link, both don to acme, and one, a
/// link of three ends (don, jim, acme), whose diamond and two's stand on one diagram with the cards
/// of don, acme and jim; job's line, knows's and one's first leg each with a bend and a note linked;
/// a second note for a side left at a note; jim's card on another diagram.
struct Table {
    start: S,
    w: Work,
    d: String,
    /// The cards of don, acme and jim.
    cards: [String; 3],
    away: String,
    /// One's other two legs.
    legs: [String; 2],
    notes: [String; 2],
    diamonds: [String; 2],
    job: String,
    knows: String,
    one: String,
    lines: [String; 3],
    knows_ends: [String; 2],
    one_ends: [String; 3],
}

fn table() -> Table {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let knows = run(&mut start, "uml.link.add", json!({ "association": w.knows, "ends": [w.don, w.acme], "package": w.work }));
    let (person, company) = (obj_classifier(&start, &w.don), obj_classifier(&start, &w.acme));
    let team = run(&mut start, "uml.association.add-nary", json!({ "classes": [person, person, company], "name": "team" }));
    let one = run(&mut start, "uml.link.add", json!({ "association": team, "ends": [w.don, w.jim, w.acme], "package": w.work }));
    let two = run(&mut start, "uml.link.add", json!({ "association": team, "ends": [w.jim, w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme, &w.jim]);
    let (job_line, _) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let knows_line = run(&mut start, "diagram.connect", json!({ "diagram": d, "element": knows, "source": nodes[0], "target": nodes[1] }));
    let diamonds = [(&one, 100), (&two, 500)].map(|(l, x)| run(&mut start, "diagram.place", json!({ "diagram": d, "element": l, "x": x, "y": 900 })));
    let slots: Vec<String> = objects::slots(start.doc(), obj(start.doc(), &one)).into_iter().map(|o| id_of(start.doc(), o)).collect();
    let legs: Vec<String> = slots
        .iter()
        .zip([&nodes[0], &nodes[2], &nodes[1]])
        .map(|(slot, card)| run(&mut start, "diagram.connect", json!({ "diagram": d, "element": slot, "source": diamonds[0], "target": card })))
        .collect();
    let notes = [("Ask about it", 0), ("Elsewhere", 900)]
        .map(|(text, x)| run(&mut start, "diagram.note", json!({ "diagram": d, "text": text, "x": x, "y": 1200 })));
    let lines = [job_line, knows_line, legs[0].clone()];
    for line in &lines {
        start.execute("diagram.route", &json!({ "edge": line, "points": [{ "x": 300, "y": 700 }] })).unwrap();
        run(&mut start, "diagram.link-note", json!({ "diagram": d, "note": notes[0], "target": line }));
    }
    let ends = |s: &S, a: &str| -> Vec<String> { nary::ends(s.doc(), obj(s.doc(), a)).into_iter().map(|e| id_of(s.doc(), e)).collect() };
    let (k, o) = (ends(&start, &w.knows), ends(&start, &team));
    let cards = [nodes[0].clone(), nodes[1].clone(), nodes[2].clone()];
    let (_, away) = diagram(&mut start, &w.work, &[&w.jim]);
    Table {
        away: away[0].clone(),
        legs: [legs[1].clone(), legs[2].clone()],
        knows_ends: [k[0].clone(), k[1].clone()],
        one_ends: [o[0].clone(), o[1].clone(), o[2].clone()],
        start,
        w,
        d,
        cards,
        notes,
        diamonds,
        job,
        knows,
        one,
        lines,
    }
}

/// Runs `cmd` as [`one_step`] does where it changes the model, and checks it changed nothing else.
fn step(s: &mut S, cmd: &str, p: Json) {
    let before = picture(s.doc());
    run(s, cmd, p);
    let after = picture(s.doc());
    if after != before {
        s.undo().unwrap();
        assert_eq!(picture(s.doc()), before, "undo of {cmd}");
        s.redo().unwrap();
        assert_eq!(picture(s.doc()), after, "redo of {cmd}");
    }
}

/// Every way a damaged file or a merge may leave a link's line (none at its source or its target, at
/// a note at either, both at a card no end names, a leg's start at another link's diamond) crossed with
/// every shape it may leave either end in, at a link object, a plain link and a link of three ends:
/// the link object's card leaves an end's row to its line only where the line is drawn between two
/// cards and shows that end's object there, and is drawn taller by the rows it lists past that;
/// `link.end.line` finds each side at a card of another object, at any card where the end has no slot,
/// and at no card whatever the end holds, a leg's start at another card than its own diamond whatever
/// its slot holds, and `link.end.shape` each end of another shape; and setting
/// either end to its object, one step, or refused as several slots, keeps every line and note link of
/// the diagram, the bends of each whose cards stay (AR-946).
#[test]
fn every_line_shape_with_every_end_shape_shows_finds_and_keeps_its_drawing() {
    use archforge_diagram::edge;
    use links::EndShape;
    let t = table();
    let w = &t.w;
    let shapes = misshapen();
    let shows = |card: &str| -> Option<String> {
        let at = [(&t.cards[0], &w.don), (&t.cards[1], &w.acme), (&t.cards[2], &w.jim), (&t.diamonds[0], &t.one)];
        at.iter().find(|(c, _)| **c == card).map(|(_, o)| (*o).clone()).or_else(|| (card == t.diamonds[1]).then(|| "two".to_string()))
    };
    for (link, line, ends, objects, nary) in [
        (&t.job, &t.lines[0], vec![w.employee.clone(), w.employer.clone()], vec![w.don.clone(), w.acme.clone()], false),
        (&t.knows, &t.lines[1], t.knows_ends.to_vec(), vec![w.don.clone(), w.acme.clone()], false),
        (&t.one, &t.lines[2], t.one_ends.to_vec(), vec![w.don.clone(), w.jim.clone(), w.acme.clone()], true),
    ] {
        use LineShape::*;
        let mut drawn =
            vec![Right, NoSource, NoTarget, SourceElsewhere, TargetElsewhere, SourceAtLine, TargetAtLine, SourceAtNote, TargetAtNote, BothAtJim];
        if nary {
            drawn.push(SourceAtAnotherDiamond);
        }
        // Where the line's sides are, a leg's source at its own diamond and its target at don's card;
        // a line of another link for a side left at a line.
        let (source, target) = if nary { (&t.diamonds[0], &t.cards[0]) } else { (&t.cards[0], &t.cards[1]) };
        let other_line = if nary { &t.lines[1] } else { &t.legs[1] };
        let here: Vec<&String> = t.cards.iter().chain(&t.notes).chain(&t.diamonds).collect();
        for shape in drawn {
            let raw_source = match shape {
                NoSource => None,
                SourceElsewhere => Some(t.away.clone()),
                SourceAtLine => Some(other_line.clone()),
                SourceAtNote => Some(t.notes[1].clone()),
                BothAtJim => Some(t.cards[2].clone()),
                SourceAtAnotherDiamond => Some(t.diamonds[1].clone()),
                _ => Some(source.clone()),
            };
            let raw_target = match shape {
                NoTarget => None,
                TargetElsewhere => Some(t.away.clone()),
                TargetAtLine => Some(other_line.clone()),
                TargetAtNote => Some(t.notes[1].clone()),
                BothAtJim => Some(t.cards[2].clone()),
                _ => Some(target.clone()),
            };
            // The card of the diagram at each side, none where the side is at no card of it.
            let (at_source, at_target) = [&raw_source, &raw_target].map(|raw| raw.clone().filter(|r| here.contains(&r))).into();
            let place = |st: &mut Store| {
                for (side, at) in [(edge::SOURCE, &raw_source), (edge::TARGET, &raw_target)] {
                    st.set(obj(st, line), side, at.as_ref().map_or(Value::Null, |c| Value::Ref(obj(st, c)))).unwrap();
                }
            };
            let mut cases: Vec<Option<(usize, usize)>> = vec![None];
            cases.extend((0..2).flat_map(|end| (0..shapes.len()).map(move |i| Some((end, i)))));
            for case in cases {
                let shape_of = |end: usize| case.filter(|(at, _)| *at == end).map(|(_, i)| shapes[i].0);
                let said = format!("{link} drawn {shape:?}, end shapes {:?}", (shape_of(0), shape_of(1)));
                let shaped = |st: &mut Store| {
                    place(st);
                    if let Some((end, i)) = case {
                        let l = obj(st, link);
                        shapes[i].1(st, l, obj(st, &ends[end]), obj(st, &w.jim));
                    }
                };
                let mut s = reopened(&t.start, shaped);
                // What the findings report.
                let mut expected: Vec<(String, String, String)> = Vec::new();
                let mut judge = |end: usize, card: &Option<String>, wants: Option<&String>, should: String| {
                    let elsewhere = match (card, wants) {
                        (None, _) => true,
                        (Some(c), Some(object)) => shows(c).as_ref() != Some(object),
                        (Some(_), None) => shape_of(end) == Some(EndShape::NoSlot),
                    };
                    if elsewhere {
                        expected.push((ends[end].clone(), card.clone().unwrap_or_else(|| line.clone()), should));
                    }
                };
                if !nary {
                    for (end, card) in [(0, &at_source), (1, &at_target)] {
                        let held = shape_of(end).is_none();
                        let should = if held { objects[end].clone() } else { ends[end].clone() };
                        judge(end, card, held.then_some(&objects[end]), should);
                    }
                } else if shape_of(0) != Some(EndShape::NoSlot) {
                    // A leg is its end's slot's whatever the slot holds, judged at its start whatever
                    // that is, and at its card by the object its end names; an end without a slot has none.
                    let held = shape_of(0).is_none();
                    judge(0, &at_source, Some(link), link.clone());
                    judge(0, &at_target, held.then_some(&objects[0]), if held { objects[0].clone() } else { ends[0].clone() });
                }
                expected.sort();
                let mut got: Vec<(String, String, String)> = found(&mut s, "link.end.line")
                    .into_iter()
                    .filter(|f| f[0] == *link)
                    .map(|f| (f[1].clone(), f[3].clone(), f[4].clone()))
                    .collect();
                got.sort();
                assert_eq!(got, expected, "{said}: link.end.line");
                let misshapen: Vec<Vec<String>> = case
                    .filter(|(_, i)| shapes[*i].0 != EndShape::NoSlot)
                    .map(|(end, _)| vec![link.clone(), ends[end].clone()])
                    .into_iter()
                    .collect();
                let shaped_found: Vec<Vec<String>> = found(&mut s, "link.end.shape").into_iter().filter(|f| f[0] == *link).collect();
                assert_eq!(shaped_found, misshapen, "{said}: link.end.shape");
                // What the card shows: an end's row is left to the line only where the line is drawn
                // between two cards and shows that end's object at its side.
                if link == &t.job {
                    let between = at_source.is_some() && at_target.is_some();
                    let on_line = |end: usize, card: &Option<String>| {
                        between && shape_of(end).is_none() && card.as_ref().and_then(|c| shows(c)).as_ref() == Some(&objects[end])
                    };
                    let listed: Vec<bool> = [(0, &at_source), (1, &at_target)]
                        .into_iter()
                        .map(|(end, card)| shape_of(end) != Some(EndShape::NoSlot) && !on_line(end, card))
                        .collect();
                    let rows = rows(&s, link, &t.d);
                    let said_rows: Vec<bool> = ["employee", "employer"].iter().map(|role| rows.iter().any(|r| r.starts_with(role))).collect();
                    assert_eq!(said_rows, listed, "{said}: the card's end rows {rows:?}");
                    let back = figures::rows_given_back(s.doc(), obj(s.doc(), link), obj(s.doc(), &t.d));
                    assert_eq!(back > 0.0, listed.contains(&true), "{said}: drawn {back} taller for the rows it lists");
                }
                // Setting either end to its object keeps every drawing it can keep.
                for end in 0..2 {
                    let mut s = reopened(&t.start, shaped);
                    let p = json!({ "link": link, "end": end, "object": objects[end] });
                    if let Some(EndShape::Slots(_)) = shape_of(end) {
                        refusal(&mut s, "uml.link.reconnect", p);
                        continue;
                    }
                    let before = drawing(&s, &t.d);
                    step(&mut s, "uml.link.reconnect", p);
                    let after = drawing(&s, &t.d);
                    for (id, from, to, bends) in &before {
                        let kept = after.iter().find(|(e, ..)| e == id);
                        let Some((_, now_from, now_to, now_bends)) = kept else { panic!("{said}: end {end} set lost the line {id}") };
                        if (now_from, now_to) == (from, to) {
                            assert_eq!(now_bends, bends, "{said}: end {end} set kept {id}'s cards and its bends");
                        }
                    }
                }
            }
        }
    }
}

/// Setting a link's end to another object moves its line onto that object's card and, at its other
/// side, onto a card of the object there, nested in a package's card or not; where the diagram shows
/// no card of that other object, as after a merge that moved the other end, the line keeps that side
/// where it is, found as `link.end.line`, and is not taken away (AR-946).
#[test]
fn setting_an_end_keeps_its_line_at_the_other_ends_card_nested_or_not_on_the_diagram() {
    use archforge_diagram::edge;
    let mut start = session();
    let w = work(&mut start);
    let company = obj_classifier(&start, &w.acme);
    let globex = run(&mut start, "uml.object.add", json!({ "package": w.work, "name": "globex", "classifiers": [company] }));
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.jim]);
    let holder = run(&mut start, "diagram.place", json!({ "diagram": d, "element": w.home, "x": 800, "y": 0, "width": 600, "height": 400 }));
    let acme = run(&mut start, "diagram.place", json!({ "diagram": d, "element": w.acme, "x": 840, "y": 60, "parent": holder }));
    let (line, _) = draw(&mut start, &d, &job, &nodes[0], &acme);
    let sides = |s: &S| {
        let st = s.doc();
        let at = |side| id_of(st, st.get(obj(st, &line), side).unwrap().as_ref().unwrap());
        [at(edge::SOURCE), at(edge::TARGET)]
    };
    let mut s = reopened(&start, |_| {});
    one_step(&mut s, "uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.jim }));
    assert_eq!(sides(&s), [nodes[1].clone(), acme.clone()], "onto jim's card, still at acme's in the package's");
    let mut s = reopened(&start, |st| {
        let held = links::end_held(st, obj(st, &job), obj(st, &w.employer)).unwrap();
        st.set(held.value, instance_value::INSTANCE, Value::Ref(obj(st, &globex))).unwrap();
    });
    one_step(&mut s, "uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.jim }));
    assert_eq!(sides(&s), [nodes[1].clone(), acme.clone()], "onto jim's card, kept at acme's, as globex has none here");
    let at_acme = vec![job.clone(), w.employer.clone(), line.clone(), acme.clone(), globex.clone(), w.acme.clone()];
    assert_eq!(found(&mut s, "link.end.line"), [at_acme], "found at acme's card");
}

/// A link's line a merge left at jim's card at an end that names don, on a diagram that shows no card
/// of don, stays as it is when the end is set to don, which it cannot show there: still found, never
/// taken away (AR-946).
#[test]
fn setting_an_end_to_its_own_object_keeps_a_line_it_cannot_mend() {
    use archforge_diagram::edge;
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme, &w.jim]);
    let (line, _) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let mut s = reopened(&start, |st| {
        st.set(obj(st, &line), edge::SOURCE, Value::Ref(obj(st, &nodes[2]))).unwrap();
        archforge_core::destroy_with_links(st, obj(st, &nodes[0])).unwrap();
    });
    let before = drawing(&s, &d);
    step(&mut s, "uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.don }));
    assert_eq!(drawing(&s, &d), before, "the line stays at jim's card");
    let at_jim = vec![job.clone(), w.employee.clone(), line.clone(), nodes[2].clone(), w.don.clone(), w.jim.clone()];
    assert_eq!(found(&mut s, "link.end.line"), [at_jim]);
}

/// A link object's card sized while its line said both ends, whose line a merge left at jim's card at
/// an end that names don, on a diagram that shows no card of don: setting the end to don, by
/// uml.link.reconnect or uml.slot.set, moves no side of the line, so it changes nothing, the card's
/// size among it, and leaves no undo step (AR-946).
#[test]
fn setting_an_end_to_its_own_object_that_moves_no_line_leaves_the_card_as_it_is() {
    use archforge_diagram::edge;
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme, &w.jim]);
    let (line, card) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let start = reopened(&start, |st| {
        st.set(obj(st, &line), edge::SOURCE, Value::Ref(obj(st, &nodes[2]))).unwrap();
        archforge_core::destroy_with_links(st, obj(st, &nodes[0])).unwrap();
    });
    let size = |s: &S| {
        let r = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &card));
        (r.width, r.height)
    };
    let (st, l, at) = (start.doc(), obj(start.doc(), &job), obj(start.doc(), &d));
    assert!(f64::from(figures::card(st, l, at).unwrap().height()) > size(&start).1, "the card lists the end its line gives back");
    for (cmd, p) in [
        ("uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.don })),
        ("uml.slot.set", json!({ "object": job, "feature": "employee", "values": [w.don] })),
    ] {
        let mut s = reopened(&start, |_| {});
        let (before, sized) = (picture(s.doc()), size(&s));
        run(&mut s, cmd, p);
        assert_eq!(size(&s), sized, "{cmd}: the card keeps its size");
        assert_eq!(picture(s.doc()), before, "{cmd}: nothing changes");
        assert_eq!(s.undo_label(), None, "{cmd}: no undo step");
    }
}

/// A leg of a link of three ends whose slot a merge emptied, or gave a second value, is still its
/// link's leg, by what the slot is alone: drawn as a leg, selected as its link, moved by its own
/// handle and not a line's; no new leg is drawn for that slot, as it names no one object; and
/// uml.link.reconnect sets the end, the same leg moving onto the object's card, in one step (AR-946).
#[test]
fn an_nary_links_leg_whose_slot_holds_other_than_one_object_stays_its_leg_and_follows_its_end() {
    use archforge_diagram::edge;
    let mut start = session();
    let w = work(&mut start);
    let (person, company) = (obj_classifier(&start, &w.don), obj_classifier(&start, &w.acme));
    let team = run(&mut start, "uml.association.add-nary", json!({ "classes": [person, person, company], "name": "team" }));
    let one = run(&mut start, "uml.link.add", json!({ "association": team, "ends": [w.don, w.jim, w.acme], "package": w.work }));
    let (d, cards) = diagram(&mut start, &w.work, &[&w.don, &w.jim, &w.acme]);
    let diamond = run(&mut start, "diagram.place", json!({ "diagram": d, "element": one, "x": 100, "y": 100 }));
    let slots: Vec<String> = links::end_slots(start.doc(), obj(start.doc(), &one)).into_iter().map(|s| id_of(start.doc(), s.unwrap())).collect();
    let legs: Vec<String> = slots
        .iter()
        .zip(&cards)
        .map(|(slot, card)| run(&mut start, "diagram.connect", json!({ "diagram": d, "element": slot, "source": diamond, "target": card })))
        .collect();
    let witness = id_of(start.doc(), nary::ends(start.doc(), obj(start.doc(), &team))[1]);
    let emptied = |st: &mut Store| {
        for v in st.list(obj(st, &slots[1]), slot::VALUE).unwrap() {
            st.destroy(v.as_ref().unwrap()).unwrap();
        }
    };
    let doubled = |st: &mut Store| {
        let v = values::make(st, &Given::Instance(obj(st, &w.acme)), None).unwrap();
        st.push(obj(st, &slots[1]), slot::VALUE, Value::Ref(v)).unwrap();
    };
    for (shape, edit) in [(links::EndShape::Values(0), &emptied as &dyn Fn(&mut Store)), (links::EndShape::Values(2), &doubled)] {
        let mut s = reopened(&start, edit);
        let (st, slot) = (s.doc(), obj(s.doc(), &slots[1]));
        assert_eq!(links::end_object(st, obj(st, &one), obj(st, &witness)), Err(shape));
        let leg = links::leg_of(st, slot).unwrap_or_else(|| panic!("{shape:?}: still a leg"));
        assert_eq!((id_of(st, leg.link), id_of(st, leg.end)), (one.clone(), witness.clone()), "{shape:?}");
        assert_eq!(id_of(st, UmlNotation.selects_as(st, slot)), one, "{shape:?}: selects its link");
        assert!(UmlNotation.line(st, slot).is_some() && !UmlNotation.line_handles(st, slot), "{shape:?}: drawn as a leg, its own handle");
        assert_eq!(links::line_ends(st, slot), None, "{shape:?}: no new leg drawn for it");
        refusal(&mut s, "diagram.connect", json!({ "diagram": d, "element": slots[1], "source": diamond, "target": cards[1] }));
        assert_eq!(found(&mut s, "link.end.line"), Vec::<Vec<String>>::new(), "{shape:?}: its leg is the shape's finding");
        one_step(&mut s, "uml.link.reconnect", json!({ "link": one, "end": 1, "object": w.don }));
        let st = s.doc();
        let target = st.get(obj(st, &legs[1]), edge::TARGET).unwrap().as_ref().map(|c| id_of(st, c));
        assert_eq!(target, Some(cards[0].clone()), "{shape:?}: the same leg at don's card");
        assert_eq!(links::end_object(st, obj(st, &one), obj(st, &witness)).map(|o| id_of(st, o)), Ok(w.don.clone()), "{shape:?}");
    }
}

/// A line of `element` on the diagram `d` from the node `source` to `target`, made in the store as a
/// file or a merge may hold one beside another of the same element on one diagram, which no command
/// draws.
fn edge_in(st: &mut Store, d: Obj, element: Obj, source: Obj, target: Obj) -> Obj {
    use archforge_diagram::edge;
    let e = st.create(archforge_diagram::EDGE).unwrap();
    for (prop, at) in [(edge::ELEMENT, element), (edge::SOURCE, source), (edge::TARGET, target)] {
        st.set(e, prop, Value::Ref(at)).unwrap();
    }
    st.push(d, archforge_diagram::diagram::EDGE, Value::Ref(e)).unwrap();
    e
}

/// A node of `element` on the diagram `d` at `(x, y)`, `width` by `height`, made in the store as a file
/// or a merge may hold a second beside another of the same element on one diagram.
fn node_in(st: &mut Store, d: Obj, element: Obj, (x, y, width, height): (f64, f64, f64, f64)) -> Obj {
    use archforge_diagram::node;
    let n = st.create(archforge_diagram::NODE).unwrap();
    st.set(n, node::ELEMENT, Value::Ref(element)).unwrap();
    for (prop, v) in [(node::X, x), (node::Y, y), (node::WIDTH, width), (node::HEIGHT, height)] {
        st.set(n, prop, Value::Real(v)).unwrap();
    }
    st.push(d, archforge_diagram::diagram::NODE, Value::Ref(n)).unwrap();
    n
}

/// The height the card of a link object `element` is stored at on `d`, and the height it is drawn at.
fn card_heights(s: &S, element: &str, card: &str, d: &str) -> (f64, f64) {
    let st = s.doc();
    let stored = archforge_diagram::grid::bounds_of(st, obj(st, card)).height;
    let back = f64::from(figures::rows_given_back(st, obj(st, element), obj(st, d)));
    (stored, figures::card(st, obj(st, element), obj(st, d)).unwrap().drawn_height(stored, back, 1.0))
}

/// A link object drawn once or twice on one diagram, every line of it left by a merge at jim's card at
/// an end that names don, so that its card is drawn taller by that end's row: its node holds its own
/// height alone, never the row its lines give back, whatever edits its card: a line of two taken
/// away, which leaves the other giving the row back, and a value set, which grows it by that value's
/// row alone; once the end is mended, by uml.link.reconnect or uml.slot.set, the card is drawn at its
/// node's height again, and that is the height its rows ask. diagram.get reads its own height, and its
/// rows as fitting, as the canvas draws them (AR-946).
#[test]
fn a_link_objects_card_is_back_at_its_own_height_once_its_lines_are_mended() {
    use archforge_diagram::edge;
    for twice in [false, true] {
        let mut start = session();
        let w = work(&mut start);
        let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
        let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme, &w.jim]);
        let (line, card) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
        let merged = |st: &mut Store| {
            st.set(obj(st, &line), edge::SOURCE, Value::Ref(obj(st, &nodes[2]))).unwrap();
            if twice {
                edge_in(st, obj(st, &d), obj(st, &job), obj(st, &nodes[2]), obj(st, &nodes[1]));
            }
        };
        let s = reopened(&start, merged);
        let lines: Vec<String> = archforge_diagram::views_of(s.doc(), obj(s.doc(), &job)).1.into_iter().map(|e| id_of(s.doc(), e)).collect();
        assert_eq!(lines.len(), if twice { 2 } else { 1 });
        let other = lines.iter().find(|e| **e != line).cloned();
        let (own, drawn) = card_heights(&s, &job, &card, &d);
        assert!(drawn > own, "twice {twice}: drawn {drawn} past its {own} for the row its lines give back");
        let mut read = reopened(&start, merged);
        let got = read.execute("diagram.get", &json!({ "diagram": d })).unwrap().value;
        let node = got["nodes"].as_array().unwrap().iter().find(|n| n["id"] == card.as_str()).unwrap().clone();
        assert_eq!(
            (node["height"].as_f64(), &node["rows_fit"]),
            (Some(own), &json!(true)),
            "twice {twice}: its rows fit as drawn, its own height read"
        );
        for (cmd, p) in [
            ("uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.don })),
            ("uml.slot.set", json!({ "object": job, "feature": "employee", "values": [w.don] })),
        ] {
            let mut s = reopened(&start, merged);
            if let Some(other) = &other {
                one_step(&mut s, "diagram.disconnect", json!({ "edge": other }));
                assert_eq!(card_heights(&s, &job, &card, &d), (own, drawn), "twice: the other line still gives the row back, which no node holds");
            }
            one_step(&mut s, "uml.slot.set", json!({ "object": job, "feature": "salary", "values": ["52000"] }));
            let (valued, _) = card_heights(&s, &job, &card, &d);
            assert!(valued > own, "twice {twice}: grown for the salary's row");
            one_step(&mut s, cmd, p);
            let st = s.doc();
            let asks = f64::from(figures::card(st, obj(st, &job), obj(st, &d)).unwrap().height());
            assert_eq!(card_heights(&s, &job, &card, &d), (valued, valued), "twice {twice}, {cmd}: drawn at its node's height once mended");
            assert_eq!(valued, asks, "twice {twice}, {cmd}: the height its rows ask, none of the end's row kept");
        }
    }
}

/// A link object drawn twice on one diagram, one line joining the objects its ends name and one a
/// merge left at jim's card at the end that names don, its card made shorter than its rows by hand:
/// the stale line taken away, disconnected or with jim's card unplaced, or its end mended, leaves the
/// card the size it was given, as the row that line gave back is the other line's to say and the
/// card's own rows are those it had (AR-946).
#[test]
fn a_link_objects_card_sized_by_hand_keeps_its_size_when_its_stale_line_goes_or_is_mended() {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    run(&mut start, "uml.slot.set", json!({ "object": job, "feature": "salary", "values": ["52000"] }));
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme, &w.jim]);
    let (line, card) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let size = |s: &S| {
        let r = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &card));
        (r.width, r.height)
    };
    let own = size(&start);
    run(&mut start, "diagram.resize", json!({ "node": card, "width": own.0, "height": 60 }));
    let shortened = size(&start);
    assert!(shortened.1 < own.1, "made shorter than its rows by hand");
    let merged = |st: &mut Store| {
        edge_in(st, obj(st, &d), obj(st, &job), obj(st, &nodes[2]), obj(st, &nodes[1]));
    };
    for cmd in ["diagram.disconnect", "diagram.unplace", "uml.link.reconnect"] {
        let mut s = reopened(&start, merged);
        let lines = archforge_diagram::views_of(s.doc(), obj(s.doc(), &job)).1;
        let stale = lines.into_iter().map(|e| id_of(s.doc(), e)).find(|e| *e != line).unwrap();
        let (_, drawn) = card_heights(&s, &job, &card, &d);
        assert!(drawn > shortened.1, "{cmd}: drawn {drawn} past its node for the row the stale line gives back");
        let p = match cmd {
            "diagram.disconnect" => json!({ "edge": stale }),
            "diagram.unplace" => json!({ "nodes": [nodes[2]] }),
            _ => json!({ "link": job, "end": 0, "object": w.don }),
        };
        one_step(&mut s, cmd, p);
        assert_eq!(rows(&s, &job, &d), ["salary = 52000"], "{cmd}: the line left says the end");
        assert_eq!(size(&s), shortened, "{cmd}: the card keeps the size it was given by hand");
    }
}

/// A link object's card at the most rows a card lists, each an attribute's slot, whose line a merge
/// left at jim's card at the end that names don: that end's row takes the last attribute's place on
/// the card at the same height. A value set on that attribute then widens the card for its own rows,
/// those it lists once the end is mended, the long value among them, never for the end's row
/// (AR-946).
#[test]
fn a_link_objects_card_at_its_most_rows_widens_for_its_own_rows_past_a_stale_ends_row() {
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let most = figures::MAX_CARD_ROWS;
    let names: Vec<String> = (0..most).map(|i| format!("a{i:03}")).collect();
    for name in &names {
        run(&mut start, "uml.attribute.add", json!({ "class": w.job, "name": name, "type": "String" }));
        run(&mut start, "uml.slot.set", json!({ "object": job, "feature": name, "values": ["1"] }));
    }
    let (d, nodes) = diagram(&mut start, &w.work, &[&w.don, &w.acme, &w.jim]);
    let (line, card) = draw(&mut start, &d, &job, &nodes[0], &nodes[1]);
    let last = names.last().unwrap();
    let mut s = reopened(&start, |st| st.set(obj(st, &line), archforge_diagram::edge::SOURCE, Value::Ref(obj(st, &nodes[2]))).unwrap());
    let listed = rows(&s, &job, &d);
    assert_eq!((listed.len(), listed[0].as_str()), (most, "employee = don"), "the end's row in, at the most rows");
    assert!(listed.iter().all(|r| !r.starts_with(&format!("{last} "))), "the last attribute out");
    let (st, l, at) = (s.doc(), obj(s.doc(), &job), obj(s.doc(), &d));
    assert_eq!(figures::rows_given_back(st, l, at), 0.0, "at the same height");
    one_step(&mut s, "uml.slot.set", json!({ "object": job, "feature": last, "values": ["x".repeat(40)] }));
    let width = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), &card)).width;
    one_step(&mut s, "uml.link.reconnect", json!({ "link": job, "end": 0, "object": w.don }));
    let st = s.doc();
    let mended = figures::card(st, obj(st, &job), obj(st, &d)).unwrap();
    let texts: Vec<&str> = mended.compartments.iter().flatten().map(|r| r.text.as_str()).collect();
    assert!(texts.iter().all(|t| !t.starts_with("employee")) && texts.iter().any(|t| t.starts_with(&format!("{last} "))), "mended");
    assert_eq!(width, f64::from(mended.rows_width()).ceil(), "as wide as the rows it lists once mended, the long value among them");
}

/// A link of three ends drawn twice on one diagram, a leg of each left by a merge at jim's card at an
/// end that names don: taking one diamond's leg away and mending the end leaves every card, the
/// diamonds and the objects', at the size it had, as no card lists what a leg says (AR-946).
#[test]
fn an_nary_links_legs_taken_away_and_mended_leave_every_card_its_size() {
    use archforge_diagram::edge;
    let mut start = session();
    let w = work(&mut start);
    let (person, company) = (obj_classifier(&start, &w.don), obj_classifier(&start, &w.acme));
    let team = run(&mut start, "uml.association.add-nary", json!({ "classes": [person, person, company], "name": "team" }));
    let one = run(&mut start, "uml.link.add", json!({ "association": team, "ends": [w.jim, w.don, w.acme], "package": w.work }));
    let (d, cards) = diagram(&mut start, &w.work, &[&w.don, &w.jim, &w.acme]);
    let slots: Vec<String> = links::end_slots(start.doc(), obj(start.doc(), &one)).into_iter().map(|s| id_of(start.doc(), s.unwrap())).collect();
    let diamond = run(&mut start, "diagram.place", json!({ "diagram": d, "element": one, "x": 100, "y": 100 }));
    let at = [&cards[1], &cards[0], &cards[2]];
    for (slot, card) in slots.iter().zip(at) {
        run(&mut start, "diagram.connect", json!({ "diagram": d, "element": slot, "source": diamond, "target": card }));
    }
    let mut s = reopened(&start, |st| {
        let (at_d, first) = (obj(st, &d), obj(st, &diamond));
        let r = archforge_diagram::grid::bounds_of(st, first);
        let second = node_in(st, at_d, obj(st, &one), (700.0, 100.0, r.width, r.height));
        for (slot, card) in slots.iter().zip(at) {
            edge_in(st, at_d, obj(st, slot), second, obj(st, card));
        }
        for leg in archforge_diagram::views_of(st, obj(st, &slots[1])).1 {
            st.set(leg, edge::TARGET, Value::Ref(obj(st, &cards[1]))).unwrap();
        }
    });
    let first_legs: Vec<String> = archforge_diagram::views_of(s.doc(), obj(s.doc(), &slots[1])).1.into_iter().map(|e| id_of(s.doc(), e)).collect();
    let sizes = |s: &S| -> Vec<(f64, f64)> {
        let st = s.doc();
        let nodes = st.alive().filter(|n| st.class_of(*n).ok() == Some(archforge_diagram::NODE)).collect::<Vec<_>>();
        nodes.into_iter().map(|n| archforge_diagram::grid::bounds_of(st, n)).map(|r| (r.width, r.height)).collect()
    };
    let before = sizes(&s);
    assert_eq!(found(&mut s, "link.end.line").len(), 2, "both legs at jim's card");
    one_step(&mut s, "diagram.disconnect", json!({ "edge": first_legs[1] }));
    assert_eq!(sizes(&s), before, "taken away");
    one_step(&mut s, "uml.link.reconnect", json!({ "link": one, "end": 1, "object": w.don }));
    assert_eq!((sizes(&s), found(&mut s, "link.end.line").len()), (before, 0), "mended");
}

/// What a command's fit cost, counted on this thread (`archforge_uml::testing`): the link objects'
/// cards its reach found, the objects the reach read to find them, and the times a link object's card
/// was sized by its own rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cost {
    cards: usize,
    visited: usize,
    sized: usize,
}

/// What sizing a link object's card costs a command follows what the command changed, never the
/// model (AR-946), counted as [`Cost`], which no clock sways, so a pass over the model's cards, in the
/// reach or beside it, fails it: building 1000 link objects drawn as cards through commands, each
/// costs what the first did; an attribute of a class no card reads, set 100
/// times beside them, costs what it does in a model with no link object, reaching no card and reading
/// a handful of objects; a slot of the object at the ends of all 1000, set and cleared 50 times each,
/// costs what it does on an object at no link, as a slot is no part of what the cards write of it;
/// and that object renamed reaches each of the 1000 cards, which write its name. The times are
/// printed beside the counts, for information alone: a slot set or cleared at 1000 drawn link objects
/// takes longer than at none for the merge check every UML command ends with
/// (`archforge_uml::revalidation::commit_check`), outside the fit.
#[test]
fn sizing_link_objects_cards_costs_what_the_command_changed_not_the_model() {
    // Timed without the full scan the suite checks every other command against, a pass over the
    // whole model for each (`archforge_uml::testing`); the counts are kept either way.
    archforge_uml::testing::unchecked(|| {
        use archforge_uml::testing::{cards_reached, cards_sized, objects_visited};
        use std::time::{Duration, Instant};
        let cost = |s: &mut S, cmd: &str, p: Json| {
            let before = (cards_reached(), objects_visited(), cards_sized());
            let id = run(s, cmd, p);
            let cost = Cost { cards: cards_reached() - before.0, visited: objects_visited() - before.1, sized: cards_sized() - before.2 };
            (id, cost)
        };
        let ledger = |s: &mut S, package: &str| {
            let class = run(s, "uml.class.add", json!({ "package": package, "name": "Ledger" }));
            run(s, "uml.attribute.add", json!({ "class": class, "name": "total", "type": "Integer" }))
        };
        let mut bare = session();
        let bare_package = run(&mut bare, "uml.package.add", json!({ "name": "Books" }));
        let bare_total = ledger(&mut bare, &bare_package);
        // An object at no link, on a diagram as don is.
        let member = run(&mut bare, "uml.class.add", json!({ "package": bare_package, "name": "Member" }));
        run(&mut bare, "uml.attribute.add", json!({ "class": member, "name": "nick", "type": "String" }));
        let solo = run(&mut bare, "uml.object.add", json!({ "package": bare_package, "name": "solo", "classifiers": [member] }));
        diagram(&mut bare, &bare_package, &[&solo]);
        let mut s = session();
        let w = work(&mut s);
        let total = ledger(&mut s, &w.work);
        let person = obj_classifier(&s, &w.don);
        run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "nick", "type": "String" }));
        let (d, _) = diagram(&mut s, &w.work, &[&w.don, &w.acme]);
        let (mut each, mut costs) = (Vec::new(), Vec::new());
        for i in 0..1000 {
            let started = Instant::now();
            let (job, count) = cost(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
            run(&mut s, "diagram.place", json!({ "diagram": d, "element": job, "x": 300 * (i % 40), "y": 600 + 200 * (i / 40) }));
            each.push(started.elapsed());
            costs.push(count);
        }
        let st = s.doc();
        let cards = st.alive().filter(|o| links::is_link_object(st, *o)).map(|l| archforge_diagram::views_of(st, l).2.len()).sum::<usize>();
        assert_eq!(cards, 1000, "1000 link objects, each drawn as a card");
        let first = costs[0];
        assert!(costs.iter().all(|c| *c == first), "each of the 1000 costs what the first did, {first:?}: {:?}", costs.iter().find(|c| **c != first));
        let middle = |runs: &[Duration]| {
            let mut runs = runs.to_vec();
            runs.sort();
            runs[runs.len() / 2]
        };
        let built: Duration = each.iter().sum();
        println!(
            "1000 link objects built and drawn in {built:?}: each of the first 100 in {:?}, of the last 100 in {:?} (medians), each costing {:?}",
            middle(&each[..100]),
            middle(&each[900..]),
            costs[999]
        );
        let sets = |s: &mut S, attribute: &str| {
            let started = Instant::now();
            let costs: Vec<Cost> =
                (0..100).map(|i| cost(s, "uml.attribute.set", json!({ "attribute": attribute, "name": format!("total{i}") })).1).collect();
            (started.elapsed().as_secs_f64() * 1000.0, costs)
        };
        let ((alone, none), (beside, costs)) = (sets(&mut bare, &bare_total), sets(&mut s, &total));
        println!(
            "100 uml.attribute.set on a class no card reads: {beside:.2} ms beside 1000 drawn link objects, {alone:.2} ms in a model with none, each costing {:?}",
            costs[99]
        );
        assert_eq!(costs, none, "an attribute of a class no card reads costs what it does in a model with no link object");
        assert!(
            costs.iter().all(|c| c.cards == 0 && c.sized == 0 && c.visited <= 8),
            "it reaches no card and reads a handful of objects: {:?}",
            costs[99]
        );
        // A slot made and taken away changes the object itself, never what a value naming it writes.
        let slots = |s: &mut S, object: &str| {
            let (started, mut costs) = (Instant::now(), Vec::new());
            for i in 0..50 {
                costs.push(cost(s, "uml.slot.set", json!({ "object": object, "feature": "nick", "values": [format!("n{i}")] })).1);
                costs.push(cost(s, "uml.slot.clear", json!({ "object": object, "feature": "nick" })).1);
            }
            (started.elapsed().as_secs_f64() * 1000.0, costs)
        };
        let ((unlinked, alone), (linked, at_links)) = (slots(&mut bare, &solo), slots(&mut s, &w.don));
        println!(
            "50 uml.slot.set and 50 uml.slot.clear: {linked:.2} ms on an object at 1000 drawn link objects, {unlinked:.2} ms on one at none (the merge check's, outside the fit), each costing {:?} and {:?}",
            at_links[0], alone[0]
        );
        assert_eq!(at_links, alone, "a slot of an object at 1000 drawn link objects costs what one at none does");
        // Its name is what each card writes at its end: every card is reached, and only those.
        let (_, renamed) = cost(&mut s, "uml.object.rename", json!({ "object": w.don, "name": "donald" }));
        println!("uml.object.rename of the object at 1000 drawn link objects costing {renamed:?}");
        assert_eq!(renamed.cards, 1000, "renamed, the object at the ends of 1000 drawn link objects reaches each of their cards");
    });
}

/// Each line on the diagrams of `st` whose element is an object or a link, by its element's id, that
/// the notation draws no line for: a line left behind.
fn stray_lines(st: &Store) -> Vec<String> {
    use archforge_diagram::edge;
    let shows = |e: Obj| st.get(e, edge::ELEMENT).ok().and_then(|v| v.as_ref());
    let edges = st.alive().filter(|e| st.class_of(*e).ok() == Some(archforge_diagram::EDGE));
    edges
        .filter_map(shows)
        .filter(|x| st.class_of(*x).ok() == Some(INSTANCE_SPECIFICATION) && figures::line(st, *x).is_none())
        .map(|x| id_of(st, x))
        .collect()
}

/// A link object that stops being one leaves no line behind (AR-946): taking its association class
/// from its classifiers with `uml.object.set`, once its ends are cleared, the one command that makes
/// a link object an object and no link, takes its lines on every diagram in the same step, so no
/// diagram keeps a line no notation draws, and keeps its card as the object's; one undo brings them
/// back. Its association class kept beside another classifier keeps them. `element.remove` of the
/// association class is refused while it classifies a link, its ends set or cleared, and
/// `uml.relationship.convert.preview` takes no association class, so neither strands a line.
#[test]
fn a_link_object_that_stops_being_one_takes_its_lines_with_it() {
    enum Then {
        Gone,
        Kept,
        Refused(&'static str),
    }
    let mut start = session();
    let w = work(&mut start);
    let job = run(&mut start, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (d, cards) = diagram(&mut start, &w.work, &[&w.don, &w.acme]);
    let (line, card) = draw(&mut start, &d, &job, &cards[0], &cards[1]);
    let person = obj_classifier(&start, &w.don);
    let cleared = || {
        vec![("uml.slot.clear", json!({ "object": job, "feature": "employee" })), ("uml.slot.clear", json!({ "object": job, "feature": "employer" }))]
    };
    let table: Vec<(&str, Vec<(&str, Json)>, &str, Json, Then)> = vec![
        ("its association class taken for a class", cleared(), "uml.object.set", json!({ "object": job, "classifiers": [person] }), Then::Gone),
        ("every classifier taken", cleared(), "uml.object.set", json!({ "object": job, "classifiers": [] }), Then::Gone),
        ("a class given beside it", cleared(), "uml.object.set", json!({ "object": job, "classifiers": [w.job, person] }), Then::Kept),
        ("its association class removed", vec![], "element.remove", json!({ "ids": [w.job] }), Then::Refused("ids")),
        ("its association class removed, its ends cleared", cleared(), "element.remove", json!({ "ids": [w.job] }), Then::Refused("ids")),
        (
            "its association class converted",
            vec![],
            "uml.relationship.convert.preview",
            json!({ "relationship": w.job, "target_kind": "package_import" }),
            Then::Refused("relationship"),
        ),
    ];
    for (said, before_it, cmd, p, then) in table {
        let mut s = reopened(&start, |_| {});
        for (c, q) in before_it {
            run(&mut s, c, q);
        }
        assert!(s.doc().is_alive(obj(s.doc(), &line)) && stray_lines(s.doc()).is_empty(), "{said}: its line drawn first");
        if let Then::Refused(key) = then {
            assert_eq!(refusal(&mut s, cmd, p).key.as_deref(), Some(key), "{said}: refused");
            continue;
        }
        one_step(&mut s, cmd, p);
        let st = s.doc();
        let l = obj(st, &job);
        assert_eq!(stray_lines(st), Vec::<String>::new(), "{said}: no line left behind");
        assert_eq!(archforge_diagram::views_of(st, l).2, [obj(st, &card)], "{said}: its card stays");
        match then {
            Then::Gone => assert!(!links::is_link_object(st, l) && archforge_diagram::views_of(st, l).1.is_empty(), "{said}: its lines gone"),
            _ => assert!(links::is_link_object(st, l) && st.is_alive(obj(st, &line)), "{said}: still a link object, its line kept"),
        }
        s.undo().unwrap();
        assert!(s.doc().is_alive(obj(s.doc(), &line)), "{said}: one undo brings its line back");
    }
}

/// An end of a link object is named alike wherever a refusal, a finding or a list names it
/// (AR-946): by its role, or else by its type's name ([`links::end_name`]), never by an empty name.
/// Taking the association class from an object whose roleless end is still set is refused naming
/// that end `Person`, in the message and in its typed reason; taking Person from the object that end
/// names is refused naming `the end Person`; and the slot of that end is said by its link and
/// `Person` where a refusal names a slot ([`objects::slot_names`]).
#[test]
fn a_refusal_names_a_roleless_end_of_a_link_object_by_its_type() {
    let mut s = session();
    let w = work(&mut s);
    run(&mut s, "uml.association.set-end", json!({ "association": w.job, "end": 0, "role": "" }));
    let job = run(&mut s, "uml.link.add", json!({ "association": w.job, "ends": [w.don, w.acme], "package": w.work }));
    let (person, company) = (obj_classifier(&s, &w.don), obj_classifier(&s, &w.acme));
    run(&mut s, "uml.slot.clear", json!({ "object": job, "feature": "employer" }));
    let e = refusal(&mut s, "uml.object.set", json!({ "object": job, "classifiers": [person] }));
    assert!(e.message.starts_with("Person is set on"), "{}", e.message);
    assert!(matches!(&e.reason, Some(Reason::ObjectsSet { name, .. }) if &**name == "Person"), "{:?}", e.reason);
    let e = refusal(&mut s, "uml.object.set", json!({ "object": w.don, "classifiers": [company] }));
    assert!(e.message.contains("the end Person of its link"), "{}", e.message);
    let st = s.doc();
    let end = objects::slots(st, obj(st, &job))[0];
    let said = objects::slot_names(st, &BTreeSet::from([end]), &BTreeSet::new());
    assert!(said[&end].ends_with(".Person"), "a slot of it said by its link and its end's name: {said:?}");
}
