#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::grid::{Outline, Shape};
use archforge_diagram::{DIAGRAM, Notation, ProjectView, Rect, Routing, Way};
use archforge_engine::{EngineError, Options, ParticipationRule, Reason, Session};
use archforge_mof::{ClassId, CompositeSlabs, Obj, PropId, Store, Uuid, Value, rows};
use archforge_uml as u;
use archforge_uml::defaults::{DefaultDiagram, resolve};
use archforge_uml::{ACTOR, ALONE, PACKAGE, PROFILE, STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM, UmlNotation, contexts, registry};
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;

type S = Session<Store, ProjectView>;

fn session() -> S {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    over(st)
}

fn over(st: Store) -> S {
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

fn store(mut n: u64) -> Store {
    let ids = Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    });
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = archforge_diagram::with_slabs(
        CompositeSlabs::new()
            .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
            .unwrap()
            .with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default()))
            .unwrap(),
    )
    .unwrap();
    Store::new(universe, Box::new(slabs), ids)
}

fn put(st: &mut Store, owner: Obj, prop: PropId, class: ClassId, name: &str) -> Obj {
    let o = st.create(class).unwrap();
    if !name.is_empty() {
        st.set(o, u::named_element::NAME, Value::str(name)).unwrap();
    }
    st.push(owner, prop, Value::Ref(o)).unwrap();
    o
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}")).value["id"].as_str().unwrap_or_default().to_string()
}

fn diagram(s: &mut S, kind: &str, of: &str, name: &str) -> String {
    run(s, "diagram.add", json!({ "kind": kind, "element": of, "name": name }))
}

fn at(s: &S, id: &str) -> Obj {
    s.doc().by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

fn schema() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(u::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(u::JUNCTIONS).copied().collect(),
    )
}

fn saved(st: &Store) -> rows::Rows {
    let (tables, junctions) = schema();
    rows::snapshot(st, &tables, &junctions).unwrap()
}

fn state(s: &S) -> (rows::Rows, u64, Option<String>) {
    (saved(s.doc()), s.revision(), s.undo_label().map(str::to_string))
}

fn refused(s: &mut S, cmd: &str, p: Json) -> Option<Reason> {
    refused_saying(s, cmd, p).0
}

fn refused_saying(s: &mut S, cmd: &str, p: Json) -> (Option<Reason>, String) {
    let before = state(s);
    let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is not refused") };
    assert!(state(s) == before, "{cmd} {p} left something");
    (error.reason, error.message)
}

#[test]
fn uml_draws_use_case_diagrams_which_have_no_types() {
    assert_eq!(UmlNotation.kinds(), [STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM]);
    assert!(UmlNotation.types(USE_CASE_DIAGRAM).is_empty());
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let typed = json!({ "kind": USE_CASE_DIAGRAM, "element": sales, "name": "Goals", "type": archforge_uml::CLASS_DIAGRAM_TYPE });
    let unknown = archforge_engine::NotOneOf {
        what: archforge_engine::WordPlace::DiagramType,
        word: archforge_uml::CLASS_DIAGRAM_TYPE.into(),
        known: Vec::new(),
    };
    assert_eq!(refused(&mut s, "diagram.add", typed), Some(Reason::NotOneOf(Box::new(unknown))));
    let d = diagram(&mut s, USE_CASE_DIAGRAM, &sales, "Goals");
    let read = s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value;
    assert_eq!((read["kind"].as_str(), read["element"].as_str()), (Some(USE_CASE_DIAGRAM), Some(sales.as_str())), "{read}");
}

#[test]
fn a_new_use_case_diagram_draws_straight_lines_and_a_structure_diagram_right_angled_ones() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Shop" }));
    let goals = diagram(&mut s, USE_CASE_DIAGRAM, &sales, "Goals");
    let parts = diagram(&mut s, STRUCTURE_DIAGRAM, &sales, "Parts");
    let of_profile = run(&mut s, "uml.profile.diagram", json!({ "profile": profile }));
    let at_revision = json!({ "history": s.token().history, "revision": s.token().revision });
    let replaced = json!({ "diagram": parts, "create_replacement": { "name": "Parts anew" }, "expected_revision": at_revision });
    let replaced = s.execute("diagram.remove", &replaced).unwrap().value["replacement"].as_str().unwrap().to_string();
    let look = |s: &S, d: &str| {
        let style = s.doc().get(at(s, d), archforge_diagram::diagram::STYLE).unwrap().as_ref().unwrap();
        let of = |prop| s.doc().get(style, prop).unwrap().clone();
        (of(archforge_diagram::style::ROUTING), of(archforge_diagram::style::AVOID))
    };
    let drawn = |routing: Routing, avoid| (Value::Enum(routing.index()), Value::Bool(avoid));
    assert_eq!(look(&s, &goals), drawn(Routing::Straight, false));
    for d in [&of_profile, &replaced] {
        assert_eq!(look(&s, d), drawn(Routing::RightAngled, true));
    }
    let [member, lend] = [("uml.actor.add", "package", "Member"), ("uml.use-case.add", "owner", "Lend a book")]
        .map(|(cmd, owner, name)| run(&mut s, cmd, json!({ owner: sales, "name": name })));
    let nodes = [(&member, 60), (&lend, 400)].map(|(e, x)| run(&mut s, "diagram.place", json!({ "diagram": goals, "element": e, "x": x, "y": 60 })));
    let line = run(&mut s, "uml.association.add", json!({ "from": member, "to": lend }));
    let edge = json!({ "diagram": goals, "element": line, "source": nodes[0], "target": nodes[1] });
    let edge = run(&mut s, "diagram.connect", edge);
    let way = |s: &S| archforge_diagram::route::way_of(s.doc(), at(s, &edge));
    assert_eq!(way(&s), Way::Straight);
    s.execute("diagram.style", &json!({ "ids": [goals], "routing": "right-angled", "avoid": true })).unwrap();
    assert_eq!(way(&s), Way::Avoiding, "the diagram's own choice");
    s.execute("diagram.style", &json!({ "ids": [edge], "routing": "curved" })).unwrap();
    assert_eq!(way(&s), Way::Curved, "the line's own choice");
}

const CONTEXTS: [ClassId; 10] =
    [u::PACKAGE, u::MODEL, u::CLASS, u::ASSOCIATION_CLASS, u::INTERFACE, u::COMPONENT, u::USE_CASE, u::ACTIVITY, u::INTERACTION, u::STATE_MACHINE];

fn prepared() -> Store {
    let mut st = store(1 << 32);
    st.create(archforge_core::MODEL).unwrap();
    let root = u::commands::ensure_root(&mut st).unwrap();
    let (held, inside) = (u::package::PACKAGED_ELEMENT, u::component::PACKAGED_ELEMENT);
    let mut made = std::collections::BTreeMap::new();
    for class in CONTEXTS {
        let name = st.universe().class_name(class).to_string();
        made.insert(class, put(&mut st, root, held, class, &name));
    }
    let (class, component) = (made[&u::CLASS], made[&u::COMPONENT]);
    for (class, name) in [(u::CLASS, "Slot"), (u::INTERFACE, "Reader"), (u::USE_CASE, "Return a book"), (u::ACTIVITY, "Sorting")] {
        put(&mut st, component, inside, class, name);
    }
    put(&mut st, class, u::class::NESTED_CLASSIFIER, u::CLASS, "Drawer");
    put(&mut st, class, u::behaviored_classifier::OWNED_BEHAVIOR, u::INTERACTION, "Greeting");
    put(&mut st, class, u::behaviored_classifier::OWNED_BEHAVIOR, u::STATE_MACHINE, "Shift");
    let lend = put(&mut st, class, u::classifier::OWNED_USE_CASE, u::USE_CASE, "Lend a book");
    st.push(lend, u::use_case::SUBJECT, Value::Ref(component)).unwrap();
    put(&mut st, root, held, u::ACTOR, "Reader at the desk");
    st
}

#[test]
fn a_use_case_diagram_is_of_a_package_or_a_classifier_wherever_it_is() {
    let mut s = over(prepared());
    let st = s.doc();
    let expected: BTreeSet<Obj> = st.alive().filter(|o| st.class_of(*o).is_ok_and(|c| CONTEXTS.contains(&c))).collect();
    let ids: Vec<Uuid> = expected.iter().map(|o| st.uuid(*o).unwrap()).collect();
    assert_eq!(ids.len(), 1 + CONTEXTS.len() + 4 + 4, "the root, one of each kind, and those inside the component and the class");
    assert_eq!(contexts::all(st).into_iter().collect::<BTreeSet<Obj>>(), expected, "the list holds them all");
    let held = |st: &Store| {
        let all = st.alive().filter(|o| ![DIAGRAM, archforge_diagram::STYLE].contains(&st.class_of(*o).unwrap()));
        let subjects = |o| if st.class_of(o) == Ok(u::USE_CASE) { st.list(o, u::use_case::SUBJECT).unwrap().to_vec() } else { Vec::new() };
        all.map(|o| (st.uuid(o).unwrap(), st.container(o).unwrap(), subjects(o))).collect::<Vec<_>>()
    };
    let before = held(st);
    assert!(before.iter().any(|(.., subjects)| subjects.len() == 1), "a use case has a subject");
    let mut made = Vec::new();
    for id in &ids {
        let count = |s: &S| s.doc().alive().filter(|o| s.doc().class_of(*o) == Ok(DIAGRAM)).count();
        let there = count(&s);
        let d = diagram(&mut s, USE_CASE_DIAGRAM, &id.to_string(), "Goals");
        s.undo().unwrap();
        assert_eq!(count(&s), there, "{id}: one undo takes it back");
        s.redo().unwrap();
        assert_eq!(count(&s), there + 1, "{id}: one redo brings it back");
        made.push((Uuid::parse(&d).unwrap(), *id));
    }
    assert_eq!(held(s.doc()), before, "every owner and subject is as it was");
    let (tables, junctions) = schema();
    let mut back = store(1 << 40);
    rows::restore(&mut back, &saved(s.doc()), &tables, &junctions).unwrap();
    for (d, of) in made {
        let element = back.get(back.by_uuid(d).unwrap(), archforge_diagram::diagram::ELEMENT).unwrap().as_ref();
        assert_eq!(element, back.by_uuid(of), "read again it is of the same element");
    }
}

#[test]
fn a_removal_takes_the_use_case_diagrams_of_all_it_takes_along() {
    let mut s = over(prepared());
    let root = run(&mut s, "uml.model.root", json!({}));
    let outer = run(&mut s, "uml.package.add", json!({ "name": "Library services", "parent": root }));
    let desk = run(&mut s, "uml.class.add", json!({ "package": outer, "name": "Desk" }));
    let drawer = run(&mut s, "uml.nested.add", json!({ "owner": desk, "kind": "class", "name": "Drawer" }));
    let lock = run(&mut s, "uml.nested.add", json!({ "owner": drawer, "kind": "class", "name": "Lock" }));
    let loan = run(&mut s, "uml.class.add", json!({ "package": outer, "name": "Loan" }));
    run(&mut s, "uml.association-class.add", json!({ "name": "Booking", "from": desk, "to": loan }));
    let top = {
        let st = s.doc();
        contexts::all(st).into_iter().map(|o| st.uuid(o).unwrap().to_string()).collect::<Vec<_>>()
    };
    for of in &top {
        diagram(&mut s, USE_CASE_DIAGRAM, of, "Goals");
        if at(&s, of) == at(&s, &desk) {
            diagram(&mut s, USE_CASE_DIAGRAM, of, "More goals");
        }
    }
    for of in [&outer, &root] {
        diagram(&mut s, STRUCTURE_DIAGRAM, of, "Structure");
    }
    let diagrams = |s: &S| -> BTreeSet<(Uuid, Option<Uuid>)> {
        let st = s.doc();
        let of = |d: Obj| st.get(d, archforge_diagram::diagram::ELEMENT).unwrap().as_ref().map(|e| st.uuid(e).unwrap());
        st.alive().filter(|o| st.class_of(*o) == Ok(DIAGRAM)).map(|d| (st.uuid(d).unwrap(), of(d))).collect()
    };
    let before = diagrams(&s);
    let all: Vec<Uuid> = {
        let st = s.doc();
        let views = [DIAGRAM, archforge_diagram::STYLE, archforge_core::MODEL];
        st.alive().filter(|o| !views.contains(&st.class_of(*o).unwrap())).map(|o| st.uuid(o).unwrap()).collect()
    };
    let of_use_cases: BTreeSet<Uuid> = {
        let st = s.doc();
        st.alive().filter(|o| contexts::is_use_case_diagram(st, *o)).map(|d| st.uuid(d).unwrap()).collect()
    };
    assert_eq!(of_use_cases.len(), top.len() + 1, "two of them of Desk, and no structure diagram among them");
    let mut took = |ids: &[Uuid]| -> Option<BTreeSet<Uuid>> {
        let ids_said: Vec<String> = ids.iter().map(Uuid::to_string).collect();
        s.execute("element.remove", &json!({ "ids": ids_said })).ok()?;
        let left: BTreeSet<Uuid> = diagrams(&s).into_iter().map(|(d, _)| d).collect();
        let gone: BTreeSet<Uuid> = before.iter().map(|(d, _)| *d).filter(|d| !left.contains(d)).collect();
        assert!(gone.is_subset(&of_use_cases), "{ids:?}: a structure diagram is of a package, which hands it up");
        s.undo().unwrap();
        assert_eq!(diagrams(&s), before, "{ids:?}: undone");
        Some(gone)
    };
    let mut goes: Vec<(Uuid, BTreeSet<Uuid>)> = Vec::new();
    let mut stays: Vec<Uuid> = Vec::new();
    for id in all {
        match took(&[id]) {
            Some(gone) => goes.push((id, gone)),
            None => stays.push(id),
        }
    }
    let mut shared = 0;
    for (i, (a, with_a)) in goes.iter().enumerate() {
        for (b, with_b) in &goes[i + 1..] {
            let Some(gone) = took(&[*a, *b]) else { continue };
            assert_eq!(took(&[*b, *a]).as_ref(), Some(&gone), "{a}, {b}");
            assert_eq!(gone, with_a | with_b, "{a}, {b}");
            shared += usize::from(!(with_a & with_b).is_empty());
        }
    }
    assert!(shared > 0, "some two would each take the same diagram");
    for id in stays {
        let class = s.doc().class_of(at(&s, &id.to_string())).unwrap();
        assert!(id.to_string() == root || ![u::PACKAGE, u::CLASS, u::ASSOCIATION_CLASS, u::INTERFACE].contains(&class), "{id} can go");
    }
    let going = |id: &str| goes.iter().find(|(o, _)| o.to_string() == id).map_or(0, |(_, gone)| gone.len());
    assert_eq!(
        (going(&lock), going(&drawer), going(&desk), going(&loan)),
        (1, 2, 5, 2),
        "a class's own, its nested classes' and an association class's at it"
    );
    assert!(goes.iter().any(|(o, gone)| o.to_string() == outer && gone.is_empty()), "a nested package hands its own up");
}

#[test]
fn a_use_case_diagram_is_of_nothing_else() {
    let mut s = over(prepared());
    let root = run(&mut s, "uml.model.root", json!({}));
    let add = |s: &mut S, cmd: &str, name: &str| run(s, cmd, json!({ "package": root, "name": name }));
    let order = add(&mut s, "uml.class.add", "Order");
    let line = add(&mut s, "uml.class.add", "Line");
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Persistence" }));
    let stereotype = run(&mut s, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    let parameter = run(&mut s, "uml.template-parameter.add", json!({ "classifier": order, "name": "T" }));
    let total = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "total", "type": "Integer" }));
    let st = s.doc();
    let id = |o: Obj| st.uuid(o).unwrap().to_string();
    let stands = id(u::templates::element_of(st, at(&s, &parameter)).unwrap());
    let library = u::profiles::library(st).unwrap();
    let metaclass = id(u::profiles::metaclass(st, "Class").unwrap());
    let actor = id(st.alive().find(|o| st.class_of(*o) == Ok(u::ACTOR)).unwrap());
    let built_in = id(st.alive().find(|o| u::members::is_built_in(st, *o)).unwrap());
    let library = id(library);
    let others = [
        (add(&mut s, "uml.enumeration.add", "Colour"), "Colour is an enumeration"),
        (add(&mut s, "uml.data-type.add", "Money"), "Money is a data type"),
        (add(&mut s, "uml.primitive-type.add", "Email"), "Email is a primitive type"),
        (run(&mut s, "uml.association.add", json!({ "from": order, "to": line, "name": "lines" })), "lines is an association"),
        (run(&mut s, "uml.object.add", json!({ "package": root, "name": "first", "classifiers": [order] })), "first is an object"),
        (total, "total is an attribute"),
        (profile, "Persistence is a profile"),
        (stereotype, "Entity is a stereotype"),
        (actor, "Reader at the desk is an actor"),
        (parameter, " is a classifier template parameter"),
        (stands, "is the template parameter T of Order"),
        (metaclass, "is the UML metaclass Class"),
        (library, "it is the UML library"),
        (built_in, "Integer is a primitive type"),
    ];
    for (of, why) in others {
        let (reason, said) = refused_saying(&mut s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": of, "name": "Goals" }));
        assert!(matches!(reason, Some(Reason::NotA { .. })), "{of}: {reason:?}");
        assert!(said.contains(why), "{said:?} says {why:?}");
        let kinds = "a package, a model, a class, an association class, an interface, a component, a use case, an activity, an interaction or \
                     a state machine";
        assert!(said.starts_with(&format!("a UML use case diagram is of {kinds} of the model; ")), "{said}");
        assert!(!contexts::is_context(s.doc(), at(&s, &of)) && !contexts::all(s.doc()).contains(&at(&s, &of)), "{of} is not listed either");
    }
    let reason = refused(&mut s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "name": "Goals" }));
    assert!(matches!(reason, Some(Reason::IdEmpty { .. })), "{reason:?}");
    assert!(!UmlNotation.is_of("uml.none", PACKAGE) && !UmlNotation.is_of(USE_CASE_DIAGRAM, PROFILE));
    let taken: Vec<ClassId> = s.doc().universe().classes().filter(|c| UmlNotation.is_of(USE_CASE_DIAGRAM, *c)).collect();
    assert_eq!(taken.iter().copied().collect::<BTreeSet<_>>(), CONTEXTS.into_iter().collect(), "{taken:?}");
}

#[test]
fn what_models_has_no_row_for_stands_with_the_classifiers() {
    let st = prepared();
    let names: Vec<String> = contexts::all(&st).into_iter().skip(1).map(|o| archforge_core::name_of(&st, o)).collect();
    let packages = ["Package", "Model"];
    let class = ["UseCase", "Class", "Lend a book", "Greeting", "Shift", "Drawer", "AssociationClass", "Interface"];
    let component = ["Component", "Return a book", "Slot", "Reader", "Sorting", "Activity", "Interaction", "StateMachine"];
    assert_eq!(names, [&packages[..], &class, &component].concat());
}

#[test]
fn the_contexts_stand_in_the_order_of_models_and_every_element_leads_to_one() {
    let mut s = session();
    let root = run(&mut s, "uml.model.root", json!({}));
    let shop = run(&mut s, "uml.class.add", json!({ "package": root, "name": "Shop" }));
    let till = run(&mut s, "uml.nested.add", json!({ "owner": shop, "kind": "class", "name": "Till" }));
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let billing = run(&mut s, "uml.package.add", json!({ "name": "Billing" }));
    let north = run(&mut s, "uml.package.add", json!({ "name": "North", "parent": sales }));
    let desk = run(&mut s, "uml.interface.add", json!({ "package": root, "name": "Desk" }));
    let colour = run(&mut s, "uml.enumeration.add", json!({ "package": sales, "name": "Colour" }));
    let total = run(&mut s, "uml.attribute.add", json!({ "class": till, "name": "total" }));
    let parameter = run(&mut s, "uml.template-parameter.add", json!({ "classifier": order, "name": "T" }));
    let st = s.doc();
    let of = |ids: &[&String]| ids.iter().map(|id| at(&s, id)).collect::<Vec<Obj>>();
    assert_eq!(contexts::all(st), of(&[&root, &sales, &north, &order, &billing, &shop, &till, &desk]));
    let stands = u::templates::element_of(st, at(&s, &parameter)).unwrap();
    for (from, to) in [(&total, &till), (&parameter, &order), (&colour, &sales), (&north, &north)] {
        assert_eq!(contexts::nearest(st, at(&s, from)), Some(at(&s, to)));
    }
    assert_eq!(contexts::nearest(st, stands), Some(at(&s, &order)));
    let model = u::commands::model(st).unwrap();
    assert_eq!(contexts::nearest(st, model), None);
    let made_elsewhere = prepared();
    for name in ["Component", "Slot"] {
        let own = made_elsewhere.alive().find(|o| archforge_core::name_of(&made_elsewhere, *o) == name);
        assert!(own.is_some() && contexts::nearest(&made_elsewhere, own.unwrap()) == own, "{name}");
    }
}

#[test]
fn the_systems_of_a_use_case_diagram_are_all_it_may_show_as_boundaries_in_the_order_of_models() {
    let mut s = over(prepared());
    let root = run(&mut s, "uml.model.root", json!({}));
    let shelf = run(&mut s, "uml.class.add", json!({ "package": root, "name": "Shelf" }));
    run(&mut s, "uml.template-parameter.add", json!({ "classifier": shelf, "name": "T" }));
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Shop" }));
    run(&mut s, "uml.stereotype.add", json!({ "profile": profile, "name": "Kept", "extends": ["Class"] }));
    let [goals, parts] = [USE_CASE_DIAGRAM, STRUCTURE_DIAGRAM].map(|kind| diagram(&mut s, kind, &root, kind));
    let (st, d) = (s.doc(), at(&s, &goals));
    let systems = contexts::systems(st, d);
    let named = |all: &[Obj]| all.iter().map(|o| archforge_core::name_of(st, *o)).collect::<Vec<String>>();
    assert_eq!(named(&systems), ["Class", "Drawer", "Component", "Slot", "Shelf"]);
    let boundary = |o: &Obj| u::figures::is_boundary(st, *o, d) && UmlNotation.may_show(st, d, *o);
    let shown: BTreeSet<Obj> = st.alive().filter(boundary).collect();
    let classes = st.alive().filter(|o| st.class_of(*o).is_ok_and(|c| c == u::CLASS)).count();
    assert!(classes > shown.len(), "the metaclass and the class of the template parameter are no systems");
    assert_eq!(systems.into_iter().collect::<BTreeSet<Obj>>(), shown);
    assert!(contexts::systems(st, at(&s, &parts)).is_empty(), "a structure diagram has no boundary");
}

#[test]
fn a_use_case_diagram_shows_only_actors_use_cases_boundaries_notes_and_their_lines() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let orders = run(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let line = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Line" }));
    let first = run(&mut s, "uml.object.add", json!({ "package": sales, "name": "first", "classifiers": [order] }));
    let mut lines = vec![run(&mut s, "uml.association.add", json!({ "from": order, "to": line, "name": "lines" }))];
    lines.push(run(&mut s, "uml.generalization.add", json!({ "specific": line, "general": order })));
    lines.push(run(&mut s, "uml.dependency.add", json!({ "client": order, "supplier": line })));
    let second = run(&mut s, "uml.object.add", json!({ "package": sales, "name": "second", "classifiers": [line] }));
    lines.push(run(&mut s, "uml.link.add", json!({ "association": lines[0], "ends": [first, second] })));
    let d = diagram(&mut s, USE_CASE_DIAGRAM, &sales, "Goals");
    for (element, name) in [(&orders, "Orders"), (&first, "first"), (&sales, "Sales")] {
        let reason = refused(&mut s, "diagram.place", json!({ "diagram": d, "element": element, "x": 0, "y": 0 }));
        assert_eq!(reason, Some(Reason::NotShown { name: name.into() }));
        assert!(!UmlNotation.may_show(s.doc(), at(&s, &d), at(&s, element)), "{name}");
    }
    let [note, other] = ["Ask sales", "Ask support"].map(|text| run(&mut s, "diagram.note", json!({ "diagram": d, "text": text, "x": 20, "y": 20 })));
    for line in &lines {
        let reason = refused(&mut s, "diagram.connect", json!({ "diagram": d, "element": line, "source": note, "target": other }));
        let between_classes = reason == Some(Reason::Participation(ParticipationRule::DrawnBetweenBoth));
        assert!(if *line == lines[0] { between_classes } else { matches!(reason, Some(Reason::NotShown { .. })) }, "{line}: {reason:?}");
    }
    for class in s.doc().universe().classes() {
        assert_eq!(UmlNotation.connects(USE_CASE_DIAGRAM, class), class == u::ASSOCIATION || class == u::INCLUDE, "{class:?}");
        assert_eq!(UmlNotation.shows(USE_CASE_DIAGRAM, class), [ACTOR, u::USE_CASE, u::CLASS, u::COMPONENT].contains(&class), "{class:?}");
    }
    s.undo().unwrap();
    run(&mut s, "diagram.move", json!({ "nodes": [note], "dx": 40, "dy": 0 }));
    let nodes = |s: &mut S| s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value["nodes"].as_array().map_or(0, Vec::len);
    assert_eq!(nodes(&mut s), 1);
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(nodes(&mut s), 0, "the note taken back");
    s.redo().unwrap();
    assert_eq!(nodes(&mut s), 1, "and brought back");
}

fn join(st: &mut Store, package: Obj, types: &[Obj]) -> Obj {
    let a = put(st, package, u::package::PACKAGED_ELEMENT, u::ASSOCIATION, "");
    for ty in types {
        let end = st.create(u::PROPERTY).unwrap();
        st.set(end, u::typed_element::TYPE, Value::Ref(*ty)).unwrap();
        st.push(a, u::association::MEMBER_END, Value::Ref(end)).unwrap();
        st.push(a, u::association::NAVIGABLE_OWNED_END, Value::Ref(end)).unwrap();
        st.set(end, u::property::AGGREGATION, Value::Enum(u::AggregationKind::Composite.index())).unwrap();
    }
    a
}

#[test]
fn a_use_case_diagram_draws_every_association_between_actors_and_goals_and_no_other() {
    use archforge_diagram::{EDGE, NODE, diagram as on, edge, node};
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    let model = u::commands::ensure_root(&mut st).unwrap();
    let sales = put(&mut st, model, u::package::PACKAGED_ELEMENT, PACKAGE, "Sales");
    let kinds = [("Member", ACTOR), ("Clerk", ACTOR), ("Reserve", u::USE_CASE), ("Lend", u::USE_CASE), ("Desk", u::CLASS), ("Kiosk", u::COMPONENT)];
    let all = kinds.map(|(name, class)| put(&mut st, sales, u::package::PACKAGED_ELEMENT, class, name));
    let [member, clerk, reserve, lend, desk, kiosk] = all;
    let drawn = [[member, reserve], [reserve, clerk], [reserve, lend], [lend, lend]].map(|pair| join(&mut st, sales, &pair));
    let undrawn = [vec![member, desk], vec![kiosk, member], vec![reserve, desk], vec![kiosk, lend], vec![member, reserve, desk], vec![desk, kiosk]]
        .map(|types| join(&mut st, sales, &types));
    let d = st.create(DIAGRAM).unwrap();
    st.set(d, on::KIND, Value::str(USE_CASE_DIAGRAM)).unwrap();
    st.set(d, on::ELEMENT, Value::Ref(sales)).unwrap();
    let nodes = all.map(|element| {
        let n = st.create(NODE).unwrap();
        st.set(n, node::ELEMENT, Value::Ref(element)).unwrap();
        st.push(d, on::NODE, Value::Ref(n)).unwrap();
        n
    });
    let id = |st: &Store, o: Obj| st.uuid(o).unwrap().to_string();
    let node_of = |o: Obj| nodes[all.iter().position(|e| *e == o).unwrap()];
    let asked = |st: &Store, line: Obj, [source, target]: [Obj; 2]| json!({ "diagram": id(st, d), "element": id(st, line), "source": id(st, node_of(source)), "target": id(st, node_of(target)) });
    let shown = |st: &Store| -> Vec<Obj> {
        let mut out: Vec<Obj> =
            st.alive().filter(|o| st.class_of(*o).ok() == Some(EDGE)).map(|e| st.get(e, edge::ELEMENT).unwrap().as_ref().unwrap()).collect();
        out.sort();
        out
    };
    let mut s = over(st);
    for (line, types) in undrawn.iter().zip([[member, desk], [kiosk, member], [reserve, desk], [kiosk, lend], [member, reserve], [desk, kiosk]]) {
        let p = asked(s.doc(), *line, types);
        let (reason, said) = refused_saying(&mut s, "diagram.connect", p);
        assert_eq!(reason, Some(Reason::Participation(ParticipationRule::DrawnBetweenBoth)), "{said}");
        assert!(said.contains("Desk, a class") || said.contains("Kiosk, a component"), "the end that is none is named: {said}");
    }
    let wrong = asked(s.doc(), drawn[0], [reserve, member]);
    assert_eq!(refused(&mut s, "diagram.connect", wrong), Some(Reason::NotAtEnd { end: archforge_engine::End::Source }));
    for (line, pair) in drawn.iter().zip([[member, reserve], [reserve, clerk], [reserve, lend], [lend, lend]]) {
        let p = asked(s.doc(), *line, pair);
        run(&mut s, "diagram.connect", p.clone());
        assert!(matches!(refused(&mut s, "diagram.connect", p), Some(Reason::ShownAlready { .. })));
        let ends = UmlNotation.line(s.doc(), *line).unwrap().ends;
        assert_eq!(ends.map(|end| end.mark), [archforge_diagram::figure::EndMark::None; 2], "plain, whatever a file says of its ends");
    }
    assert_eq!(shown(s.doc()), drawn);
    for _ in 0..3 {
        s.undo().unwrap();
    }
    let added = s.execute("diagram.connect-all", &json!({ "diagram": id(s.doc(), d) })).unwrap().value;
    assert_eq!((&added["added"], shown(s.doc())), (&json!(3), drawn.to_vec()), "the missing ones, and none to a class or a component");
    let first = s.doc().alive().find(|o| s.doc().class_of(*o).ok() == Some(EDGE)).unwrap();
    s.execute("diagram.disconnect", &json!({ "edge": id(s.doc(), first) })).unwrap();
    assert_eq!((shown(s.doc()).len(), drawn.iter().all(|line| s.doc().is_alive(*line))), (3, true), "off the diagram, and still in the model");
}

fn include(st: &mut Store, including: Obj, included: Option<Obj>) -> Obj {
    let i = put(st, including, u::use_case::INCLUDE, u::INCLUDE, "");
    if let Some(included) = included {
        st.set(i, u::include::ADDITION, Value::Ref(included)).unwrap();
    }
    i
}

fn edges_of(s: &mut S, d: &str) -> Vec<[String; 3]> {
    let read = s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value;
    let word = |edge: &Json, key: &str| edge[key].as_str().unwrap_or_default().to_string();
    read["edges"].as_array().unwrap().iter().map(|edge| ["element", "source", "target"].map(|key| word(edge, key))).collect()
}

#[test]
fn an_include_is_drawn_from_the_including_goal_to_the_included_one_and_a_structure_diagram_refuses_it() {
    use archforge_diagram::figure::EndMark;
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let goals = ["Reserve", "Check", "Find"].map(|name| run(&mut s, "uml.use-case.add", json!({ "owner": sales, "name": name })));
    let [reserve, check, _] = &goals;
    let line = run(&mut s, "uml.include.add", json!({ "including": reserve, "included": check }));
    let d = diagram(&mut s, USE_CASE_DIAGRAM, &sales, "Goals");
    let nodes = goals.clone().map(|goal| run(&mut s, "diagram.place", json!({ "diagram": d, "element": goal })));
    let asked = |source: usize, target: usize| json!({ "diagram": d, "element": line, "source": nodes[source], "target": nodes[target] });
    for (source, target, end) in [(1, 0, archforge_engine::End::Source), (2, 1, archforge_engine::End::Source), (0, 2, archforge_engine::End::Target)]
    {
        assert_eq!(refused(&mut s, "diagram.connect", asked(source, target)), Some(Reason::NotAtEnd { end }));
    }
    let edge = run(&mut s, "diagram.connect", asked(0, 1));
    assert_eq!(edges_of(&mut s, &d), [[line.clone(), nodes[0].clone(), nodes[1].clone()]]);
    let figure = UmlNotation.line(s.doc(), at(&s, &line)).unwrap();
    assert_eq!(
        (figure.keyword.as_deref(), figure.dashed, figure.ends.map(|end| end.mark)),
        (Some("«include»"), true, [EndMark::None, EndMark::OpenArrow])
    );
    assert!(matches!(refused(&mut s, "diagram.connect", asked(0, 1)), Some(Reason::ShownAlready { .. })));
    let (_, said) = refused_saying(&mut s, "diagram.label", json!({ "edge": edge, "kind": "name" }));
    assert!(said.ends_with("an include has no text slot \"name\"; it has none"), "{said}");
    run(&mut s, "diagram.disconnect", json!({ "edge": edge }));
    assert!(edges_of(&mut s, &d).is_empty() && s.doc().is_alive(at(&s, &line)), "off the diagram, and still in the model");
    let classes = diagram(&mut s, STRUCTURE_DIAGRAM, &sales, "Parts");
    let notes = ["a", "b"].map(|text| run(&mut s, "diagram.note", json!({ "diagram": classes, "text": text, "x": 20, "y": 20 })));
    let (reason, said) =
        refused_saying(&mut s, "diagram.connect", json!({ "diagram": classes, "element": line, "source": notes[0], "target": notes[1] }));
    assert!(matches!(reason, Some(Reason::NotShown { .. })) && said.ends_with("structure diagram does not connect an include"), "{said}");
    assert_eq!(s.execute("diagram.connect-all", &json!({ "diagram": classes })).unwrap().value["added"], json!(0));
}

#[test]
fn every_include_of_a_file_is_drawn_once_and_one_without_an_end_is_passed_over() {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    let model = u::commands::ensure_root(&mut st).unwrap();
    let sales = put(&mut st, model, u::package::PACKAGED_ELEMENT, PACKAGE, "Sales");
    let [reserve, check] = ["Reserve", "Check"].map(|name| put(&mut st, sales, u::package::PACKAGED_ELEMENT, u::USE_CASE, name));
    let joined = join(&mut st, sales, &[reserve, check]);
    let includes = [(reserve, check), (reserve, check), (check, reserve), (check, check)].map(|(from, to)| include(&mut st, from, Some(to)));
    let broken = include(&mut st, reserve, None);
    let id = |st: &Store, o: Obj| st.uuid(o).unwrap().to_string();
    let (owner, goals, endless) = (id(&st, sales), [reserve, check].map(|o| id(&st, o)), id(&st, broken));
    let mut all: Vec<String> = includes.iter().chain([&joined]).map(|line| id(&st, *line)).collect();
    all.sort();
    let mut s = over(st);
    let d = diagram(&mut s, USE_CASE_DIAGRAM, &owner, "Goals");
    let nodes = goals.map(|goal| run(&mut s, "diagram.place", json!({ "diagram": d, "element": goal })));
    let asked = json!({ "diagram": d, "element": endless, "source": nodes[0], "target": nodes[1] });
    assert_eq!(refused(&mut s, "diagram.connect", asked), Some(Reason::LacksEnd));
    for added in [5, 0] {
        assert_eq!(s.execute("diagram.connect-all", &json!({ "diagram": d })).unwrap().value["added"], json!(added));
        let mut shown: Vec<String> = edges_of(&mut s, &d).into_iter().map(|[element, ..]| element).collect();
        shown.sort();
        assert_eq!(shown, all, "each once, and not the one that lacks its end");
    }
    let grid = archforge_diagram::Grid::build_drawn(s.doc(), &ProjectView::new(ALONE), at(&s, &d));
    assert_eq!(grid.len(), (2, 5));
}

#[test]
fn arrange_shows_an_include_that_goes_past_a_goal() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let goals = ["Reserve", "Check", "Find"].map(|name| run(&mut s, "uml.use-case.add", json!({ "owner": sales, "name": name })));
    let lines = [(0, 1), (1, 2), (0, 2)]
        .map(|(from, to): (usize, usize)| run(&mut s, "uml.include.add", json!({ "including": goals[from], "included": goals[to] })));
    let d = diagram(&mut s, USE_CASE_DIAGRAM, &sales, "Goals");
    let nodes = goals.map(|goal| run(&mut s, "diagram.place", json!({ "diagram": d, "element": goal })));
    run(&mut s, "diagram.connect-all", json!({ "diagram": d }));
    run(&mut s, "diagram.arrange", json!({ "diagram": d }));
    let grid = archforge_diagram::Grid::build_drawn(s.doc(), &ProjectView::new(ALONE), at(&s, &d));
    let [check, line] = [&nodes[1], &lines[2]].map(|id| at(&s, id));
    let edges = s.doc().list(at(&s, &d), archforge_diagram::diagram::EDGE).unwrap();
    let of = |e: &Obj| s.doc().get(*e, archforge_diagram::edge::ELEMENT).unwrap().as_ref();
    let past = edges.iter().filter_map(Value::as_ref).find(|e| of(e) == Some(line)).unwrap();
    let (figure, points) = (grid.outline(check).unwrap(), grid.line(past).unwrap());
    assert!(!runs_through(figure, points), "{points:?} runs behind {figure:?}");
}

fn nearest(line: &[(f64, f64)], other: &[(f64, f64)]) -> f64 {
    let along = |line: &[(f64, f64)]| -> Vec<(f64, f64)> {
        let legs = line
            .windows(2)
            .flat_map(|w| (0..=20).map(|i| f64::from(i) / 20.0).map(|t| (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t)));
        legs.collect()
    };
    let off = |p: (f64, f64)| other.windows(2).map(|w| apart(p, [w[0], w[1]])).fold(f64::INFINITY, f64::min);
    along(line).into_iter().map(off).fold(f64::INFINITY, f64::min)
}

#[test]
fn several_lines_between_two_goals_lie_apart_and_each_is_hit_where_it_lies() {
    use archforge_diagram::{Grid, Hit};
    let lines = |between: usize| {
        let mut st = store(0);
        st.create(archforge_core::MODEL).unwrap();
        let model = u::commands::ensure_root(&mut st).unwrap();
        let sales = put(&mut st, model, u::package::PACKAGED_ELEMENT, PACKAGE, "Sales");
        let goals = ["Reserve", "Check"].map(|name| put(&mut st, sales, u::package::PACKAGED_ELEMENT, u::USE_CASE, name));
        let joined = join(&mut st, sales, &goals);
        let back = include(&mut st, goals[1], Some(goals[0]));
        let more = (2..between).map(|_| include(&mut st, goals[0], Some(goals[1])));
        let lines: Vec<Obj> = [joined, back].into_iter().chain(more).collect();
        let id = |o: Obj| st.uuid(o).unwrap().to_string();
        let (owner, goals) = (id(sales), goals.map(id));
        let mut s = over(st);
        let d = diagram(&mut s, USE_CASE_DIAGRAM, &owner, "Goals");
        let nodes = goals.map(|goal| run(&mut s, "diagram.place", json!({ "diagram": d, "element": goal, "x": 0, "y": 0 })));
        run(&mut s, "diagram.connect-all", json!({ "diagram": d }));
        (s, d, nodes, lines)
    };
    for count in [2, 3, 4] {
        let (mut s, d, nodes, all) = lines(count);
        let view = ProjectView::new(ALONE);
        let mut was = (0, 0);
        for (routing, avoid) in [("straight", false), ("right-angled", false), ("right-angled", true), ("curved", false)] {
            run(&mut s, "diagram.style", json!({ "ids": [d], "routing": routing, "avoid": avoid }));
            let places = [
                (400, 0),
                (400, 30),
                (400, 200),
                (300, 300),
                (20, 300),
                (0, 300),
                (-20, 300),
                (-300, 300),
                (-400, 30),
                (-400, -200),
                (0, -300),
                (300, -300),
            ];
            for (x, y) in places {
                run(&mut s, "diagram.move", json!({ "nodes": [nodes[1]], "dx": x - was.0, "dy": y - was.1 }));
                was = (x, y);
                let st = s.doc();
                let grid = Grid::build_drawn(st, &view, at(&s, &d));
                let drawn: Vec<(Obj, Vec<(f64, f64)>)> = all
                    .iter()
                    .map(|line| archforge_diagram::commands::edges_showing(st, at(&s, &d), *line)[0])
                    .map(|e| (e, grid.line(e).unwrap().to_vec()))
                    .collect();
                let goals = nodes.each_ref().map(|n| grid.outline(at(&s, n)).unwrap().clone());
                for (i, (edge, line)) in drawn.iter().enumerate() {
                    let how = format!("{count} lines, {routing}, avoid {avoid}, {x}, {y}, line {i}: {line:?}");
                    for end in [line[0], line[line.len() - 1]] {
                        assert!(goals.iter().any(|o| gap(o, end) < 0.1), "ends on a curve, {how}");
                    }
                    assert!(goals.iter().all(|o| !runs_through(o, line)), "{how}");
                    for (_, other) in &drawn[i + 1..] {
                        assert!(nearest(line, other) > 1.5 * archforge_diagram::grid::EDGE_TOLERANCE, "apart, {how} and {other:?}");
                    }
                    let (mx, my) = archforge_diagram::grid::middle_of(line);
                    assert!(matches!(grid.hit(mx, my), Some(Hit::Edge(hit)) if hit == *edge), "pressed at its middle, {how}");
                }
            }
        }
    }
}

#[test]
fn no_way_draws_an_association_with_a_component_or_a_class_on_a_use_case_diagram() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let made = [("uml.actor.add", "package"), ("uml.component.add", "package"), ("uml.class.add", "package")];
    let [member, kiosk, desk] = made.map(|(command, owner)| run(&mut s, command, json!({ owner: sales, "name": command })));
    let [lend, pay] =
        [(&sales, "Lend"), (&kiosk, "Pay")].map(|(owner, name)| run(&mut s, "uml.use-case.add", json!({ "owner": owner, "name": name })));
    run(&mut s, "uml.association.add", json!({ "from": member, "to": pay }));
    let d = diagram(&mut s, USE_CASE_DIAGRAM, &sales, "Goals");
    let (tables, junctions) = schema();
    let open = |rows: &rows::Rows| {
        let mut st = store(1 << 32);
        rows::restore(&mut st, rows, &tables, &junctions).unwrap();
        st
    };
    let mut st = open(&saved(s.doc()));
    let of = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let pairs = [[&member, &kiosk], [&kiosk, &lend], [&desk, &member], [&lend, &desk], [&kiosk, &pay]];
    let lines = pairs.map(|pair| {
        let (package, types) = (of(&st, &sales), pair.map(|end| of(&st, end)));
        let line = join(&mut st, package, &types);
        st.uuid(line).unwrap().to_string()
    });
    let mut s = over(st);
    let shown = |s: &mut S| {
        let read = s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value;
        (read["nodes"].as_array().unwrap().len(), read["edges"].as_array().unwrap().len())
    };
    let mut nodes = Vec::new();
    for reopened in [false, true] {
        if reopened {
            s = over(open(&saved(s.doc())));
            assert_eq!(shown(&mut s), (5, 1), "as it was left");
        } else {
            nodes = [&member, &lend, &pay, &kiosk, &desk].map(|o| run(&mut s, "diagram.place", json!({ "diagram": d, "element": o }))).to_vec();
            assert_eq!(shown(&mut s), (5, 0), "an element placed brings no line by command");
        }
        for (line, pair) in lines.iter().flat_map(|line| (0..25).map(move |pair| (line, pair))) {
            let asked = json!({ "diagram": d, "element": line, "source": nodes[pair / 5], "target": nodes[pair % 5] });
            let (reason, said) = refused_saying(&mut s, "diagram.connect", asked);
            assert_eq!(reason, Some(Reason::Participation(ParticipationRule::DrawnBetweenBoth)), "{said}");
            assert!(said.contains("uml.component.add, a component") || said.contains("uml.class.add, a class"), "{said}");
        }
        let added = s.execute("diagram.connect-all", &json!({ "diagram": d })).unwrap().value;
        assert_eq!((&added["added"], shown(&mut s)), (&json!(usize::from(!reopened)), (5, 1)), "the one of Member and Pay alone");
        let st = s.doc();
        let view = ProjectView::new(ALONE);
        assert_eq!(archforge_diagram::Grid::build_drawn(st, &view, at(&s, &d)).len(), (5, 1));
        assert!(lines.iter().all(|l| archforge_diagram::views_of(st, at(&s, l)).1.is_empty() && st.is_alive(at(&s, l))));
    }
}

#[test]
fn a_use_case_diagram_is_never_a_default() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let goals = diagram(&mut s, USE_CASE_DIAGRAM, &sales, "Sales");
    let bindings = |s: &S| archforge_diagram::defaults::bindings(s.doc()).len();
    assert_eq!((bindings(&s), resolve(s.doc(), at(&s, &sales))), (0, Ok(DefaultDiagram::NoDiagramYet)), "no default yet, and no binding written");
    let choose = |s: &S, d: &str| {
        let read = json!({ "history": s.token().history, "revision": s.token().revision });
        json!({ "package": sales, "diagram": d, "expected_revision": read })
    };
    let chosen = choose(&s, &goals);
    let why = Reason::NotA { kind: "UML structure diagram", name: "Sales".into() };
    assert_eq!(refused(&mut s, "uml.package.default.set", chosen), Some(why), "nor chosen as one");
    let classes = diagram(&mut s, STRUCTURE_DIAGRAM, &sales, "Sales");
    let chosen = choose(&s, &goals);
    assert!(matches!(refused(&mut s, "uml.package.default.set", chosen), Some(Reason::NotA { .. })), "nor in its place");
    let kept = choose(&s, &classes);
    s.execute("uml.package.default.set", &kept).expect("a structure diagram is taken the same way");
    assert_eq!(resolve(s.doc(), at(&s, &sales)), Ok(DefaultDiagram::Bound(at(&s, &classes))), "the first structure diagram is");
    diagram(&mut s, USE_CASE_DIAGRAM, &sales, "More goals");
    assert_eq!((bindings(&s), resolve(s.doc(), at(&s, &sales))), (1, Ok(DefaultDiagram::Bound(at(&s, &classes)))), "and stays");
}

#[test]
fn a_use_case_diagram_keeps_its_name_when_its_package_is_renamed() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    diagram(&mut s, USE_CASE_DIAGRAM, &sales, "Sales");
    diagram(&mut s, STRUCTURE_DIAGRAM, &sales, "Sales");
    let names = |s: &S| {
        let st = s.doc();
        let read = |d, p| st.get(d, p).unwrap().as_str().unwrap_or_default().to_string();
        let mut all: Vec<(String, String)> = st
            .alive()
            .filter(|o| st.class_of(*o).ok() == Some(DIAGRAM))
            .map(|d| (read(d, archforge_diagram::diagram::KIND), read(d, archforge_diagram::diagram::NAME)))
            .collect();
        all.sort();
        all
    };
    let pair = |structure: &str, use_case: &str| vec![(STRUCTURE_DIAGRAM.into(), structure.into()), (USE_CASE_DIAGRAM.into(), use_case.into())];
    run(&mut s, "uml.package.rename", json!({ "package": sales, "name": "Orders" }));
    assert_eq!(names(&s), pair("Orders", "Sales"));
    s.undo().unwrap();
    assert_eq!(names(&s), pair("Sales", "Sales"));
}

#[test]
fn a_use_case_diagram_moves_up_when_its_package_is_removed() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let orders = run(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    let returns = run(&mut s, "uml.package.add", json!({ "name": "Returns", "parent": orders }));
    let goals = diagram(&mut s, USE_CASE_DIAGRAM, &returns, "Goals");
    let of = |s: &S| s.doc().get(at(s, &goals), archforge_diagram::diagram::ELEMENT).unwrap().as_ref();
    for gone in [vec![&returns], vec![&orders, &returns]] {
        let to = if gone.len() == 1 { &orders } else { &sales };
        s.execute("element.remove", &json!({ "ids": gone })).unwrap();
        assert_eq!(of(&s), Some(at(&s, to)), "{gone:?}");
        assert_eq!(resolve(s.doc(), at(&s, to)), Ok(DefaultDiagram::NoDiagramYet), "{gone:?}");
        s.undo().unwrap();
        assert_eq!(of(&s), Some(at(&s, &returns)), "{gone:?}: undone");
    }
}

struct Numbers(u64);

impl Numbers {
    fn under(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }
}

fn apart(p: (f64, f64), [a, b]: [(f64, f64); 2]) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t)
}

fn strokes(o: &Outline) -> Vec<[(f64, f64); 2]> {
    use archforge_diagram::figure::{limbs, stick_scale};
    let round = |r: &Rect| -> Vec<[(f64, f64); 2]> {
        let on = |i: u32| {
            let turn = f64::from(i) * std::f64::consts::TAU / 720.0;
            (r.center().0 + r.width / 2.0 * turn.cos(), r.center().1 + r.height / 2.0 * turn.sin())
        };
        (0..720).map(|i| [on(i), on(i + 1)]).collect()
    };
    let edges = |r: &Rect| -> Vec<[(f64, f64); 2]> {
        let [a, b, c, d] = [(r.x, r.y), (r.x + r.width, r.y), (r.x + r.width, r.y + r.height), (r.x, r.y + r.height)];
        vec![[a, b], [b, c], [c, d], [d, a]]
    };
    let mut all = match o.shape {
        Shape::Box => edges(&o.body),
        Shape::Ellipse => round(&o.body),
        Shape::Stick => {
            let drawn = limbs(&o.body, stick_scale(&o.body));
            let mut all = round(&drawn.head);
            all.extend([[drawn.neck, drawn.hip], drawn.hands, [drawn.hip, drawn.feet[0]], [drawn.hip, drawn.feet[1]]]);
            all
        }
    };
    all.extend(o.name.iter().flat_map(edges));
    all
}

fn gap(o: &Outline, p: (f64, f64)) -> f64 {
    strokes(o).into_iter().map(|stroke| apart(p, stroke)).fold(f64::INFINITY, f64::min)
}

fn meet([a, b]: [(f64, f64); 2], [c, d]: [(f64, f64); 2]) -> bool {
    let side = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

fn runs_through(o: &Outline, points: &[(f64, f64)]) -> bool {
    const SHORT: f64 = 0.05;
    let mut legs: Vec<[(f64, f64); 2]> = points.windows(2).map(|w| [w[0], w[1]]).collect();
    let nearer = |a: (f64, f64), b: (f64, f64)| {
        let share = SHORT / (b.0 - a.0).hypot(b.1 - a.1).max(SHORT);
        (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share)
    };
    if let Some(first) = legs.first_mut() {
        first[0] = nearer(first[0], first[1]);
    }
    if let Some(last) = legs.last_mut() {
        last[1] = nearer(last[1], last[0]);
    }
    let drawn = strokes(o);
    legs.iter().any(|leg| drawn.iter().any(|stroke| meet(*leg, *stroke)))
}

fn turns_back(points: &[(f64, f64)]) -> bool {
    points.windows(3).any(|w| {
        let ((ax, ay), (bx, by)) = ((w[1].0 - w[0].0, w[1].1 - w[0].1), (w[2].0 - w[1].0, w[2].1 - w[1].1));
        (ax * by - ay * bx).abs() < 1e-6 && ax * bx + ay * by < 0.0
    })
}

#[test]
fn a_line_between_figures_side_by_side_takes_no_small_step() {
    use archforge_diagram::Grid;
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let d = diagram(&mut s, USE_CASE_DIAGRAM, &sales, "Goals");
    let [member, clerk] = ["Member", "Clerk"].map(|name| run(&mut s, "uml.actor.add", json!({ "package": sales, "name": name })));
    let goal = run(&mut s, "uml.use-case.add", json!({ "owner": sales, "name": "Lend" }));
    let a = run(&mut s, "uml.association.add", json!({ "from": member, "to": goal }));
    run(&mut s, "uml.association.add", json!({ "from": clerk, "to": goal }));
    let place = |s: &mut S, o: &str, x: i32, y: i32| run(s, "diagram.place", json!({ "diagram": d, "element": o, "x": x, "y": y }));
    let (actor, ellipse) = (place(&mut s, &member, 0, 0), place(&mut s, &goal, 0, 0));
    run(&mut s, "diagram.connect-all", json!({ "diagram": d }));
    let view = ProjectView::new(ALONE);
    let (mut level, mut upright, mut was) = (0, 0, (0, 0));
    for alone in [true, false] {
        if !alone {
            place(&mut s, &clerk, -400, 400);
            run(&mut s, "diagram.connect-all", json!({ "diagram": d }));
        }
        for avoid in [true, false] {
            run(&mut s, "diagram.style", json!({ "ids": [d], "routing": "right-angled", "avoid": avoid }));
            for (x, y) in (-60_i32..=60).step_by(4).flat_map(|by| [(300, by), (-380, by), (by - 34, 300), (by - 34, -240)]) {
                run(&mut s, "diagram.move", json!({ "nodes": [ellipse], "dx": x - was.0, "dy": y - was.1 }));
                was = (x, y);
                let st = s.doc();
                let grid = Grid::build_drawn(st, &view, at(&s, &d));
                let line = grid.line(archforge_diagram::commands::edges_showing(st, at(&s, &d), at(&s, &a))[0]).unwrap();
                let [from, to] = [&actor, &ellipse].map(|n| grid.outline(at(&s, n)).unwrap().body);
                let how = format!("alone {alone}, avoid {avoid}, {x}, {y}: {line:?}");
                let steps = line.windows(2).map(|w| (w[0].0 - w[1].0).abs() + (w[0].1 - w[1].1).abs());
                assert!(steps.fold(f64::INFINITY, f64::min) > 12.0, "a small step, {how}");
                let arms = from.y + 32.0;
                if x.abs() > 200 && (to.center().1 - arms).abs() <= 20.0 {
                    level += 1;
                    assert!(line.len() == 2 && (line[0].1 - arms).abs() < 1e-3, "level at the arms, {how}");
                } else if x.abs() < 200 && (to.center().0 - from.center().0).abs() <= 50.0 {
                    upright += 1;
                    assert_eq!(line.len(), 2, "upright, {how}");
                }
            }
        }
    }
    assert!(level > 60 && upright > 120, "{level} level, {upright} upright");
}

#[test]
fn two_lines_end_apart_at_a_use_case_near_the_wide_node_of_an_actor() {
    use archforge_diagram::Grid;
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let d = diagram(&mut s, USE_CASE_DIAGRAM, &sales, "Goals");
    let goal = run(&mut s, "uml.use-case.add", json!({ "owner": sales, "name": "Lend" }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": goal, "x": 160, "y": 127 }));
    let lines = [("Ann", 0, 0), ("Clerk", -200, 300)].map(|(name, x, y)| {
        let actor = run(&mut s, "uml.actor.add", json!({ "package": sales, "name": name }));
        run(&mut s, "diagram.place", json!({ "diagram": d, "element": actor, "x": x, "y": y }));
        run(&mut s, "uml.association.add", json!({ "from": actor, "to": goal }))
    });
    run(&mut s, "diagram.connect-all", json!({ "diagram": d }));
    run(&mut s, "diagram.style", json!({ "ids": [d], "routing": "right-angled", "avoid": false }));
    let grid = Grid::build_drawn(s.doc(), &ProjectView::new(ALONE), at(&s, &d));
    let [ann, clerk] = lines.map(|a| {
        let edge = archforge_diagram::commands::edges_showing(s.doc(), at(&s, &d), at(&s, &a))[0];
        *grid.line(edge).unwrap().last().unwrap()
    });
    assert!(ann.0 < 280.0 && clerk.0 < 280.0 && clerk.1 - ann.1 > 30.0, "both at its left side, apart: {ann:?}, {clerk:?}");
}

fn slid(route: &[(f64, f64)], k: usize, by: f64) -> (bool, f64, Vec<(f64, f64)>) {
    let mut moved = route.to_vec();
    let flat = (moved[k].1 - moved[k + 1].1).abs() < 1e-6;
    for p in &mut moved[k..=k + 1] {
        if flat { p.1 += by } else { p.0 += by }
    }
    let put = if flat { moved[k].1 } else { moved[k].0 };
    (flat, put, if moved.len() == 2 { moved } else { moved[1..moved.len() - 1].to_vec() })
}

fn keeps(from: &Outline, to: &Outline, bends: &[(f64, f64)], line: &[(f64, f64)], how: &str) {
    let (first, last) = (line[0], line[line.len() - 1]);
    for (o, end) in [(from, first), (to, last)] {
        assert!(gap(o, end) <= 4.0 && !runs_through(o, line), "{how}");
    }
    assert!(line.windows(2).all(|w| (w[0].0 - w[1].0).abs() < 1e-6 || (w[0].1 - w[1].1).abs() < 1e-6) && !turns_back(line), "{how}");
    let [room, far] = [from.extent(), to.extent()];
    for bend in bends.iter().filter(|(x, y)| !room.contains(*x, *y) && !far.contains(*x, *y)) {
        assert!(line.windows(2).any(|w| apart(*bend, [w[0], w[1]]) < 1e-3), "the bend {bend:?} is gone, {how}");
    }
    let (level, arms) = ((first.1 - line[1].1).abs() < 1e-6, from.body.y + 32.0);
    if level && (first.1 - arms).abs() <= 3.0 {
        assert!([19.0, -19.0].iter().any(|hand| (first.0 - from.body.center().0 - hand).abs() < 1e-3), "past the hand, {how}");
    }
    let edges = from.name.iter().flat_map(|name| [name.y, name.y + name.height]);
    assert!(!level || edges.into_iter().all(|edge| (first.1 - edge).abs() > 1e-3), "along the edge of the name, {how}");
}

#[test]
fn a_bent_line_stays_where_it_was_put_and_ends_on_the_near_side() {
    use archforge_diagram::{Grid, grid::bounds_of};
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let d = diagram(&mut s, USE_CASE_DIAGRAM, &sales, "Goals");
    let member = run(&mut s, "uml.actor.add", json!({ "package": sales, "name": "Member" }));
    let goal = run(&mut s, "uml.use-case.add", json!({ "owner": sales, "name": "Lend" }));
    let a = run(&mut s, "uml.association.add", json!({ "from": member, "to": goal }));
    let place = |s: &mut S, o: &str| run(s, "diagram.place", json!({ "diagram": d, "element": o, "x": 0, "y": 0 }));
    let (actor, ellipse) = (place(&mut s, &member), place(&mut s, &goal));
    run(&mut s, "diagram.connect-all", json!({ "diagram": d }));
    let edge = {
        let e = archforge_diagram::commands::edges_showing(s.doc(), at(&s, &d), at(&s, &a))[0];
        s.doc().uuid(e).unwrap().to_string()
    };
    let view = ProjectView::new(ALONE);
    let line = |s: &S| Grid::build_drawn(s.doc(), &view, at(s, &d)).line(at(s, &edge)).unwrap().to_vec();
    let bent = |s: &mut S, points: &[(f64, f64)]| {
        let points: Vec<Json> = points.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect();
        run(s, "diagram.route", json!({ "edge": edge, "points": points }));
    };
    let (mut level, mut upright) = (0, 0);
    for avoid in [true, false] {
        run(&mut s, "diagram.style", json!({ "ids": [d], "routing": "right-angled", "avoid": avoid }));
        for (x, y) in [(300, -20), (-400, 10), (-34, -240), (-34, 260), (300, 200), (-400, -220)] {
            let was = bounds_of(s.doc(), at(&s, &ellipse));
            bent(&mut s, &[]);
            run(&mut s, "diagram.move", json!({ "nodes": [ellipse], "dx": f64::from(x) - was.x, "dy": f64::from(y) - was.y }));
            let plain = line(&s);
            for (k, by) in (0..plain.len() - 1).flat_map(|k| (-90..=90).map(move |by| (k, f64::from(by)))) {
                let (flat, put, kept) = slid(&plain, k, by);
                bent(&mut s, &kept);
                let now = line(&s);
                let grid = Grid::build_drawn(s.doc(), &view, at(&s, &d));
                let [from, to] = [&actor, &ellipse].map(|n| grid.outline(at(&s, n)).unwrap().clone());
                let (first, last) = (now[0], now[now.len() - 1]);
                let how = format!("avoid {avoid}, {x}, {y}, leg {k} of {plain:?} by {by}: {now:?}");
                keeps(&from, &to, &kept, &now, &how);
                if by % 6.0 == 0.0 {
                    let k = (k + 1).min(now.len() - 2);
                    for again in [-34.0, -14.0, 10.0, 30.0] {
                        let (_, _, kept) = slid(&now, k, again);
                        bent(&mut s, &kept);
                        let then = line(&s);
                        keeps(&from, &to, &kept, &then, &format!("{how}, then leg {k} by {again}: {then:?}"));
                    }
                }
                if plain.len() > 2 {
                    continue;
                }
                let level_first = (first.1 - now[1].1).abs() < 1e-6;
                assert!(flat || !level_first || first.1 > from.body.y + 4.0, "along the top of the head, {how}");
                let (corner, at, (cx, cy)) = (now[now.len() - 2], to.body, to.body.center());
                let leg = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).abs() + (p.1 - q.1).abs();
                let put_there = kept.iter().any(|bend| leg(*bend, corner) < 1e-3);
                assert!(now.len() == 2 || put_there || leg(corner, last) >= 11.0, "a hook at the curve, {how}");
                let sideways = (last.1 - corner.1).abs() < 1e-6;
                let [off, away] = if sideways { [last.1 - cy, corner.0 - cx] } else { [last.0 - cx, corner.1 - cy] }.map(f64::abs);
                let [half, near] = if sideways { [at.height, at.width] } else { [at.width, at.height] }.map(|long| long / 2.0);
                let dragged = ((if sideways { last.1 } else { last.0 }) - put).abs() < 1e-3;
                assert!(dragged || away < near + 16.5 || off < half - 3.9, "a tangent of the curve, {how}");
                let arms = from.body.y + 32.0;
                if y < -100 {
                    assert!(first.1 <= arms + 1e-3, "through the actor, {how}");
                } else if y > 100 {
                    assert!(first.1 >= from.name[0].y, "through the actor, {how}");
                }
                let (middle, half) = if flat { (to.body.center().1, to.body.height / 2.0) } else { (to.body.center().0, to.body.width / 2.0) };
                if (put - middle).abs() < half - 5.0 {
                    let end = if flat { last.1 } else { last.0 };
                    assert!((end - put).abs() < 1e-3, "a hook at the curve, {how}");
                    if by.abs() <= 19.0 {
                        assert_eq!(now.len(), 2, "straight on, {how}");
                        (level, upright) = (level + usize::from(flat), upright + usize::from(!flat));
                    }
                }
            }
        }
    }
    assert!(level > 120 && upright > 120, "{level} level, {upright} upright");
}

#[test]
fn a_line_ends_at_the_figure_the_name_or_the_curve_however_it_runs() {
    use archforge_diagram::{Grid, NODE, Routing, Way, diagram as on, node, point, style};
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let d = diagram(&mut s, USE_CASE_DIAGRAM, &sales, "Goals");
    let actors = ["Reader", "Clerk"].map(|name| run(&mut s, "uml.actor.add", json!({ "package": sales, "name": name })));
    let goals = ["Lend", "Reserve"].map(|name| run(&mut s, "uml.use-case.add", json!({ "owner": sales, "name": name })));
    for o in actors.iter().chain(&goals) {
        run(&mut s, "diagram.place", json!({ "diagram": d, "element": o }));
    }
    for (actor, goal) in actors.iter().flat_map(|a| goals.iter().map(move |g| (a, g))) {
        run(&mut s, "uml.association.add", json!({ "from": actor, "to": goal }));
    }
    run(&mut s, "diagram.connect-all", json!({ "diagram": d }));
    let (d, actors) = (at(&s, &d), actors.map(|a| at(&s, &a)));
    let (tables, junctions) = schema();
    let mut st = store(1 << 32);
    let ids = |st: &Store, all: Vec<Obj>| -> Vec<Uuid> { all.into_iter().map(|o| st.uuid(o).unwrap()).collect() };
    let [d_id, first, second] = ids(s.doc(), vec![d, actors[0], actors[1]])[..] else { panic!("three") };
    rows::restore(&mut st, &saved(s.doc()), &tables, &junctions).unwrap();
    let [d, first, second] = [d_id, first, second].map(|id| st.by_uuid(id).unwrap());
    let refs = |st: &Store, o: Obj, p: PropId| -> Vec<Obj> { st.list(o, p).unwrap().iter().filter_map(Value::as_ref).collect() };
    let (nodes, lines) = (refs(&st, d, on::NODE), refs(&st, d, on::EDGE));
    assert_eq!((nodes.len(), lines.len(), st.class_of(nodes[0]).unwrap()), (4, 4, NODE));
    let look = st.get(d, on::STYLE).unwrap().as_ref().unwrap();
    let view = ProjectView::new(ALONE);
    let words = ["Member", "of", "the", "Notification", "service", "W", "Bibliotheksbenutzungsordnung", "図書館", "Μέλος"];
    let mut numbers = Numbers(977);
    let mut clear = 0;
    for round in 0..3000 {
        let way = [Way::Straight, Way::RightAngled, Way::Avoiding, Way::Curved][round % 4];
        let routing = match way {
            Way::Straight => Routing::Straight,
            Way::Curved => Routing::Curved,
            _ => Routing::RightAngled,
        };
        st.set(look, style::ROUTING, Value::Enum(routing.index())).unwrap();
        st.set(look, style::AVOID, Value::Bool(way == Way::Avoiding)).unwrap();
        for actor in [first, second] {
            let name: Vec<&str> = (0..1 + numbers.under(6)).map(|_| words[numbers.under(words.len() as u64) as usize]).collect();
            st.set(actor, u::named_element::NAME, Value::str(&name.join(" "))).unwrap();
        }
        for n in &nodes {
            let size = |numbers: &mut Numbers| 20.0 + [numbers.under(30), numbers.under(200), numbers.under(900)][numbers.under(3) as usize] as f64;
            let at = [(node::X, numbers.under(1200) as f64 - 600.0), (node::Y, numbers.under(1200) as f64 - 600.0)];
            for (prop, v) in at.into_iter().chain([(node::WIDTH, size(&mut numbers)), (node::HEIGHT, size(&mut numbers))]) {
                st.set(*n, prop, Value::Real(v)).unwrap();
            }
        }
        for line in &lines {
            for bend in refs(&st, *line, archforge_diagram::edge::WAYPOINT) {
                st.destroy(bend).unwrap();
            }
            for _ in 0..(round / 4 % 3) {
                let bend = st.create(archforge_diagram::POINT).unwrap();
                st.set(bend, point::X, Value::Real(numbers.under(1400) as f64 - 700.0)).unwrap();
                st.set(bend, point::Y, Value::Real(numbers.under(1400) as f64 - 700.0)).unwrap();
                st.push(*line, archforge_diagram::edge::WAYPOINT, Value::Ref(bend)).unwrap();
            }
        }
        let grid = Grid::build_drawn(&st, &view, d);
        for line in &lines {
            let (source, target) = archforge_diagram::drawable(&st, *line).unwrap();
            let [from, to] = [source, target].map(|n| grid.outline(n).unwrap());
            let points = grid.line(*line).unwrap();
            let bends = refs(&st, *line, archforge_diagram::edge::WAYPOINT);
            let bends: Vec<[Value; 2]> = bends.iter().map(|b| [point::X, point::Y].map(|p| st.get(*b, p).unwrap())).collect();
            let said = || format!("{round} {way:?} {bends:?}: {points:?} from {from:?} to {to:?}");
            for (o, end) in [(from, points[0]), (to, points[points.len() - 1])] {
                assert!(gap(o, end) <= 4.0, "{end:?} is {} from what is drawn: {}", gap(o, end), said());
            }
            let square = points.windows(2).all(|w| (w[0].0 - w[1].0).abs() < 1e-6 || (w[0].1 - w[1].1).abs() < 1e-6);
            let aside = !from.extent().intersects(&to.extent());
            if matches!(way, Way::RightAngled | Way::Avoiding) && (aside || !bends.is_empty()) {
                assert!(square && !turns_back(points), "right angles: {}", said());
            }
            if aside {
                clear += 1;
                assert!(!runs_through(from, points) && !runs_through(to, points), "runs through an end of its own: {}", said());
            }
        }
    }
    assert!(clear > 1000, "lines seen whole: {clear}");
}

#[test]
fn a_notes_link_is_taken_wherever_it_is_drawn() {
    use archforge_diagram::grid::exit_point;
    use archforge_diagram::{EDGE, Grid, Hit, NODE, diagram as on, edge, node};
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    let model = u::commands::ensure_root(&mut st).unwrap();
    let [reader, clerk] = ["Reader", "Clerk"].map(|n| put(&mut st, model, u::package::PACKAGED_ELEMENT, ACTOR, n));
    let loan = put(&mut st, model, u::package::PACKAGED_ELEMENT, u::CLASS, "Loan");
    let goal = put(&mut st, model, u::package::PACKAGED_ELEMENT, u::USE_CASE, "Lend a book");
    let d = st.create(DIAGRAM).unwrap();
    st.set(d, on::KIND, Value::str(USE_CASE_DIAGRAM)).unwrap();
    let nodes = [Some(reader), Some(clerk), Some(loan), Some(goal), None].map(|element| {
        let n = st.create(NODE).unwrap();
        if let Some(e) = element {
            st.set(n, node::ELEMENT, Value::Ref(e)).unwrap();
        }
        st.push(d, on::NODE, Value::Ref(n)).unwrap();
        n
    });
    let note = nodes[4];
    let links: Vec<[Obj; 2]> = nodes[..4]
        .iter()
        .map(|n| {
            [[note, *n], [*n, note]].map(|[source, target]| {
                let e = st.create(EDGE).unwrap();
                st.set(e, edge::SOURCE, Value::Ref(source)).unwrap();
                st.set(e, edge::TARGET, Value::Ref(target)).unwrap();
                st.push(d, on::EDGE, Value::Ref(e)).unwrap();
                e
            })
        })
        .collect();
    let view = ProjectView::new(ALONE);
    let words = ["Member", "of", "the", "Notification", "service", "W", "Bibliotheksbenutzungsordnung", "read-only", "図書館", "Клиент", "Μέλος"];
    let mut numbers = Numbers(1073);
    let (mut beside, mut through) = (0, 0);
    for round in 0..2000 {
        for actor in [reader, clerk] {
            let name: Vec<&str> = (0..1 + numbers.under(8)).map(|_| words[numbers.under(words.len() as u64) as usize]).collect();
            st.set(actor, u::named_element::NAME, Value::str(&name.join(["", " "][numbers.under(2) as usize]))).unwrap();
        }
        for n in nodes {
            let part = if numbers.under(4) == 0 { numbers.under(8) as f64 / 8.0 } else { 0.0 };
            let size = |numbers: &mut Numbers| 20.0 + [numbers.under(30), numbers.under(200), numbers.under(500)][numbers.under(3) as usize] as f64;
            let at = [(node::X, numbers.under(600) as f64 - 300.0 + part), (node::Y, numbers.under(600) as f64 - 300.0)];
            for (prop, v) in at.into_iter().chain([(node::WIDTH, size(&mut numbers)), (node::HEIGHT, size(&mut numbers))]) {
                st.set(n, prop, Value::Real(v)).unwrap();
            }
        }
        let grid = Grid::build_drawn(&st, &view, d);
        let of_note = grid.outline(note).unwrap();
        assert_eq!(*of_note, Outline::whole(grid.rect(note).unwrap()));
        assert!(grid.fills(note), "{round}: a note fills its node");
        for (n, [out, back]) in nodes.iter().zip(&links) {
            let (outline, at) = (grid.outline(*n).unwrap(), grid.rect(*n).unwrap());
            assert_eq!(grid.fills(*n), *n == nodes[2], "{round}: a card fills its node, and a figure does not");
            for r in outline.name.iter().chain([&outline.body]) {
                let inside =
                    r.x > at.x - 1e-3 && r.y > at.y - 1e-3 && r.x + r.width < at.x + at.width + 1e-3 && r.y + r.height < at.y + at.height + 1e-3;
                assert!(inside, "{round}: {r:?} in {at:?}");
            }
            for (across, down) in (0..49).map(|i| [i % 7, i / 7].map(|i| 0.01 + 0.98 * f64::from(i) / 6.0)).map(|[x, y]| (x, y)) {
                let in_curve = (2.0 * across - 1.0).hypot(2.0 * down - 1.0) <= 1.0;
                let reached = grid.reaches(*n, at.x + at.width * across, at.y + at.height * down);
                assert_eq!(reached, *n != nodes[3] || in_curve, "{round}: {across}, {down} of {at:?}");
            }
            let [from, to] = *grid.line(*out).unwrap() else { panic!("a straight line") };
            assert_eq!(grid.line(*back).unwrap(), [to, from], "{round}: the same line both ways");
            if grid.fills(*n) {
                assert_eq!(
                    (from, to),
                    (exit_point(&of_note.body, at.center()), exit_point(&at, of_note.body.center())),
                    "{round}: between rectangles"
                );
            }
            for (o, end) in [(of_note, from), (outline, to)] {
                assert!(gap(o, end) <= 4.0, "{round}: {end:?} on {o:?}");
            }
            let clear = !at.intersects(&of_note.body);
            if clear {
                beside += 1;
                through += usize::from(outline.name.iter().any(|line| (to.1 - line.y - line.height).abs() < 1e-6));
            }
            assert!(
                !clear || !runs_through(of_note, &[from, to]) && !runs_through(outline, &[from, to]),
                "{round}: {from:?} to {to:?} runs through {of_note:?} or {outline:?}"
            );
            for i in 1..40 {
                let share = f64::from(i) / 40.0;
                let p = (from.0 + (to.0 - from.0) * share, from.1 + (to.1 - from.1) * share);
                match grid.hit(p.0, p.1).unwrap() {
                    Hit::Node(over) => assert!(grid.outline(over).unwrap().contains(p.0, p.1), "{round}: {p:?} taken by an empty margin"),
                    Hit::Edge(e) => {
                        let line = grid.line(e).unwrap();
                        assert!(e == *out || e == *back || apart(p, [line[0], line[1]]) <= 1e-9, "{round}: {p:?} taken by another line");
                    }
                }
            }
        }
    }
    assert!(beside > 1000 && through > 100, "links seen whole: {beside}, up to a name from below: {through}");
}

#[test]
fn an_actor_without_a_name_is_outlined_by_its_figure() {
    use archforge_diagram::grid::note_link;
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    let model = u::commands::ensure_root(&mut st).unwrap();
    let actor = put(&mut st, model, u::package::PACKAGED_ELEMENT, ACTOR, "");
    let outline = |st: &Store| UmlNotation.outline(st, actor, &Rect::new(0.0, 0.0, 172.0, 107.0)).unwrap();
    let below = Outline::whole(Rect::new(0.0, 400.0, 172.0, 80.0));
    let alone = outline(&st);
    let under = note_link(&below, &alone)[1];
    assert!(
        alone.name.is_empty() && gap(&alone, under) < 0.05 && under.1 > alone.body.y + alone.body.height - 4.0,
        "{under:?} at a foot of {alone:?}"
    );
    st.set(actor, u::named_element::NAME, Value::str("Member")).unwrap();
    let named = outline(&st);
    let [name] = named.name[..] else { panic!("one line: {named:?}") };
    assert_eq!((named.body, note_link(&below, &named)[1]), (alone.body, (86.0, name.y + name.height)));
}
