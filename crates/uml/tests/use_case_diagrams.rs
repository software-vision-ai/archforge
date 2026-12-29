//! UML use case diagrams through the engine (AR-991): what one may be of (AR-992), that it shows actors
//! alone (AR-1073) and draws no line, that it is never a package's default diagram, that it keeps its own name
//! when what it is of is renamed, and which go when an element is removed.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::{DIAGRAM, Notation, ProjectView};
use archforge_engine::{EngineError, Options, Reason, Session};
use archforge_mof::{ClassId, CompositeSlabs, Obj, PropId, Store, Uuid, Value, rows};
use archforge_uml as u;
use archforge_uml::defaults::{DefaultDiagram, resolve};
use archforge_uml::{ACTOR, ALONE, PACKAGE, PROFILE, STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM, UmlNotation, contexts, registry};
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;

type S = Session<Store, ProjectView>;

/// A session over a store holding only the project's Model, its new ids counted on from 0.
fn session() -> S {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    over(st)
}

/// A session over `st`.
fn over(st: Store) -> S {
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// An empty store, its new ids counted on from `n`.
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

/// A new element of `class` named `name` in the list `prop` of `owner`, none for a kind no command
/// makes yet.
fn put(st: &mut Store, owner: Obj, prop: PropId, class: ClassId, name: &str) -> Obj {
    let o = st.create(class).unwrap();
    if !name.is_empty() {
        st.set(o, u::named_element::NAME, Value::str(name)).unwrap();
    }
    st.push(owner, prop, Value::Ref(o)).unwrap();
    o
}

/// The id `cmd` answers with.
fn run(s: &mut S, cmd: &str, p: Json) -> String {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}")).value["id"].as_str().unwrap_or_default().to_string()
}

/// A diagram of `kind` of the package `of`, named `name`.
fn diagram(s: &mut S, kind: &str, of: &str, name: &str) -> String {
    run(s, "diagram.add", json!({ "kind": kind, "element": of, "name": name }))
}

/// The element `id` names.
fn at(s: &S, id: &str) -> Obj {
    s.doc().by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

/// The tables and the junctions of the core, of diagrams and of UML.
fn schema() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(u::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(u::JUNCTIONS).copied().collect(),
    )
}

/// The model as rows.
fn saved(st: &Store) -> rows::Rows {
    let (tables, junctions) = schema();
    rows::snapshot(st, &tables, &junctions).unwrap()
}

/// What the model holds that a refusal must leave alone: its rows, its revision and its last undo
/// step.
fn state(s: &S) -> (rows::Rows, u64, Option<String>) {
    (saved(s.doc()), s.revision(), s.undo_label().map(str::to_string))
}

/// Why `cmd` is refused, with nothing changed.
fn refused(s: &mut S, cmd: &str, p: Json) -> Option<Reason> {
    refused_saying(s, cmd, p).0
}

/// Why `cmd` is refused, typed and in words, with nothing changed.
fn refused_saying(s: &mut S, cmd: &str, p: Json) -> (Option<Reason>, String) {
    let before = state(s);
    let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is not refused") };
    assert!(state(s) == before, "{cmd} {p} left something");
    (error.reason, error.message)
}

/// UML registers the use case diagram after the structure diagram, without types: a type named for
/// one is refused.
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

/// The kinds of element a use case diagram may be of (AR-992).
const CONTEXTS: [ClassId; 10] =
    [u::PACKAGE, u::MODEL, u::CLASS, u::ASSOCIATION_CLASS, u::INTERFACE, u::COMPONENT, u::USE_CASE, u::ACTIVITY, u::INTERACTION, u::STATE_MACHINE];

/// A project another tool made, with what Archforge cannot create yet: under the root an element of
/// every kind a use case diagram may be of, named after its metaclass; a class, an interface, a use
/// case and an activity inside the component; a class nested in the class, an interaction and a state
/// machine it owns, and a use case the class owns whose subject is the component. An actor besides.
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

/// The diagram command takes an element of each kind, wherever the model holds it, one undo step that
/// Undo takes back and Redo brings again; saved and read again, the diagram is of the same element. No
/// element's owner and no use case's subjects change.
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

/// For every element of a project with a use case diagram of each element that can have one, a removal
/// takes the element's own and those of what it takes along at any depth. A package inside another hands
/// its own up, so none goes with it. Undo brings every one back, of the same element.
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
    // A structure diagram of a package is no use case diagram, whatever becomes of it.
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
    // What goes with `ids` removed together; none where the model keeps one of them.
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
    // Two together, in either order: what goes is what goes with each, but a nested package's own goes
    // up past the other.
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

/// Everything else is refused, with nothing changed and a reason to read: it says what the element is
/// and what a diagram may be of. So are the hidden UML library and its metaclasses, a template's
/// parameter and what stands for it, which are classes too, and nothing at all.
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
    // An attribute of a built-in type brings that type into the model.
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

/// The list goes as Models does, a package's own packages before its other elements and each element
/// before what it holds, and an element leads to the nearest one a diagram may be of: a member to its
/// class, a template parameter to its template, a component and the class in it each to itself; what no
/// element of the model holds leads to none.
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

/// A use case diagram shows actors alone and draws no line: a class, a package and an object placed
/// on it and a relationship drawn between two of its notes, of every kind of line UML has, are each
/// refused, saying the diagram does not show them, with nothing changed. A note is added, moved and
/// taken back.
#[test]
fn a_use_case_diagram_shows_actors_and_notes_alone() {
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
    for (element, name) in [(&order, "Order"), (&orders, "Orders"), (&first, "first"), (&sales, "Sales")] {
        let reason = refused(&mut s, "diagram.place", json!({ "diagram": d, "element": element, "x": 0, "y": 0 }));
        assert_eq!(reason, Some(Reason::NotShown { name: name.into() }));
        assert!(!UmlNotation.may_show(s.doc(), at(&s, &d), at(&s, element)), "{name}");
    }
    let [note, other] = ["Ask sales", "Ask support"].map(|text| run(&mut s, "diagram.note", json!({ "diagram": d, "text": text, "x": 20, "y": 20 })));
    for line in &lines {
        let reason = refused(&mut s, "diagram.connect", json!({ "diagram": d, "element": line, "source": note, "target": other }));
        assert!(matches!(reason, Some(Reason::NotShown { .. })), "{line}: {reason:?}");
    }
    for class in s.doc().universe().classes() {
        assert!(!UmlNotation.connects(USE_CASE_DIAGRAM, class), "{class:?}");
        assert_eq!(UmlNotation.shows(USE_CASE_DIAGRAM, class), class == ACTOR, "{class:?}");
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

/// A use case diagram is never a package's default: made first it binds nothing, and the first UML
/// structure diagram made after it is the default; a package that has a default keeps it.
#[test]
fn a_use_case_diagram_is_never_a_default() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let goals = diagram(&mut s, USE_CASE_DIAGRAM, &sales, "Sales");
    let bindings = |s: &S| archforge_diagram::defaults::bindings(s.doc()).len();
    assert_eq!((bindings(&s), resolve(s.doc(), at(&s, &sales))), (0, Ok(DefaultDiagram::NoDiagramYet)), "no default yet, and no binding written");
    // Chosen on the revision read, so that its kind alone is what refuses it.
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

/// A package renamed takes the structure diagram named like it along and leaves the use case
/// diagram's own name, in one undo step.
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

/// Removing a package hands its use case diagrams up to the package around it, or to the first above
/// that stays, one step that Undo takes back. The structure diagram's rule on defaults is not theirs:
/// a package without a structure diagram takes them, and has no default after.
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

/// Whole numbers that look random and are the same each time (splitmix64).
struct Numbers(u64);

impl Numbers {
    /// The next of them under `n`.
    fn under(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }
}

/// How far the point `p` is from the line from `a` to `b`.
fn apart(p: (f64, f64), [a, b]: [(f64, f64); 2]) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t)
}

/// Wherever two actors, a class and a note stand, of any size and name, a link between the note and one of the
/// others is taken at each of its points, or something that is drawn over it there: an outline that holds the
/// point, or a line nearer to it. It is the same line whichever end it starts at, ends on the outline of each, and
/// runs through neither where they stand apart; to the class, which fills its node, it runs as between two
/// rectangles (AR-1073, `case:link-picked-along-its-whole-length`, `case:link-of-cards-unchanged`).
#[test]
fn a_notes_link_is_taken_wherever_it_is_drawn() {
    use archforge_diagram::grid::{Outline, exit_point};
    use archforge_diagram::{EDGE, Grid, Hit, NODE, Rect, diagram as on, edge, node};
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    let model = u::commands::ensure_root(&mut st).unwrap();
    let [reader, clerk] = ["Reader", "Clerk"].map(|n| put(&mut st, model, u::package::PACKAGED_ELEMENT, ACTOR, n));
    let loan = put(&mut st, model, u::package::PACKAGED_ELEMENT, u::CLASS, "Loan");
    let d = st.create(DIAGRAM).unwrap();
    st.set(d, on::KIND, Value::str(USE_CASE_DIAGRAM)).unwrap();
    let nodes = [Some(reader), Some(clerk), Some(loan), None].map(|element| {
        let n = st.create(NODE).unwrap();
        if let Some(e) = element {
            st.set(n, node::ELEMENT, Value::Ref(e)).unwrap();
        }
        st.push(d, on::NODE, Value::Ref(n)).unwrap();
        n
    });
    let note = nodes[3];
    let links: Vec<[Obj; 2]> = nodes[..3]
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
            // Whole units mostly, and among them nodes on one level.
            let part = if numbers.under(4) == 0 { numbers.under(8) as f64 / 8.0 } else { 0.0 };
            let size = |numbers: &mut Numbers| 20.0 + [numbers.under(30), numbers.under(200), numbers.under(500)][numbers.under(3) as usize] as f64;
            let at = [(node::X, numbers.under(600) as f64 - 300.0 + part), (node::Y, numbers.under(600) as f64 - 300.0)];
            for (prop, v) in at.into_iter().chain([(node::WIDTH, size(&mut numbers)), (node::HEIGHT, size(&mut numbers))]) {
                st.set(n, prop, Value::Real(v)).unwrap();
            }
        }
        let grid = Grid::build_drawn(&st, &view, d);
        let within = |o: &Outline, by: f64, (x, y): (f64, f64)| {
            let grown = |r: &Rect| Rect::new(r.x - by, r.y - by, r.width + 2.0 * by, r.height + 2.0 * by);
            o.name.iter().chain([&o.body]).any(|r| r.width + by > 0.0 && r.height + by > 0.0 && grown(r).contains(x, y))
        };
        let of_note = grid.outline(note).unwrap();
        assert_eq!(*of_note, Outline::whole(grid.rect(note).unwrap()));
        assert!(grid.fills(note), "{round}: a note fills its node");
        for (n, [out, back]) in nodes.iter().zip(&links) {
            let (outline, at) = (grid.outline(*n).unwrap(), grid.rect(*n).unwrap());
            assert_eq!(grid.fills(*n), outline.name.is_empty(), "{round}: a card fills its node, and a figure over its name does not");
            for r in outline.name.iter().chain([&outline.body]) {
                let inside =
                    r.x > at.x - 1e-3 && r.y > at.y - 1e-3 && r.x + r.width < at.x + at.width + 1e-3 && r.y + r.height < at.y + at.height + 1e-3;
                assert!(inside, "{round}: {r:?} in {at:?}");
            }
            let [from, to] = *grid.line(*out).unwrap() else { panic!("a straight line") };
            assert_eq!(grid.line(*back).unwrap(), [to, from], "{round}: the same line both ways");
            if outline.name.is_empty() {
                assert_eq!(
                    (from, to),
                    (exit_point(&of_note.body, at.center()), exit_point(&at, of_note.body.center())),
                    "{round}: between rectangles"
                );
            }
            for (o, end) in [(of_note, from), (outline, to)] {
                assert!(within(o, 1e-6, end) && !within(o, -1e-6, end), "{round}: {end:?} on {o:?}");
            }
            let clear = !at.intersects(&of_note.body);
            if clear {
                beside += 1;
                through += usize::from(outline.name.iter().any(|line| (to.1 - line.y - line.height).abs() < 1e-6));
            }
            for i in 1..40 {
                let share = f64::from(i) / 40.0;
                let p = (from.0 + (to.0 - from.0) * share, from.1 + (to.1 - from.1) * share);
                assert!(!clear || !within(of_note, -1e-6, p) && !within(outline, -1e-6, p), "{round}: {p:?} runs through an end of its own");
                match grid.hit(p.0, p.1).unwrap() {
                    Hit::Node(over) => assert!(within(grid.outline(over).unwrap(), 0.0, p), "{round}: {p:?} taken by an empty margin"),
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

/// An actor without a name, which no command makes, is its figure alone: a note's link from below ends at its
/// feet, and not at a name that nobody sees.
#[test]
fn an_actor_without_a_name_is_outlined_by_its_figure() {
    use archforge_diagram::Rect;
    use archforge_diagram::grid::{Outline, note_link};
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    let model = u::commands::ensure_root(&mut st).unwrap();
    let actor = put(&mut st, model, u::package::PACKAGED_ELEMENT, ACTOR, "");
    let outline = |st: &Store| UmlNotation.outline(st, actor, &Rect::new(0.0, 0.0, 172.0, 107.0)).unwrap();
    let below = Outline::whole(Rect::new(0.0, 400.0, 172.0, 80.0));
    let alone = outline(&st);
    assert_eq!((&alone.name, note_link(&below, &alone)[1]), (&vec![], (86.0, alone.body.y + alone.body.height)));
    st.set(actor, u::named_element::NAME, Value::str("Member")).unwrap();
    let named = outline(&st);
    let [name] = named.name[..] else { panic!("one line: {named:?}") };
    assert_eq!((named.body, note_link(&below, &named)[1]), (alone.body, (86.0, name.y + name.height)));
}
