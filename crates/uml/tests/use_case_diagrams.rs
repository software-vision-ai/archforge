//! UML use case diagrams through the engine (AR-991): what one may be of, that it shows no element
//! and draws no line, that it is never a package's default diagram, and that it keeps its own name
//! when its package is renamed.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::{DIAGRAM, Notation, ProjectView};
use archforge_engine::{EngineError, Options, Reason, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid};
use archforge_uml::defaults::{DefaultDiagram, resolve};
use archforge_uml::{ALONE, PACKAGE, PROFILE, STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM, UmlNotation, registry};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

/// A session over a store holding only the project's Model, its new ids counted on from 0.
fn session() -> S {
    let mut n = 0u64;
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
    let mut st = Store::new(universe, Box::new(slabs), ids);
    st.create(archforge_core::MODEL).unwrap();
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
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

/// What the model holds that a refusal must leave alone: its rows, its revision and its last undo
/// step.
fn state(s: &S) -> (archforge_mof::rows::Rows, u64, Option<String>) {
    let tables: Vec<_> = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect();
    let junctions: Vec<_> = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect();
    (archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap(), s.revision(), s.undo_label().map(str::to_string))
}

/// Why `cmd` is refused, with nothing changed.
fn refused(s: &mut S, cmd: &str, p: Json) -> Option<Reason> {
    let before = state(s);
    let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is not refused") };
    assert!(state(s) == before, "{cmd} {p} left something");
    error.reason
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

/// A use case diagram is of a package, the root package among them; of a class, of a profile and of
/// nothing it is refused, and a kind UML does not draw is of nothing.
#[test]
fn a_use_case_diagram_is_of_a_package() {
    let mut s = session();
    let root = run(&mut s, "uml.model.root", json!({}));
    let order = run(&mut s, "uml.class.add", json!({ "package": root, "name": "Order" }));
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Persistence" }));
    for of in [&order, &profile] {
        let reason = refused(&mut s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": of, "name": "Goals" }));
        assert!(matches!(reason, Some(Reason::NotA { .. })), "{reason:?}");
    }
    let reason = refused(&mut s, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "name": "Goals" }));
    assert!(matches!(reason, Some(Reason::IdEmpty { .. })), "{reason:?}");
    diagram(&mut s, USE_CASE_DIAGRAM, &root, "Goals");
    assert!(!UmlNotation.is_of("uml.none", PACKAGE) && !UmlNotation.is_of(USE_CASE_DIAGRAM, PROFILE));
}

/// A use case diagram shows no element and draws no line: a class, a package and an object placed
/// on it and a relationship drawn between two of its notes, of every kind of line UML has, are each
/// refused, saying the diagram does not show them, with nothing changed. A note is added, moved and
/// taken back.
#[test]
fn a_use_case_diagram_holds_notes_alone() {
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
        assert!(!UmlNotation.connects(USE_CASE_DIAGRAM, class) && !UmlNotation.shows(USE_CASE_DIAGRAM, class), "{class:?}");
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
