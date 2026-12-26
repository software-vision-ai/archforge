//! Relating packages through the engine (AR-589): a package imports another publicly or privately,
//! the import held by the importing package with its visibility, as one undo step; every wrong end,
//! a package importing itself, a visibility that is no import's and a stale revision refused with
//! nothing changed and no undo step; imports saved as rows and read back; kept apart from the
//! classifier relationships; drawn on a structure diagram as dashed open arrows labelled «import»
//! or «access», once each (AR-591), as merges are, labelled «merge» (AR-612); imports removed alone or with their packages, counted, as one
//! undo step, their lines going with them, while a line removed keeps its import (AR-592); an
//! import added again between the same two packages reused rather than repeated (AR-602), and with
//! a diagram and two of its nodes its line drawn there or the one shown selected, as a merge's is
//! (AR-870), its validation the same with a diagram or without; the sweep. A
//! merge added or changed has every merge rule checked (AR-627): a known violation refused naming
//! the rule and the elements, a check past its limits refused, each with nothing recorded; one not
//! fully verified stored with its total and first page; a merge reused answered with its stored
//! violations. Every finding of a merge listed a page at a time (AR-628), continuing from the
//! cursor a merge's answer, a change or a conversion gives; a page size outside 1 to 100, a cursor
//! read before a change or in another session, a malformed one and another merge's refused.
//! Every merge rule group found through the merge command, the same in either store order, and a
//! diamond's shared package brought once, through Undo, Redo and reading back (AR-635).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::testing::sweep_with;
use archforge_engine::{End, EngineError, Options, Reason, Session};
use archforge_mof::{CompositeSlabs, Store, Uuid, Value};
use archforge_uml::{ALONE, PACKAGE_IMPORT, PACKAGE_MERGE, namespace, package_import, registry};
use serde_json::{Value as Json, json};
type S = Session<Store, ProjectView>;

/// A store over the core, the diagrams and UML, its ids counted up from `start` so two stores never
/// share one.
fn store(start: u64) -> Store {
    let mut n: u64 = start;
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

/// A session over `st`.
fn over(st: Store) -> S {
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// A session over a store with the project's Model.
fn session() -> S {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    over(st)
}

/// Runs `cmd`, which must succeed, and gives the id it made or named.
fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

/// The tables and junctions of the core, the diagrams and UML, as a project stores them.
fn tables() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect(),
    )
}

/// The session's model as the rows it would save.
fn snapshot(s: &S) -> String {
    let (tables, junctions) = tables();
    format!("{:?}", archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap())
}

/// The session's model as the rows it would save, its revision and its undo step's name.
fn state(s: &S) -> (String, archforge_engine::Revision, Option<String>) {
    (snapshot(s), s.token(), s.undo_label().map(str::to_string))
}

/// The revision `s` is at, as `expected_revision` takes it.
fn token(s: &S) -> Json {
    let at = s.token();
    json!({ "history": at.history, "revision": at.revision })
}

/// The element with the id `id`.
fn obj(s: &S, id: &str) -> archforge_mof::Obj {
    s.doc().by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

/// The parameters of `uml.package-import.add` from `importing` to `imported` with `visibility`, on
/// the revision `s` is at.
fn import(s: &S, importing: &str, imported: &str, visibility: &str) -> Json {
    json!({ "importing_package": importing, "imported_package": imported, "visibility": visibility, "expected_revision": token(s) })
}

/// Imports `imported` into `importing` with `visibility`, which must succeed, and gives the import's id.
fn add(s: &mut S, importing: &str, imported: &str, visibility: &str) -> String {
    let p = import(s, importing, imported, visibility);
    run(s, "uml.package-import.add", p)
}

/// What the import `i` holds: the package that holds it and under which property, its importing
/// namespace, its imported package and its visibility's index.
fn stored(s: &S, i: archforge_mof::Obj) -> (Option<(archforge_mof::Obj, archforge_mof::PropId)>, Value, Value, Value) {
    let st = s.doc();
    (
        st.container(i).unwrap(),
        st.get(i, package_import::IMPORTING_NAMESPACE).unwrap(),
        st.get(i, package_import::IMPORTED_PACKAGE).unwrap(),
        st.get(i, package_import::VISIBILITY).unwrap(),
    )
}

/// A public and a private import are each held by their importing package, naming the imported
/// package, with their visibility stored and answered; each is one undo step named for the command,
/// the new import selected: Undo takes it away and leaves the rows as before, Redo brings it back
/// as it was.
#[test]
fn a_public_and_a_private_import_are_held_by_the_importer_as_one_undo_step_each() {
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    for (importing, imported, visibility, index) in [(&sales, &shared, "public", 0), (&billing, &sales, "private", 1)] {
        let before = snapshot(&s);
        let p = import(&s, importing, imported, visibility);
        let out = s.execute("uml.package-import.add", &p).unwrap().value;
        let id = out["id"].as_str().unwrap().to_string();
        assert_eq!(
            out,
            json!({
                "id": id,
                "importing_package": importing,
                "imported_package": imported,
                "visibility": visibility,
                "outcome": "created",
                "candidates": [],
            }),
            "{visibility}: its id, ends and visibility, added"
        );
        let (i, importer, target) = (obj(&s, &id), obj(&s, importing), obj(&s, imported));
        assert_eq!(s.doc().class_of(i).unwrap(), PACKAGE_IMPORT);
        let held = (Some((importer, namespace::PACKAGE_IMPORT)), Value::Ref(importer), Value::Ref(target), Value::Enum(index));
        assert_eq!(stored(&s, i), held, "{visibility}: held by the importer, naming the imported package");
        assert_eq!(s.view().selection, vec![i], "{visibility}: the new import selected");
        assert_eq!(s.undo_label(), Some("Add package import"), "{visibility}: one step, named for the command");
        let after = snapshot(&s);
        s.undo().unwrap();
        assert!(!s.doc().is_alive(i), "{visibility}: Undo takes the import away");
        assert_eq!(snapshot(&s), before, "{visibility}: undone, the rows are as before");
        s.redo().unwrap();
        assert_eq!((snapshot(&s), stored(&s, i)), (after, held), "{visibility}: redone, as it was");
    }
}

/// Every wrong end is refused, typed as the dependency's are: a class, a profile or a diagram at
/// either end as the wrong end, UML's own library and a metaclass as UML's own; a package importing
/// itself is refused as `Itself`; a removed package, an id of nothing and a package outside the
/// model are refused as for a dependency, naming the parameter. A visibility that is no import's,
/// protected or package, is no choice of the parameter. Nothing changes and no undo step is
/// recorded.
#[test]
fn every_wrong_end_a_self_import_and_another_visibility_are_refused_with_nothing_recorded() {
    let mut s = session();
    let [sales, shared, gone] = ["Sales", "Shared", "Gone"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let diagram = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Persistence" }));
    let entity = run(&mut s, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    let metaclass = s.doc().uuid(archforge_uml::profiles::extensions(s.doc(), obj(&s, &entity))[0].metaclass).unwrap().to_string();
    let library = s.doc().uuid(archforge_uml::profiles::library(s.doc()).unwrap()).unwrap().to_string();
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    let wrong = |end, kind| Some(Reason::WrongEnd { relationship: "package import", end, kind });
    let cases = [
        (order.as_str(), shared.as_str(), "importing_package", wrong(End::Source, "class"), "a package import here joins packages only"),
        (sales.as_str(), order.as_str(), "imported_package", wrong(End::Target, "class"), "is a class"),
        (profile.as_str(), shared.as_str(), "importing_package", wrong(End::Source, "profile"), "is a profile"),
        (sales.as_str(), profile.as_str(), "imported_package", wrong(End::Target, "profile"), "is a profile"),
        (sales.as_str(), diagram.as_str(), "imported_package", wrong(End::Target, "element"), "joins packages only"),
        (library.as_str(), shared.as_str(), "importing_package", Some(Reason::UmlOwn { metaclass: None }), ""),
        (sales.as_str(), metaclass.as_str(), "imported_package", Some(Reason::UmlOwn { metaclass: Some("Class".into()) }), ""),
        (sales.as_str(), sales.as_str(), "imported_package", Some(Reason::Itself { relationship: "package import", kind: "package" }), "itself"),
        (gone.as_str(), shared.as_str(), "importing_package", Some(Reason::NoElement { id: gone.clone() }), "there is no element"),
        (sales.as_str(), "nope", "imported_package", None, "is not an id"),
    ];
    for (importing, imported, key, want, said) in cases {
        let before = state(&s);
        let p = import(&s, importing, imported, "public");
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-import.add", &p) else { panic!("{p} is refused") };
        assert_eq!((error.key.as_deref(), &error.reason), (Some(key), &want), "{p}: {}", error.message);
        assert!(error.message.contains(said), "{p}: {}", error.message);
        assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
    }
    for visibility in ["protected", "package", "Public"] {
        let before = state(&s);
        let p = import(&s, &sales, &shared, visibility);
        let refused = s.execute("uml.package-import.add", &p);
        assert!(
            matches!(&refused, Err(EngineError::NotAChoice { key, choices }) if key == "visibility" && *choices == ["public", "private"]),
            "{visibility}: {refused:?}"
        );
        assert_eq!(state(&s), before, "{visibility}: nothing changed and no undo step");
    }
    // A package outside the project's model, as a loaded document may hold it, at either end.
    let mut st = store(1000);
    let model = st.create(archforge_core::MODEL).unwrap();
    let [inside, stray] = [(); 2].map(|_| st.create(archforge_uml::PACKAGE).unwrap());
    st.push(model, archforge_core::model::MEMBER, Value::Ref(inside)).unwrap();
    let [inside, stray] = [inside, stray].map(|o| st.uuid(o).unwrap().to_string());
    let mut s = over(st);
    for (importing, imported, key) in [(&inside, &stray, "imported_package"), (&stray, &inside, "importing_package")] {
        let before = state(&s);
        let p = import(&s, importing, imported, "private");
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-import.add", &p) else { panic!("{p} is refused") };
        assert_eq!(error.key.as_deref(), Some(key), "{p}");
        assert!(error.message.ends_with("is outside this project's model; a package import here joins elements of one model"), "{}", error.message);
        assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
    }
}

/// A template parameter's classifier, the `element` `uml.template-parameter.add` answers, of every
/// kind a parameter takes, is refused at either end of an import as the wrong end, typed with the
/// kind "template parameter", in the sentence every wrong end has, with nothing changed and no
/// undo step.
#[test]
fn a_template_parameter_s_classifier_at_either_end_is_refused_as_the_wrong_end() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let holder = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Box" }));
    for (i, kind) in ["class", "interface", "data-type", "enumeration", "primitive-type"].into_iter().enumerate() {
        let name = format!("T{i}");
        let p = json!({ "classifier": holder, "name": name, "kind": kind });
        let out = s.execute("uml.template-parameter.add", &p).unwrap_or_else(|e| panic!("{p}: {e}"));
        let element = out.value["element"].as_str().unwrap().to_string();
        for (importing, imported, key, end) in [
            (element.as_str(), sales.as_str(), "importing_package", End::Source),
            (sales.as_str(), element.as_str(), "imported_package", End::Target),
        ] {
            let before = state(&s);
            let p = import(&s, importing, imported, "public");
            let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-import.add", &p) else { panic!("{p} is refused") };
            let want = Reason::WrongEnd { relationship: "package import", end, kind: "template parameter" };
            assert_eq!((error.key.as_deref(), error.reason), (Some(key), Some(want)), "{kind} {p}: {}", error.message);
            let said = format!("{element} is the template parameter {name} of Box; a package import here joins packages only");
            assert_eq!(error.message, said, "{kind} {p}");
            assert_eq!(state(&s), before, "{kind} {p}: nothing changed and no undo step");
        }
    }
}

/// An import is made only on the revision its caller read: another revision, or none, is refused
/// as stale before its ends are looked at, with nothing changed and no undo step; on the revision
/// read it is made.
#[test]
fn an_import_on_another_revision_or_none_is_refused_as_stale() {
    let mut s = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let read = token(&s);
    run(&mut s, "uml.package.add", json!({ "name": "Billing" }));
    let current = s.token();
    let stale = Some(archforge_engine::Revision { history: read["history"].as_u64().unwrap(), revision: read["revision"].as_u64().unwrap() });
    for (revision, expected) in [(read, stale), (Json::Null, None)] {
        let before = state(&s);
        // An unknown imported package too: the revision is what is refused.
        let p = json!({ "importing_package": sales, "imported_package": "nope", "visibility": "public", "expected_revision": revision });
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-import.add", &p) else { panic!("{p} is refused") };
        assert_eq!(error.key.as_deref(), Some("expected_revision"), "{p}");
        assert_eq!(error.reason, Some(Reason::StaleRevision { expected, current }), "{p}");
        assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
    }
    let p = import(&s, &sales, &shared, "public");
    assert!(s.execute("uml.package-import.add", &p).is_ok(), "on the revision read");
}

/// Imports saved as rows and read back are the same imports: each held by its importing package,
/// naming its imported package, with its visibility, and the rows the same.
#[test]
fn imports_come_back_from_their_rows_with_their_ends_and_visibility() {
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let public = add(&mut s, &sales, &shared, "public");
    let private = add(&mut s, &billing, &shared, "private");
    let (tables, junctions) = tables();
    let rows = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(1000);
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    let back = over(st);
    assert_eq!(snapshot(&back), snapshot(&s), "the same rows");
    for (i, importing, visibility) in [(&public, &sales, 0), (&private, &billing, 1)] {
        let importer = obj(&back, importing);
        let held = (Some((importer, namespace::PACKAGE_IMPORT)), Value::Ref(importer), Value::Ref(obj(&back, &shared)), Value::Enum(visibility));
        assert_eq!(stored(&back, obj(&back, i)), held, "{i}");
    }
}

/// Imports, and merges (AR-612), are package relationships, not among the classifier ones:
/// `uml.relationship.reconnect` takes no import, with nothing changed.
#[test]
fn imports_are_package_relationships_and_reconnect_takes_none() {
    assert_eq!(archforge_uml::PACKAGE_RELATIONSHIPS, [PACKAGE_IMPORT, PACKAGE_MERGE]);
    assert!(archforge_uml::PACKAGE_RELATIONSHIPS.iter().all(|c| !archforge_uml::is_relationship(*c)), "kept apart");
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let i = add(&mut s, &sales, &shared, "public");
    let before = state(&s);
    let p = json!({ "relationship": i, "end": "target", "class": billing, "expected_revision": token(&s) });
    let Err(EngineError::Failed { error, .. }) = s.execute("uml.relationship.reconnect", &p) else { panic!("{p} is refused") };
    assert_eq!(error.key.as_deref(), Some("relationship"), "{}", error.message);
    assert_eq!(state(&s), before, "nothing changed and no undo step");
}

/// Removes `ids` through `element.remove`, which must succeed, and gives its answer: every object
/// that went is counted; one Undo brings the rows back as they were, every id and every import's
/// ends among them, Redo takes them away again, and the removal made again answers the same.
fn removal(s: &mut S, ids: &[&str]) -> Json {
    let p = json!({ "ids": ids });
    let (before, live) = (snapshot(s), s.doc().alive().count());
    let answer = s.execute("element.remove", &p).unwrap_or_else(|e| panic!("{p}: {e}")).value;
    let after = snapshot(s);
    assert_eq!(answer["removed"], json!(live - s.doc().alive().count()), "every object that went is counted: {answer}");
    s.undo().unwrap();
    assert_eq!(snapshot(s), before, "{p}: one Undo brings everything back");
    s.redo().unwrap();
    assert_eq!(snapshot(s), after, "{p}: redone");
    s.undo().unwrap();
    assert_eq!(s.execute("element.remove", &p).unwrap().value, answer, "{p}: the same answer after Undo and Redo");
    answer
}

/// What a removal's answer counts: the elements and diagrams handed up, the bindings and the
/// relationships that went.
fn counts(answer: &Json) -> (u64, u64, u64, u64) {
    let n = |key: &str| answer[key].as_u64().unwrap_or_else(|| panic!("{key} in {answer}"));
    (n("moved_elements"), n("moved_diagrams"), n("bindings"), n("relationships"))
}

/// The relationships removing `ids` takes along beside those named, as the delete dialog counts them.
fn going(s: &mut S, ids: &[&str]) -> usize {
    let named = ids.iter().filter(|id| archforge_uml::commands::is_a_relationship(s.doc(), obj(s, id))).count();
    let took = s.execute("element.remove", &json!({ "ids": ids })).unwrap().value["relationships"].as_u64().unwrap();
    s.undo().unwrap();
    took as usize - named
}

/// Whether the element under `id` is in the model.
fn alive(s: &S, id: &str) -> bool {
    s.doc().by_uuid(Uuid::parse(id).unwrap()).is_some_and(|o| s.doc().is_alive(o))
}

/// The element holding the element under `id`.
fn holder(s: &S, id: &str) -> Option<archforge_mof::Obj> {
    s.doc().container(obj(s, id)).unwrap().map(|(o, _)| o)
}

/// The session's model saved as rows and read back into a store of its own.
fn read_back(s: &S) -> Store {
    let (tables, junctions) = tables();
    let rows = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(5000);
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    st
}

/// A session over the session's model saved as rows and read back.
fn reread(s: &S) -> S {
    over(read_back(s))
}

/// An import of `imported` held by `importing` with the visibility at `index`, as a loaded
/// document may hold one.
fn importing(st: &mut Store, importing: archforge_mof::Obj, imported: archforge_mof::Obj, index: u32) -> archforge_mof::Obj {
    let i = st.create(PACKAGE_IMPORT).unwrap();
    st.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).unwrap();
    st.set(i, package_import::VISIBILITY, Value::Enum(index)).unwrap();
    st.push(importing, namespace::PACKAGE_IMPORT, Value::Ref(i)).unwrap();
    i
}

/// An import removed alone goes alone: both its packages, their classes and another import of the
/// same package stay where they were, unchanged. It counts as the one relationship that went, and
/// takes no other along. One Undo brings it back with its id, held by its importing package, naming
/// its imported package, with its visibility; the rows read back are the rows (AR-592).
#[test]
fn an_import_removed_alone_leaves_both_packages_and_their_members() {
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let money = run(&mut s, "uml.class.add", json!({ "package": shared, "name": "Money" }));
    let public = add(&mut s, &sales, &shared, "public");
    let private = add(&mut s, &billing, &shared, "private");
    let (was, other) = (stored(&s, obj(&s, &public)), stored(&s, obj(&s, &private)));
    assert_eq!(going(&mut s, &[&public]), 0, "named, it takes no other relationship along");
    let answer = removal(&mut s, &[&public]);
    assert_eq!(counts(&answer), (0, 0, 0, 1), "{answer}");
    assert!(!alive(&s, &public), "the import went");
    for kept in [&sales, &shared, &billing, &order, &money, &private] {
        assert!(alive(&s, kept), "{kept} stays");
    }
    assert_eq!((holder(&s, &order), holder(&s, &money)), (Some(obj(&s, &sales)), Some(obj(&s, &shared))), "the members stay where they were");
    assert_eq!(stored(&s, obj(&s, &private)), other, "the other import is unchanged");
    assert_eq!(snapshot(&reread(&s)), snapshot(&s), "the rows read back are the rows");
    s.undo().unwrap();
    assert_eq!(stored(&s, obj(&s, &public)), was, "undone, it is back with its id and its ends");
}

/// A package that goes takes along, in the same step, the imports it holds and the imports of it,
/// never moving an end onto another package, and an import elsewhere stays unchanged: Sales, the
/// importing package, goes with its import of Shared and Billing's import of it, its class handed
/// up; Shared, the imported package, goes with both imports of it, which no longer leaves one
/// naming nothing. Named beside its package, an import goes once and counts once. The counts are
/// those the delete dialog says before; each is one undo step bringing back every id and end, and
/// the rows read back are the rows (AR-592).
#[test]
fn a_package_removed_takes_its_imports_and_the_imports_of_it_along_never_retargeted() {
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let root = holder(&s, &sales);
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let own = add(&mut s, &sales, &shared, "public");
    let of_sales = add(&mut s, &billing, &sales, "private");
    let elsewhere = add(&mut s, &billing, &shared, "public");
    let (ends, was) = (stored(&s, obj(&s, &elsewhere)), snapshot(&s));
    // The importing package.
    assert_eq!(going(&mut s, &[&sales]), 2);
    let answer = removal(&mut s, &[&sales]);
    assert_eq!(counts(&answer), (1, 0, 0, 2), "{answer}");
    assert!(!alive(&s, &sales) && !alive(&s, &own) && !alive(&s, &of_sales), "Sales went with its import and the import of it");
    assert_eq!(holder(&s, &order), root, "its class is handed up");
    assert_eq!(stored(&s, obj(&s, &elsewhere)), ends, "the import elsewhere is unchanged");
    assert_eq!(snapshot(&reread(&s)), snapshot(&s), "the rows read back are the rows");
    s.undo().unwrap();
    assert_eq!(snapshot(&s), was);
    // The imported package.
    assert_eq!(going(&mut s, &[&shared]), 2);
    let answer = removal(&mut s, &[&shared]);
    assert_eq!(counts(&answer), (0, 0, 0, 2), "{answer}");
    assert!(!alive(&s, &shared) && !alive(&s, &own) && !alive(&s, &elsewhere), "Shared went with both imports of it");
    assert!(alive(&s, &sales) && alive(&s, &billing) && alive(&s, &order) && alive(&s, &of_sales), "the importing packages stay");
    assert_eq!(snapshot(&reread(&s)), snapshot(&s), "the rows read back are the rows");
    s.undo().unwrap();
    // Named beside its package, an import goes once, counted once.
    assert_eq!(going(&mut s, &[&shared, &own]), 1);
    assert_eq!(counts(&removal(&mut s, &[&shared, &own])), (0, 0, 0, 2));
    s.undo().unwrap();
    assert_eq!(snapshot(&s), was);
}

/// A package with no parent, as a loaded document may hold, takes along the imports at it and at
/// every package within it, wherever they are held: one of the package within from a package
/// outside, one the package within holds, and one of the package itself; an import between two
/// packages that stay stays. Counted, those the delete dialog says, and one undo step (AR-592).
#[test]
fn a_package_with_no_parent_takes_the_imports_at_every_package_within_it_along() {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    let [top, other] = [(); 2].map(|_| st.create(archforge_uml::PACKAGE).unwrap());
    for p in [top, other] {
        st.push(model, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
    }
    let [inner, kept] = [top, other].map(|owner| {
        let p = st.create(archforge_uml::PACKAGE).unwrap();
        st.push(owner, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(p)).unwrap();
        p
    });
    let on_inner = importing(&mut st, other, inner, 0);
    let from_inner = importing(&mut st, inner, other, 1);
    let on_top = importing(&mut st, other, top, 0);
    let stays = importing(&mut st, other, kept, 1);
    let ids = [top, inner, other, kept, on_inner, from_inner, on_top, stays].map(|o| st.uuid(o).unwrap().to_string());
    let [top, inner, other, kept, on_inner, from_inner, on_top, stays] = ids.each_ref().map(String::as_str);
    let mut s = over(st);
    let ends = stored(&s, obj(&s, stays));
    assert_eq!(going(&mut s, &[top]), 3, "every import at it and within it");
    let answer = removal(&mut s, &[top]);
    assert_eq!(counts(&answer), (0, 0, 0, 3), "{answer}");
    for gone in [top, inner, on_inner, from_inner, on_top] {
        assert!(!alive(&s, gone), "{gone} went");
    }
    assert!(alive(&s, other) && alive(&s, kept), "the packages outside stay");
    assert_eq!(stored(&s, obj(&s, stays)), ends, "the import between them is unchanged");
}

/// A profile is a package too, so the imports and dependencies at it go with it: one a loaded
/// document holds of the profile by Sales, and Sales's dependency on it, go with the profile, never
/// left naming nothing, as does the import of Shared the profile holds; Sales and Shared stay,
/// unchanged. Counted, those the delete dialog says, as one undo step bringing back every id and
/// end (AR-592).
#[test]
fn a_profile_removed_takes_the_imports_and_dependencies_at_it_along() {
    let mut s = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let persistence = run(&mut s, "uml.profile.add", json!({ "name": "Persistence" }));
    let mut st = read_back(&s);
    let [importer, imported, profile] = [&sales, &shared, &persistence].map(|id| st.by_uuid(Uuid::parse(id).unwrap()).unwrap());
    let of_profile = importing(&mut st, importer, profile, 0);
    let held = importing(&mut st, profile, imported, 1);
    let on_profile = st.create(archforge_uml::DEPENDENCY).unwrap();
    st.push(importer, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(on_profile)).unwrap();
    st.push(on_profile, archforge_uml::dependency::CLIENT, Value::Ref(importer)).unwrap();
    st.push(on_profile, archforge_uml::dependency::SUPPLIER, Value::Ref(profile)).unwrap();
    let [of_profile, held, on_profile] = [of_profile, held, on_profile].map(|o| st.uuid(o).unwrap().to_string());
    let mut s = over(st);
    let ends = [&of_profile, &held].map(|i| stored(&s, obj(&s, i)));
    assert_eq!(going(&mut s, &[&persistence]), 3, "the two imports and the dependency");
    let answer = removal(&mut s, &[&persistence]);
    assert_eq!(counts(&answer), (0, 0, 0, 3), "{answer}");
    for gone in [&persistence, &of_profile, &held, &on_profile] {
        assert!(!alive(&s, gone), "{gone} went");
    }
    assert!(alive(&s, &sales) && alive(&s, &shared), "the packages stay");
    assert_eq!(snapshot(&reread(&s)), snapshot(&s), "the rows read back are the rows");
    s.undo().unwrap();
    assert_eq!([&of_profile, &held].map(|i| stored(&s, obj(&s, i))), ends, "undone, the imports are back with their ids and ends");
    assert!(alive(&s, &persistence) && alive(&s, &on_profile), "undone, the profile and the dependency are back");
}

/// A nested package removed hands up what it holds, but its own imports go with it: Billing goes
/// with its import of Shared and Sales's import of it, while Ledger, which it holds, is handed up
/// with Ledger's own import, and Sales's import of Ledger stays, both unchanged. Counted as two
/// relationships and one element handed up, those the delete dialog says, as one undo step
/// (AR-592).
#[test]
fn a_nested_package_handed_up_keeps_its_imports_and_the_one_that_goes_drops_its_own() {
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let ledger = run(&mut s, "uml.package.add", json!({ "name": "Ledger", "parent": billing }));
    let root = holder(&s, &billing);
    let own = add(&mut s, &billing, &shared, "private");
    let of_billing = add(&mut s, &sales, &billing, "public");
    let ledgers = add(&mut s, &ledger, &shared, "public");
    let of_ledger = add(&mut s, &sales, &ledger, "private");
    let ends = [&ledgers, &of_ledger].map(|i| stored(&s, obj(&s, i)));
    assert_eq!(going(&mut s, &[&billing]), 2);
    let answer = removal(&mut s, &[&billing]);
    assert_eq!(counts(&answer), (1, 0, 0, 2), "{answer}");
    assert!(!alive(&s, &billing) && !alive(&s, &own) && !alive(&s, &of_billing), "Billing went with its import and the import of it");
    assert_eq!(holder(&s, &ledger), root, "Ledger is handed up");
    assert_eq!([&ledgers, &of_ledger].map(|i| stored(&s, obj(&s, i))), ends, "Ledger's import and the import of it stay unchanged");
    assert_eq!(snapshot(&reread(&s)), snapshot(&s), "the rows read back are the rows");
}

/// A structure diagram draws an import as a line from its importing package to its imported one,
/// and a merge from its receiving package to its merged one, dashed in a relationship's own look
/// with an open arrow at the imported or merged package, as a dependency is, and labelled with its
/// keyword as UML writes it, untranslated: «import» for a public import, «access» for a private
/// one (AR-591), «merge» for a merge (AR-612). It has no name and no texts at its ends.
#[test]
fn an_import_or_a_merge_is_a_dashed_open_arrow_to_the_far_package_labelled_import_access_or_merge() {
    use archforge_diagram::Notation;
    use archforge_diagram::figure::EndMark;
    let uml = archforge_uml::UmlNotation;
    for class in [PACKAGE_IMPORT, PACKAGE_MERGE] {
        assert!(uml.connects(archforge_uml::STRUCTURE_DIAGRAM, class), "{class:?}: a structure diagram draws it");
        assert!(uml.text_slots(class).is_empty(), "{class:?}: no name, nor any other text along it");
    }
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let public = add(&mut s, &sales, &shared, "public");
    let private = add(&mut s, &billing, &shared, "private");
    let merged = merge(&mut s, &shared, &billing);
    for (i, from, to, keyword) in
        [(&public, &sales, &shared, "«import»"), (&private, &billing, &shared, "«access»"), (&merged, &shared, &billing, "«merge»")]
    {
        let i = obj(&s, i);
        assert_eq!(uml.ends(s.doc(), i), Some((obj(&s, from), obj(&s, to))), "{keyword}: from the importer or receiver to the far package");
        let line = uml.line(s.doc(), i).unwrap();
        assert_eq!(line.ends.each_ref().map(|e| e.mark), [EndMark::None, EndMark::OpenArrow], "{keyword}: the arrow at the far package");
        assert!(line.dashed && line.styled, "{keyword}: dashed, in a relationship's own look");
        assert!(line.ends.iter().all(|e| e.text.is_none() && e.role.is_none()), "{keyword}: nothing at its ends");
        assert_eq!(line.keyword.as_deref(), Some(keyword));
    }
}

/// A stereotype on an import or a merge, as a project's rows may hold one, is written after its
/// keyword in the same guillemets, the keyword first: «import, Audited», «access, Audited»,
/// «merge, Audited» (AR-612).
#[test]
fn an_imports_or_a_merges_keyword_comes_before_its_stereotypes() {
    let mut s = session();
    let audit = run(&mut s, "uml.profile.add", json!({ "name": "Audit" }));
    let audited = run(&mut s, "uml.stereotype.add", json!({ "profile": audit, "name": "Audited", "extends": ["Package"] }));
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let public = add(&mut s, &sales, &shared, "public");
    let private = add(&mut s, &billing, &shared, "private");
    let merged = merge(&mut s, &shared, &billing);
    let (tables, junctions) = tables();
    let rows = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(1000);
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    let model = archforge_uml::commands::model(&st).unwrap();
    let at = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let stereotype = at(&st, &audited);
    for (i, keyword) in [(&public, "«import, Audited»"), (&private, "«access, Audited»"), (&merged, "«merge, Audited»")] {
        let i = at(&st, i);
        let application = st.create(archforge_uml::INSTANCE_SPECIFICATION).unwrap();
        st.push(application, archforge_uml::instance_specification::CLASSIFIER, Value::Ref(stereotype)).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(application)).unwrap();
        archforge_core::link(&mut st, model, archforge_uml::profiles::APPLICATION_LINK, application, i, None).unwrap();
        assert_eq!(archforge_uml::figures::line(&st, i).unwrap().keyword.as_deref(), Some(keyword));
    }
}

/// `diagram.connect` draws an import, or a merge, between the two packages a diagram shows, from
/// the importer's or the receiver's node to the far package's, as one undo step; the other way
/// round, and a second line for the same import or merge, are refused with nothing changed;
/// `diagram.connect-all` draws it too (AR-591, AR-612).
#[test]
fn an_import_or_a_merge_between_two_packages_on_a_diagram_is_connected_once() {
    let mut s = session();
    let [commerce, sales, shared] = ["Commerce", "Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": commerce, "name": "Commerce" }));
    let [from, to] = [(&sales, 0), (&shared, 400)].map(|(p, x)| run(&mut s, "diagram.place", json!({ "diagram": d, "element": p, "x": x, "y": 0 })));
    let edges = |s: &S| s.doc().list(obj(s, &d), archforge_diagram::diagram::EDGE).unwrap();
    for kind in ["import", "merge"] {
        let i = if kind == "import" { add(&mut s, &sales, &shared, "public") } else { merge(&mut s, &sales, &shared) };
        let before = state(&s);
        let edge = run(&mut s, "diagram.connect", json!({ "diagram": d, "element": i, "source": from, "target": to }));
        assert_eq!(edges(&s), vec![Value::Ref(obj(&s, &edge))], "{kind}: one line on the diagram");
        assert_eq!(s.doc().get(obj(&s, &edge), archforge_diagram::edge::ELEMENT).unwrap(), Value::Ref(obj(&s, &i)), "{kind}: it shows it");
        let after = state(&s);
        for (source, target, why) in [(&to, &from, Reason::NotAtEnd { end: End::Source }), (&from, &to, Reason::ShownAlready { name: i.clone() })] {
            let p = json!({ "diagram": d, "element": i, "source": source, "target": target });
            let Err(EngineError::Failed { error, .. }) = s.execute("diagram.connect", &p) else { panic!("{kind} {p} is refused") };
            assert_eq!(error.reason, Some(why), "{kind} {p}: {}", error.message);
            assert_eq!(state(&s), after, "{kind} {p}: nothing changed and no undo step");
        }
        s.undo().unwrap();
        assert_eq!(state(&s), before, "{kind}: one undo step");
    }
    assert_eq!(s.execute("diagram.connect-all", &json!({ "diagram": d })).unwrap().value["added"], 2);
    assert_eq!(edges(&s).len(), 2, "connect-all draws both");
}

/// A line removed from a diagram keeps its import: `diagram.disconnect` on an import's line takes
/// the line alone, the import, unchanged, and both packages and their nodes staying, as one undo
/// step. Removing the import takes its line along, the packages and their nodes staying; removing
/// the imported package takes the import and its line along with the package's node, the importing
/// package and its node staying. Each one undo step bringing the line back (AR-592).
#[test]
fn a_line_removed_keeps_its_import_and_an_import_removed_takes_its_line() {
    let mut s = session();
    let [commerce, sales, shared] = ["Commerce", "Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": commerce, "name": "Commerce" }));
    let [from, to] = [(&sales, 0), (&shared, 400)].map(|(p, x)| run(&mut s, "diagram.place", json!({ "diagram": d, "element": p, "x": x, "y": 0 })));
    let i = add(&mut s, &sales, &shared, "private");
    let line = run(&mut s, "diagram.connect", json!({ "diagram": d, "element": i, "source": from, "target": to }));
    let lines = |s: &S| s.doc().list(obj(s, &d), archforge_diagram::diagram::EDGE).unwrap().len();
    let (before, ends) = (state(&s), stored(&s, obj(&s, &i)));
    s.execute("diagram.disconnect", &json!({ "edge": line })).unwrap();
    assert!(!alive(&s, &line) && lines(&s) == 0, "the line went");
    assert!([&i, &sales, &shared, &from, &to].iter().all(|id| alive(&s, id)), "the import, the packages and their nodes stay");
    assert_eq!(stored(&s, obj(&s, &i)), ends, "the import is unchanged");
    s.undo().unwrap();
    assert_eq!(state(&s), before, "one undo step brings the line back");
    // The import removed takes its line along.
    assert_eq!(counts(&removal(&mut s, &[&i])), (0, 0, 0, 1));
    assert!(!alive(&s, &i) && !alive(&s, &line) && lines(&s) == 0, "the import went with its line");
    assert!([&sales, &shared, &from, &to].iter().all(|id| alive(&s, id)), "the packages and their nodes stay");
    s.undo().unwrap();
    // The imported package removed takes the import and its line along.
    assert_eq!(counts(&removal(&mut s, &[&shared])), (0, 0, 0, 1));
    assert!(!alive(&s, &i) && !alive(&s, &line) && !alive(&s, &to) && lines(&s) == 0, "Shared went with the import, its line and its node");
    assert!(alive(&s, &sales) && alive(&s, &from), "Sales and its node stay");
    s.undo().unwrap();
    assert_eq!(state(&s).0, before.0, "undone, the line is back");
}

/// The sweep over a model with an import and a merge (AR-610): no command panics, takes too long
/// or changes anything when it refuses.
#[test]
fn the_sweep_over_a_model_with_an_import_finds_nothing() {
    let mut s = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let i = add(&mut s, &sales, &shared, "private");
    let m = merge(&mut s, &shared, &sales);
    let calls = sweep_with(&mut s, &[sales.as_str(), shared.as_str(), order.as_str(), i.as_str(), m.as_str(), "not-an-id"], |st| {
        let (tables, junctions) = tables();
        format!("{:?}", archforge_mof::rows::snapshot(st, &tables, &junctions).unwrap())
    })
    .unwrap();
    assert!(calls > 100, "{calls}");
}

/// The parameters of `uml.package-import.set` for the import `i` with `fields`, on the revision `s`
/// is at (AR-590).
fn change(s: &S, i: &str, fields: Json) -> Json {
    let mut p = json!({ "relationship": i, "expected_revision": token(s) });
    p.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
    p
}

/// The import changed in place keeps its id: its visibility, and its importing package, which then
/// holds it in the old one's place, and its imported package, each moved; a field left out keeps
/// its value. Each change is one undo step named for the command, the import selected: Undo puts
/// back the rows as they were, Redo the change (AR-590).
#[test]
fn a_changed_import_keeps_its_id_and_moves_to_its_new_importer_as_one_undo_step() {
    let mut s = session();
    let [sales, shared, billing, common] = ["Sales", "Shared", "Billing", "Common"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let id = add(&mut s, &sales, &shared, "public");
    let i = obj(&s, &id);
    let holds = |s: &S, p: &str| s.doc().list(obj(s, p), namespace::PACKAGE_IMPORT).unwrap();
    let steps = [
        (json!({ "visibility": "private" }), &sales, &shared, "private", 1),
        (json!({ "importing_package": billing }), &billing, &shared, "private", 1),
        (json!({ "imported_package": common, "visibility": "public" }), &billing, &common, "public", 0),
        (json!({ "importing_package": sales, "imported_package": shared }), &sales, &shared, "public", 0),
    ];
    for (fields, importing, imported, visibility, index) in steps {
        let before = snapshot(&s);
        let p = change(&s, &id, fields);
        let out = s.execute("uml.package-import.set", &p).unwrap().value;
        let want = json!({ "id": id, "importing_package": importing, "imported_package": imported, "visibility": visibility });
        assert_eq!(out, want, "{p}: the same id, its ends and visibility");
        let importer = obj(&s, importing);
        let held = (Some((importer, namespace::PACKAGE_IMPORT)), Value::Ref(importer), Value::Ref(obj(&s, imported)), Value::Enum(index));
        assert_eq!(stored(&s, i), held, "{p}: held by its importer");
        let others = [&sales, &billing].into_iter().filter(|p| *p != importing);
        assert!(others.into_iter().all(|o| holds(&s, o).is_empty()), "{p}: no other package holds it");
        assert_eq!(holds(&s, importing), vec![Value::Ref(i)], "{p}: held once");
        assert_eq!((s.view().selection.clone(), s.undo_label()), (vec![i], Some("Set package import")), "{p}: selected, one step");
        let after = snapshot(&s);
        s.undo().unwrap();
        assert_eq!(snapshot(&s), before, "{p}: undone, the rows are as before");
        s.redo().unwrap();
        assert_eq!((snapshot(&s), stored(&s, i)), (after, held), "{p}: redone, as it was");
    }
    // A change of nothing: its ends and visibility as they are.
    let before = state(&s);
    let p = change(&s, &id, json!({ "importing_package": sales, "imported_package": shared, "visibility": "public" }));
    s.execute("uml.package-import.set", &p).unwrap();
    assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
}

/// Every line of a changed import follows its ends: on a diagram that shows the new end it is
/// drawn from and to the new packages' nodes, its bends dropped; a diagram that does not show the
/// new end loses the line alone, the import kept (AR-590).
#[test]
fn every_line_of_a_changed_import_follows_its_ends() {
    let mut s = session();
    let [commerce, sales, shared, billing] = ["Commerce", "Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let id = add(&mut s, &sales, &shared, "public");
    let mut drawn = Vec::new();
    for (name, shown) in [("All", vec![&sales, &shared, &billing]), ("Two", vec![&sales, &shared])] {
        let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": commerce, "name": name }));
        let nodes: Vec<String> = shown
            .iter()
            .zip([0, 400, 800])
            .map(|(p, x)| run(&mut s, "diagram.place", json!({ "diagram": d, "element": p, "x": x, "y": 0 })))
            .collect();
        let e = run(&mut s, "diagram.connect", json!({ "diagram": d, "element": id, "source": nodes[0], "target": nodes[1] }));
        drawn.push((d, nodes, e));
    }
    let bend = json!({ "edge": drawn[0].2, "points": [{ "x": 200, "y": 300 }] });
    s.execute("diagram.route", &bend).unwrap_or_else(|e| panic!("{bend}: {e}"));
    assert_eq!(s.doc().list(obj(&s, &drawn[0].2), archforge_diagram::edge::WAYPOINT).unwrap().len(), 1, "bent");
    let p = change(&s, &id, json!({ "imported_package": billing }));
    s.execute("uml.package-import.set", &p).unwrap();
    let (all, two) = (&drawn[0], &drawn[1]);
    let e = obj(&s, &all.2);
    let at = |prop| s.doc().get(e, prop).unwrap();
    assert_eq!(at(archforge_diagram::edge::SOURCE), Value::Ref(obj(&s, &all.1[0])), "from the importer's node still");
    assert_eq!(at(archforge_diagram::edge::TARGET), Value::Ref(obj(&s, &all.1[2])), "to the new imported package's node");
    assert!(s.doc().list(e, archforge_diagram::edge::WAYPOINT).unwrap().is_empty(), "its bends were for the old end");
    let gone = s.doc().by_uuid(Uuid::parse(&two.2).unwrap());
    assert!(gone.is_none_or(|e| !s.doc().is_alive(e)), "a diagram without the new end loses the line");
    assert!(s.doc().list(obj(&s, &two.0), archforge_diagram::diagram::EDGE).unwrap().is_empty());
    let p = change(&s, &id, json!({ "importing_package": shared }));
    s.execute("uml.package-import.set", &p).unwrap();
    assert_eq!(s.doc().get(e, archforge_diagram::edge::SOURCE).unwrap(), Value::Ref(obj(&s, &all.1[1])), "from the new importer's node");
}

/// A change onto the two packages another import joins, the same way round, is refused, naming
/// that one, typed as the dependency's is with the relationship's kind, whatever the visibility of
/// the import that moves: a public one a package import, a private one a package access, by its
/// packages as its line runs and, in the message, by its id; a package importing itself
/// and a wrong end are refused as when adding; each with nothing changed and no undo step. The
/// other way round is another import, and a change that keeps its ends, its visibility, say, is
/// made though another import repeats it (AR-590).
#[test]
fn a_change_onto_another_imports_packages_or_a_wrong_end_is_refused_with_nothing_recorded() {
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let first = add(&mut s, &sales, &shared, "public");
    let moving = add(&mut s, &billing, &shared, "private");
    let accessed = add(&mut s, &sales, &billing, "private");
    let exists = Some(Reason::ConnectionExists { relationship: "package import", existing: "Sales → Shared".into() });
    let access = Some(Reason::ConnectionExists { relationship: "package access", existing: "Sales → Billing".into() });
    let cases = [
        (
            json!({ "importing_package": sales, "imported_package": billing, "visibility": "public" }),
            "relationship",
            access,
            format!("the package access {accessed} joins these two packages"),
        ),
        (json!({ "importing_package": sales }), "relationship", exists.clone(), format!("the package import {first} joins these two packages")),
        (json!({ "importing_package": sales, "visibility": "public" }), "relationship", exists, "select that one instead".into()),
        (
            json!({ "imported_package": billing }),
            "imported_package",
            Some(Reason::Itself { relationship: "package import", kind: "package" }),
            "itself".into(),
        ),
        (
            json!({ "importing_package": shared }),
            "importing_package",
            Some(Reason::Itself { relationship: "package import", kind: "package" }),
            "itself".into(),
        ),
        (
            json!({ "imported_package": order }),
            "imported_package",
            Some(Reason::WrongEnd { relationship: "package import", end: End::Target, kind: "class" }),
            "is a class".into(),
        ),
        (
            json!({ "importing_package": order }),
            "importing_package",
            Some(Reason::WrongEnd { relationship: "package import", end: End::Source, kind: "class" }),
            "joins packages only".into(),
        ),
    ];
    for (fields, key, want, said) in cases {
        let before = state(&s);
        let p = change(&s, &moving, fields);
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-import.set", &p) else { panic!("{p} is refused") };
        assert_eq!((error.key.as_deref(), &error.reason), (Some(key), &want), "{p}: {}", error.message);
        assert!(error.message.contains(&said), "{p}: {}", error.message);
        assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
    }
    let p = change(&s, &first, json!({ "importing_package": shared, "imported_package": sales }));
    assert!(s.execute("uml.package-import.set", &p).is_ok(), "the other way round is another import");
    // A loaded document may repeat an import, which no command does now (AR-602).
    let mut st = read_back(&s);
    let at = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let (from, to) = (at(&st, &shared), at(&st, &sales));
    let again = importing(&mut st, from, to, 0);
    let again = st.uuid(again).unwrap().to_string();
    let mut s = over(st);
    let p = change(&s, &again, json!({ "visibility": "private" }));
    assert_eq!(s.execute("uml.package-import.set", &p).unwrap().value["visibility"], "private", "its ends kept, a repeat allowed");
}

/// An import is changed only on the revision its caller read: another revision, or none, is
/// refused as stale before the import is looked at, with nothing changed and no undo step; an id
/// that is no import is refused under `relationship` (AR-590).
#[test]
fn a_change_on_another_revision_or_none_or_of_no_import_is_refused() {
    let mut s = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let id = add(&mut s, &sales, &shared, "public");
    let read = token(&s);
    run(&mut s, "uml.package.add", json!({ "name": "Billing" }));
    let current = s.token();
    let stale = Some(archforge_engine::Revision { history: read["history"].as_u64().unwrap(), revision: read["revision"].as_u64().unwrap() });
    for (revision, expected) in [(read, stale), (Json::Null, None)] {
        let before = state(&s);
        // An unknown import too: the revision is what is refused.
        let p = json!({ "relationship": "nope", "visibility": "private", "expected_revision": revision });
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-import.set", &p) else { panic!("{p} is refused") };
        assert_eq!((error.key.as_deref(), error.reason), (Some("expected_revision"), Some(Reason::StaleRevision { expected, current })), "{p}");
        assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
    }
    for other in [sales.as_str(), "nope"] {
        let before = state(&s);
        let p = change(&s, other, json!({ "visibility": "private" }));
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-import.set", &p) else { panic!("{p} is refused") };
        assert_eq!(error.key.as_deref(), Some("relationship"), "{p}: {}", error.message);
        assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
    }
    let p = change(&s, &id, json!({ "visibility": "private" }));
    assert!(s.execute("uml.package-import.set", &p).is_ok(), "on the revision read");
}

/// `uml.relationship.list` given a package lists its relationships: the imports it holds, those of
/// it, and its dependencies either way, each once; an import with its id, kind, importing and
/// imported package, visibility and description. A class is listed as before; both or neither of
/// the two, and a package that is none, are refused (AR-590).
#[test]
fn a_packages_imports_either_way_and_its_dependencies_are_listed() {
    let mut s = session();
    let [sales, shared, billing, other] = ["Sales", "Shared", "Billing", "Other"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let none = s.execute("uml.relationship.list", &json!({ "package": sales })).unwrap().value;
    assert_eq!(none, json!({ "relationships": [] }), "listed in a project of packages alone");
    let order = run(&mut s, "uml.class.add", json!({ "package": billing, "name": "Order" }));
    let out = add(&mut s, &sales, &shared, "public");
    let into = add(&mut s, &billing, &sales, "private");
    let uses = run(&mut s, "uml.dependency.add", json!({ "client": sales, "supplier": other, "name": "uses" }));
    let used = run(&mut s, "uml.dependency.add", json!({ "client": order, "supplier": sales }));
    add(&mut s, &shared, &billing, "public");
    let list = |s: &mut S, p: Json| s.execute("uml.relationship.list", &p).map(|o| o.value["relationships"].as_array().unwrap().clone());
    let listed = list(&mut s, json!({ "package": sales })).unwrap();
    let mut ids: Vec<&str> = listed.iter().map(|r| r["id"].as_str().unwrap()).collect();
    ids.sort_unstable();
    let mut want = [out.as_str(), into.as_str(), uses.as_str(), used.as_str()];
    want.sort_unstable();
    assert_eq!(ids, want, "its imports either way and its dependencies, nothing else");
    let by = |id: &str| listed.iter().find(|r| r["id"] == id).unwrap().clone();
    let described = json!({ "id": into, "kind": "package_import", "importing": billing, "imported": sales, "visibility": "private", "description": "", "findings": [] });
    assert_eq!(by(&into), described);
    assert_eq!((by(&out)["visibility"].clone(), by(&uses)["kind"].clone()), (json!("public"), json!("dependency")));
    assert_eq!(list(&mut s, json!({ "class": order })).unwrap().len(), 1, "a class's as before");
    for p in [json!({}), json!({ "class": order, "package": sales }), json!({ "package": order })] {
        let Err(EngineError::Failed { error, .. }) = list(&mut s, p.clone()) else { panic!("{p} is refused") };
        assert!(matches!(error.key.as_deref(), Some("class" | "package")), "{p}: {}", error.message);
    }
}

/// An import a loaded document holds with an end that is no package of the model, or a visibility
/// that is no import's: any change that keeps that end, of the other end, of the visibility alone
/// or of nothing, is refused under `relationship`, typed as the wrong end, and one that keeps that
/// visibility under `visibility`, each with nothing changed and no undo step; giving that end or a
/// visibility as well changes it (AR-590).
#[test]
fn a_loaded_imports_wrong_end_or_visibility_that_a_change_keeps_is_refused() {
    let mut st = store(1000);
    let model = st.create(archforge_core::MODEL).unwrap();
    let [sales, shared, billing] = [(); 3].map(|_| st.create(archforge_uml::PACKAGE).unwrap());
    for p in [sales, shared, billing] {
        st.push(model, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
    }
    let order = st.create(archforge_uml::CLASS).unwrap();
    st.push(sales, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(order)).unwrap();
    let [from_class, protected] = [(order, 0), (sales, 2)].map(|(importer, visibility)| {
        let i = st.create(PACKAGE_IMPORT).unwrap();
        st.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(shared)).unwrap();
        st.set(i, package_import::VISIBILITY, Value::Enum(visibility)).unwrap();
        st.push(importer, namespace::PACKAGE_IMPORT, Value::Ref(i)).unwrap();
        st.uuid(i).unwrap().to_string()
    });
    let billing = st.uuid(billing).unwrap().to_string();
    let mut s = over(st);
    let wrong = Some(Reason::WrongEnd { relationship: "package import", end: End::Source, kind: "class" });
    for (i, fields, key, want) in [
        (&from_class, json!({ "imported_package": billing }), "relationship", wrong.clone()),
        (&from_class, json!({ "visibility": "private" }), "relationship", wrong.clone()),
        (&from_class, json!({}), "relationship", wrong),
        (&protected, json!({ "imported_package": billing }), "visibility", None),
    ] {
        let before = state(&s);
        let p = change(&s, i, fields);
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-import.set", &p) else { panic!("{p} is refused") };
        assert_eq!((error.key.as_deref(), error.reason), (Some(key), want), "{p}: {}", error.message);
        assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
    }
    let p = change(&s, &from_class, json!({ "importing_package": billing }));
    assert!(s.execute("uml.package-import.set", &p).is_ok(), "{p}: that end given as well");
    let p = change(&s, &protected, json!({ "visibility": "private" }));
    assert!(s.execute("uml.package-import.set", &p).is_ok(), "{p}: a visibility given");
}

/// A change of nothing, or of the visibility alone, leaves the lines of a loaded document as they
/// are, one drawn to a package the import no longer joins included, rather than redrawing it; the
/// change of nothing leaves no undo step (AR-590).
#[test]
fn a_change_that_moves_no_end_leaves_a_loaded_stale_line_as_it_is() {
    let mut s = session();
    let [commerce, sales, shared, billing] = ["Commerce", "Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": commerce, "name": "Commerce" }));
    let [from, to, other] = [(&sales, 0), (&shared, 400), (&billing, 800)]
        .map(|(p, x)| run(&mut s, "diagram.place", json!({ "diagram": d, "element": p, "x": x, "y": 0 })));
    let id = add(&mut s, &sales, &shared, "public");
    let edge = run(&mut s, "diagram.connect", json!({ "diagram": d, "element": id, "source": from, "target": to }));
    // Saved and opened again with its line drawn to Billing and Shared's node gone.
    let (tables, junctions) = tables();
    let rows = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(1000);
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    let at = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let (e, other, to) = (at(&st, &edge), at(&st, &other), at(&st, &to));
    st.set(e, archforge_diagram::edge::TARGET, Value::Ref(other)).unwrap();
    st.destroy(to).unwrap();
    let mut s = over(st);
    let before = state(&s);
    let p = change(&s, &id, json!({}));
    s.execute("uml.package-import.set", &p).unwrap();
    assert_eq!(state(&s), before, "a change of nothing: nothing changed and no undo step");
    let p = change(&s, &id, json!({ "visibility": "private" }));
    s.execute("uml.package-import.set", &p).unwrap();
    assert!(s.doc().is_alive(e), "the line kept");
    assert_eq!(s.doc().get(e, archforge_diagram::edge::TARGET).unwrap(), Value::Ref(other), "drawn as it was");
    assert_eq!(s.undo_label(), Some("Set package import"), "the visibility changed");
}

/// The import `i` from `importing` to `imported` as a candidate of `uml.package-import.add`: its
/// id, no name, its two packages and its visibility as the detail (AR-602).
fn candidate(i: &str, importing: &str, imported: &str, visibility: Json) -> Json {
    json!({ "id": i, "name": "", "importing_package": importing, "imported_package": imported, "detail": { "visibility": visibility } })
}

/// An import added again between the same two packages in the same order returns the one there
/// is, selected and answered as it is, as the outcome `selected` with it as its only candidate:
/// nothing in the model changes and no undo step is added, its visibility kept though the other one
/// is asked; choosing it under `existing` does the same (AR-602).
#[test]
fn an_import_added_again_is_selected_as_it_is_with_nothing_changed_and_no_undo_step() {
    let mut s = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let first = add(&mut s, &sales, &shared, "public");
    let selected = json!({
        "id": first,
        "importing_package": sales,
        "imported_package": shared,
        "visibility": "public",
        "outcome": "selected",
        "candidates": [candidate(&first, &sales, &shared, json!("public"))],
    });
    for (visibility, existing) in [("private", Json::Null), ("public", Json::Null), ("private", json!(first))] {
        run(&mut s, "view.select", json!({ "ids": [] }));
        let before = state(&s);
        let mut p = import(&s, &sales, &shared, visibility);
        p["existing"] = existing.clone();
        let out = s.execute("uml.package-import.add", &p).unwrap().value;
        assert_eq!(out, selected, "{visibility}, existing {existing}: the one there is, as it is");
        assert_eq!(state(&s), before, "{visibility}, existing {existing}: nothing changed and no undo step");
        assert_eq!(s.view().selection, [obj(&s, &first)], "{visibility}, existing {existing}: selected");
    }
}

/// No import joins the two packages in that order, so one is added as before: the other way round
/// and a dependency of the same two are no match, `existing` sent as null too, and neither kind
/// takes the other's relationship for its own. Each is one undo step, with the outcome `created`
/// and no candidates (AR-602).
#[test]
fn the_other_way_round_or_a_dependency_of_the_same_two_is_no_match() {
    use archforge_uml::matches::Kind;
    let mut s = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let first = add(&mut s, &sales, &shared, "public");
    let dependency = run(&mut s, "uml.dependency.add", json!({ "client": shared, "supplier": sales }));
    let (i, d) = (obj(&s, &first), obj(&s, &dependency));
    assert_eq!(Kind::PackageImport.ends(s.doc(), i), Some((obj(&s, &sales), obj(&s, &shared))), "an import's ends in order");
    assert_eq!((Kind::PackageImport.ends(s.doc(), d), Kind::Dependency.ends(s.doc(), i)), (None, None), "neither is the other kind");
    let mut p = import(&s, &shared, &sales, "public");
    p["existing"] = Json::Null;
    let out = s.execute("uml.package-import.add", &p).unwrap().value;
    assert_eq!((&out["outcome"], &out["candidates"]), (&json!("created"), &json!([])), "{out}");
    assert_ne!(out["id"], json!(first), "a new import");
    assert_eq!(s.undo_label(), Some("Add package import"));
    assert_eq!(stored(&s, obj(&s, out["id"].as_str().unwrap())).2, Value::Ref(obj(&s, &sales)), "the other way round");
}

/// Several imports joining the two packages in that order, as a loaded document may hold them, give
/// the outcome `choiceRequired` with a null id and every candidate with its visibility, null for one
/// no import takes, with nothing changed, the selection included, and no undo step; `existing` then
/// picks one, selected as it is with nothing changed either, its reply listing it alone; the
/// imports are never merged (AR-602).
#[test]
fn several_imports_need_a_choice_and_existing_picks_one_with_nothing_changed() {
    let mut built = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut built, "uml.package.add", json!({ "name": n })));
    let first = add(&mut built, &sales, &shared, "public");
    let mut st = read_back(&built);
    let at = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let (from, to) = (at(&st, &sales), at(&st, &shared));
    let [private, protected] = [1, 2].map(|index| {
        let i = importing(&mut st, from, to, index);
        st.uuid(i).unwrap().to_string()
    });
    let mut s = over(st);
    run(&mut s, "view.select", json!({ "ids": [sales] }));
    let before = state(&s);
    let all = json!([
        candidate(&first, &sales, &shared, json!("public")),
        candidate(&private, &sales, &shared, json!("private")),
        candidate(&protected, &sales, &shared, Json::Null),
    ]);
    let p = import(&s, &sales, &shared, "public");
    let ask = s.execute("uml.package-import.add", &p).unwrap().value;
    assert_eq!(ask, json!({ "id": null, "outcome": "choiceRequired", "candidates": all }));
    assert_eq!(state(&s), before, "nothing changed and no undo step");
    assert_eq!(s.view().selection, [obj(&s, &sales)], "the selection kept");
    for (picked, visibility) in [(&private, json!("private")), (&protected, Json::Null)] {
        let mut p = import(&s, &sales, &shared, "public");
        p["existing"] = json!(picked);
        let out = s.execute("uml.package-import.add", &p).unwrap().value;
        let alone = candidate(picked, &sales, &shared, visibility.clone());
        let want = json!({
            "id": picked,
            "importing_package": sales,
            "imported_package": shared,
            "visibility": visibility,
            "outcome": "selected",
            "candidates": [alone],
        });
        assert_eq!(out, want, "{picked} selected as it is, alone");
        assert_eq!(state(&s), before, "{picked}: picked with nothing changed and no undo step");
        assert_eq!(s.view().selection, [obj(&s, picked)]);
    }
}

/// A choice under `existing` that no longer joins the two packages in that order, removed or
/// changed since, or that never did, a package or no id at all, is refused as a stale choice under
/// `existing`, naming the ids of the imports that join them now, none when none does, with nothing
/// changed and nothing added; another is never picked in its place (AR-602).
#[test]
fn a_stale_import_choice_is_refused_naming_the_current_candidates_with_nothing_changed() {
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let first = add(&mut s, &sales, &shared, "public");
    let other = add(&mut s, &billing, &shared, "private");
    let gone = add(&mut s, &shared, &sales, "public");
    run(&mut s, "element.remove", json!({ "ids": [gone] }));
    // Sales to Billing, then changed to Billing to Sales: its id lives on, its pair not.
    let moved = add(&mut s, &sales, &billing, "private");
    let p = change(&s, &moved, json!({ "importing_package": billing, "imported_package": sales }));
    s.execute("uml.package-import.set", &p).unwrap();
    run(&mut s, "view.select", json!({ "ids": [sales] }));
    let cases = [
        (&sales, &shared, gone.as_str(), vec![first.clone()], "Sales to Shared"),
        (&sales, &shared, other.as_str(), vec![first.clone()], "Sales to Shared"),
        (&sales, &billing, moved.as_str(), vec![], "Sales to Billing"),
        (&sales, &shared, sales.as_str(), vec![first.clone()], "Sales to Shared"),
        (&sales, &shared, "no id", vec![first.clone()], "Sales to Shared"),
        (&shared, &sales, gone.as_str(), vec![], "Shared to Sales"),
    ];
    for (importing, imported, existing, now, between) in cases {
        let before = state(&s);
        let mut p = import(&s, importing, imported, "public");
        p["existing"] = json!(existing);
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-import.add", &p) else { panic!("{p} is refused") };
        assert_eq!(error.key.as_deref(), Some("existing"), "{p}");
        let candidates = now.iter().map(|id| id.as_str().into()).collect();
        assert_eq!(error.reason, Some(Reason::StaleChoice { candidates }), "{p}");
        let says = if now.is_empty() { "none does now".to_string() } else { format!("those that do now: {}", now.join(", ")) };
        assert!(error.message.contains(&format!("is no package import from {between}; {says}")), "{p}: {}", error.message);
        assert_eq!(state(&s), before, "{p} changed nothing");
        assert_eq!(s.view().selection, [obj(&s, &sales)], "{p}: the selection kept");
    }
}

/// Every check a new import meets comes before the match: another revision and a package importing
/// itself are refused though an import of the two exists and is chosen, with nothing changed
/// (AR-602).
#[test]
fn an_import_that_would_be_refused_is_refused_though_a_match_exists() {
    let mut s = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let first = add(&mut s, &sales, &shared, "public");
    let mut stale = import(&s, &sales, &shared, "public");
    stale["expected_revision"]["revision"] = json!(0);
    let mut itself = import(&s, &sales, &sales, "public");
    stale["existing"] = json!(first);
    itself["existing"] = json!(first);
    for (p, key) in [(stale, "expected_revision"), (itself, "imported_package")] {
        let before = state(&s);
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-import.add", &p) else { panic!("{p} is refused") };
        assert_eq!(error.key.as_deref(), Some(key), "{p}: {}", error.message);
        assert_eq!(state(&s), before, "{p} changed nothing");
    }
}

/// The parameters of `uml.package-merge.add` from `receiving` to `merged`, on the revision `s` is
/// at (AR-610).
fn merging(s: &S, receiving: &str, merged: &str) -> Json {
    json!({ "receiving_package": receiving, "merged_package": merged, "expected_revision": token(s) })
}

/// `receiving` merges `merged`, which must succeed, and gives the merge's id.
fn merge(s: &mut S, receiving: &str, merged: &str) -> String {
    let p = merging(s, receiving, merged);
    run(s, "uml.package-merge.add", p)
}

/// The merge from `receiving` to `merged`, which must be refused with nothing changed and no undo
/// step, refused under `merged_package` with the reason it gives and its message.
fn merge_refused(s: &mut S, receiving: &str, merged: &str) -> (Option<Reason>, String) {
    let before = state(s);
    let p = merging(s, receiving, merged);
    let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-merge.add", &p) else { panic!("{p} is refused") };
    assert_eq!(state(s), before, "{p}: nothing changed and no undo step");
    assert_eq!(error.key.as_deref(), Some("merged_package"), "{p}: {}", error.message);
    (error.reason, error.message)
}

/// A merge violation of `rule` shown by the packages of `route`, by their paths.
fn violation(rule: &'static str, route: &[&str]) -> Option<Reason> {
    Some(Reason::MergeViolation(Box::new(archforge_engine::MergeViolation { rule, route: route.iter().map(|p| (*p).into()).collect(), omitted: 0 })))
}

/// A merge is held by its receiving package, naming the merged package, one undo step named for
/// the command, the new merge selected; it answers its id, its two packages and, every merge rule
/// checked over the two empty packages, no violations, with no findings (AR-627). Undo takes it
/// away, Redo brings it back as it was (AR-610).
#[test]
fn a_merge_is_held_by_the_receiving_package_as_one_undo_step_and_is_checked() {
    let mut s = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let before = snapshot(&s);
    let p = merging(&s, &sales, &shared);
    let out = s.execute("uml.package-merge.add", &p).unwrap().value;
    let id = out["id"].as_str().unwrap().to_string();
    let answer = json!({
        "id": id,
        "receiving_package": sales,
        "merged_package": shared,
        "status": "noViolations",
        "total": 0,
        "findings": [],
        "outcome": "created",
        "candidates": [],
    });
    assert_eq!(out, answer, "its id and packages, checked: no violations");
    let (m, receiver, target) = (obj(&s, &id), obj(&s, &sales), obj(&s, &shared));
    let st = s.doc();
    assert_eq!(st.class_of(m).unwrap(), archforge_uml::PACKAGE_MERGE);
    let held = |st: &Store| {
        (
            st.container(m).unwrap(),
            st.get(m, archforge_uml::package_merge::RECEIVING_PACKAGE).unwrap(),
            st.get(m, archforge_uml::package_merge::MERGED_PACKAGE).unwrap(),
        )
    };
    let want = (Some((receiver, archforge_uml::package::PACKAGE_MERGE)), Value::Ref(receiver), Value::Ref(target));
    assert_eq!(held(st), want, "held by the receiving package, naming the merged package");
    assert_eq!(s.view().selection, vec![m], "the new merge selected");
    assert_eq!(s.undo_label(), Some("Add package merge"), "one step, named for the command");
    let after = snapshot(&s);
    s.undo().unwrap();
    assert!(!s.doc().is_alive(m), "Undo takes the merge away");
    assert_eq!(snapshot(&s), before, "undone, the rows are as before");
    s.redo().unwrap();
    assert_eq!((snapshot(&s), held(s.doc())), (after, want), "redone, as it was");
}

/// A merge's ends are checked as an import's are: a class or a profile at either end is the wrong
/// end, a package merging itself is refused as `Itself`, an id of nothing naming its parameter;
/// another revision, or none, is refused as stale. Nothing changes and no undo step is recorded.
#[test]
fn a_wrong_end_a_self_merge_and_a_stale_revision_are_refused_with_nothing_recorded() {
    let mut s = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Persistence" }));
    let wrong = |end, kind| Some(Reason::WrongEnd { relationship: "package merge", end, kind });
    let cases = [
        (order.as_str(), shared.as_str(), "receiving_package", wrong(End::Source, "class"), "a package merge here joins packages only"),
        (sales.as_str(), profile.as_str(), "merged_package", wrong(End::Target, "profile"), "is a profile"),
        (sales.as_str(), sales.as_str(), "merged_package", Some(Reason::Itself { relationship: "package merge", kind: "package" }), "itself"),
        (sales.as_str(), "nope", "merged_package", None, "is not an id"),
    ];
    for (receiving, merged, key, want, said) in cases {
        let before = state(&s);
        let p = merging(&s, receiving, merged);
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-merge.add", &p) else { panic!("{p} is refused") };
        assert_eq!((error.key.as_deref(), &error.reason), (Some(key), &want), "{p}: {}", error.message);
        assert!(error.message.contains(said), "{p}: {}", error.message);
        assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
    }
    let read = token(&s);
    run(&mut s, "uml.package.add", json!({ "name": "Billing" }));
    for revision in [read, Json::Null] {
        let before = state(&s);
        let p = json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": revision });
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-merge.add", &p) else { panic!("{p} is refused") };
        assert!(matches!(error.reason, Some(Reason::StaleRevision { .. })), "{p}: {:?}", error.reason);
        assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
    }
}

/// `merge.general.C1`: Shared merging Sales is refused while Sales merges Shared, naming the cycle
/// it would close; through others too, named by the shortest route back, whichever merge a package
/// holds first. A diamond, two routes to one package, is no cycle, nor is a merge the other way
/// round between packages a merge does not lead back from (AR-610).
#[test]
fn a_cycle_of_merges_is_refused_naming_the_shortest_route() {
    let mut s = session();
    let [sales, shared, billing, ledger] = ["Sales", "Shared", "Billing", "Ledger"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    merge(&mut s, &sales, &shared);
    let (reason, message) = merge_refused(&mut s, &shared, &sales);
    assert_eq!(reason, violation("merge.general.C1", &["Model::Shared", "Model::Sales", "Model::Shared"]));
    let said = "merge.general.C1: the merge would close a cycle of merges, Model::Shared → Model::Sales → Model::Shared";
    assert!(message.starts_with(said), "{message}");
    // Sales → Shared → Billing → Ledger, and Sales → Ledger, added after: the short route is named.
    merge(&mut s, &shared, &billing);
    merge(&mut s, &billing, &ledger);
    merge(&mut s, &sales, &ledger);
    let (reason, _) = merge_refused(&mut s, &ledger, &sales);
    assert_eq!(reason, violation("merge.general.C1", &["Model::Ledger", "Model::Sales", "Model::Ledger"]), "the shortest route");
    let (reason, _) = merge_refused(&mut s, &billing, &sales);
    assert_eq!(reason, violation("merge.general.C1", &["Model::Billing", "Model::Sales", "Model::Shared", "Model::Billing"]));
    // Core merges Pricing, then Catalog; Pricing → Orders, and Catalog → Stock → Orders: a walk
    // that went deep first, down the merge Core holds last, would name the longer route.
    let [core, pricing, catalog, stock, orders] =
        ["Core", "Pricing", "Catalog", "Stock", "Orders"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    for (receiving, merged) in [(&core, &pricing), (&core, &catalog), (&pricing, &orders), (&catalog, &stock), (&stock, &orders)] {
        merge(&mut s, receiving, merged);
    }
    let (reason, _) = merge_refused(&mut s, &orders, &core);
    assert_eq!(reason, violation("merge.general.C1", &["Model::Orders", "Model::Core", "Model::Pricing", "Model::Orders"]), "breadth first");
    // A diamond: Sales reaches Ledger twice, and Shared merging Ledger is a third route, no cycle.
    merge(&mut s, &shared, &ledger);
    let other = run(&mut s, "uml.package.add", json!({ "name": "Other" }));
    merge(&mut s, &other, &sales);
}

/// A cycle of dependencies between packages is allowed where a cycle of merges between the same
/// packages is refused: Sales and Shared depend on each other, and Sales, Shared and Billing
/// depend round, yet Sales merges Shared and Shared Billing over them; Shared or Billing merging
/// Sales back is refused naming the shortest route of merges alone, never a dependency. Each
/// refusal leaves the dependencies, the rows, the revision and the history as they were: Undo then
/// takes away the merge before it, and Redo brings it back (AR-722).
#[test]
fn a_cycle_of_dependencies_is_allowed_beside_a_refused_cycle_of_merges_between_the_same_packages() {
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    for (client, supplier) in [(&sales, &shared), (&shared, &sales), (&shared, &billing), (&billing, &sales)] {
        run(&mut s, "uml.dependency.add", json!({ "client": client, "supplier": supplier }));
    }
    merge(&mut s, &sales, &shared);
    let before_last = snapshot(&s);
    merge(&mut s, &shared, &billing);
    let related = |s: &mut S| [&sales, &shared, &billing].map(|p| s.execute("uml.relationship.list", &json!({ "package": p })).unwrap().value);
    let (rows, listed) = (snapshot(&s), related(&mut s));
    let (reason, message) = merge_refused(&mut s, &shared, &sales);
    assert_eq!(reason, violation("merge.general.C1", &["Model::Shared", "Model::Sales", "Model::Shared"]), "{message}");
    let (reason, _) = merge_refused(&mut s, &billing, &sales);
    assert_eq!(
        reason,
        violation("merge.general.C1", &["Model::Billing", "Model::Sales", "Model::Shared", "Model::Billing"]),
        "by merges, not Billing's dependency"
    );
    assert_eq!(related(&mut s), listed, "the dependencies and merges as they were");
    s.undo().unwrap();
    assert_eq!(snapshot(&s), before_last, "Undo takes away the merge before the refusals");
    s.redo().unwrap();
    assert_eq!(snapshot(&s), rows, "and Redo brings it back");
}

/// `merge.general.C2` and `C3`: a package cannot merge a package that holds it, nor one it holds,
/// directly or deeper, each refused naming both packages by their paths; sibling packages, and
/// packages in different branches, merge (AR-610).
#[test]
fn merging_a_package_that_holds_the_other_either_way_is_refused() {
    let mut s = session();
    let sales = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let orders = run(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    let lines = run(&mut s, "uml.package.add", json!({ "name": "Lines", "parent": orders }));
    let billing = run(&mut s, "uml.package.add", json!({ "name": "Billing", "parent": sales }));
    let paths = ["Model::Sales", "Model::Sales::Orders", "Model::Sales::Orders::Lines"];
    let ancestor = "merge.general.C2: the merged package holds the receiving package";
    let descendant = "merge.general.C3: the receiving package holds the merged package";
    for (receiving, merged, rule, route, said) in [
        (&orders, &sales, "merge.general.C2", [paths[1], paths[0]], ancestor),
        (&lines, &sales, "merge.general.C2", [paths[2], paths[0]], ancestor),
        (&sales, &orders, "merge.general.C3", [paths[0], paths[1]], descendant),
        (&sales, &lines, "merge.general.C3", [paths[0], paths[2]], descendant),
    ] {
        let (reason, message) = merge_refused(&mut s, receiving, merged);
        assert_eq!(reason, violation(rule, &route), "{message}");
        assert!(message.starts_with(said), "{message}");
    }
    merge(&mut s, &lines, &billing);
    merge(&mut s, &billing, &orders);
}

/// A project that holds a cycle of merges already, as one from an earlier version or edited by
/// hand may: a new merge into it is still refused by the shortest cycle it would close, the walk
/// ending though it meets the cycle it starts on, and one that closes none is added (AR-610).
#[test]
fn a_loaded_cycle_of_merges_ends_the_walk_and_still_refuses_a_new_one() {
    let mut s = session();
    let [sales, shared, billing, ledger] = ["Sales", "Shared", "Billing", "Ledger"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let mut st = read_back(&s);
    let o = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    // Shared ⇄ Billing, and Billing → Sales, as stored.
    for (receiving, merged) in [(&shared, &billing), (&billing, &shared), (&billing, &sales)] {
        let (receiving, merged) = (o(&st, receiving), o(&st, merged));
        let m = st.create(archforge_uml::PACKAGE_MERGE).unwrap();
        st.set(m, archforge_uml::package_merge::MERGED_PACKAGE, Value::Ref(merged)).unwrap();
        st.push(receiving, archforge_uml::package::PACKAGE_MERGE, Value::Ref(m)).unwrap();
    }
    let mut s = over(st);
    let (reason, _) = merge_refused(&mut s, &sales, &shared);
    assert_eq!(reason, violation("merge.general.C1", &["Model::Sales", "Model::Shared", "Model::Billing", "Model::Sales"]));
    merge(&mut s, &ledger, &shared);
}

/// A cycle refusal stays bounded however long the cycle and however deep its packages (AR-610):
/// each path is cut at its start to the package's own end, the route keeps its first packages and
/// its last, the receiving package, counting those left out, and the message, the rule's id first,
/// says so. A route that fits is whole.
#[test]
fn a_long_cycle_of_deep_packages_is_refused_in_a_bounded_sentence_that_says_it_was_cut() {
    use archforge_uml::package_relationships::{MERGE_PATH_BYTES, MERGE_ROUTE_BYTES};
    let mut s = session();
    // Forty levels of packages named with sixty letters each, and under the deepest forty packages
    // merging one another in a chain.
    let mut parent = String::new();
    for level in 0..40 {
        parent = run(&mut s, "uml.package.add", json!({ "name": format!("{level:02}{}", "n".repeat(58)), "parent": parent }));
    }
    let chain: Vec<String> = (0..40).map(|i| run(&mut s, "uml.package.add", json!({ "name": format!("Link{i}"), "parent": parent }))).collect();
    for pair in chain.windows(2) {
        merge(&mut s, &pair[0], &pair[1]);
    }
    let (reason, message) = merge_refused(&mut s, &chain[39], &chain[0]);
    let Some(Reason::MergeViolation(v)) = reason else { panic!("{message}") };
    assert_eq!(v.rule, "merge.general.C1");
    assert!(v.route.iter().all(|p| p.len() <= MERGE_PATH_BYTES), "every path bounded");
    let route_bytes = v.route.join(" → ").len();
    assert!(route_bytes <= MERGE_ROUTE_BYTES, "the route with its arrows: {route_bytes}");
    assert!(message.len() <= MERGE_ROUTE_BYTES + 512, "{}", message.len());
    assert!(v.route[0].ends_with("::Link39") && v.route[0].starts_with('…'), "{}", v.route[0]);
    assert_eq!(v.route.first(), v.route.last(), "the receiving package first and last");
    assert_eq!(v.route[1].rsplit("::").next(), Some("Link0"), "then the merged package");
    assert!(v.omitted > 0 && v.route.len() + v.omitted == 41, "{} kept, {} left out", v.route.len(), v.omitted);
    assert!(message.starts_with("merge.general.C1: "), "{message}");
    assert!(message.contains(&format!("→ … and {} more packages → …", v.omitted)), "{message}");
    // A short cycle among the same deep packages is whole, each path cut alike.
    let (reason, message) = merge_refused(&mut s, &chain[1], &chain[0]);
    let Some(Reason::MergeViolation(v)) = reason else { panic!("{message}") };
    assert_eq!((v.route.len(), v.omitted), (3, 0), "{message}");
    assert!(!message.contains("more package"), "{message}");
}

/// A merge refusal's path is read from its package upward only as far as it is kept (AR-610): over
/// packages with no top, which reading the whole path would never finish, it stops once its names
/// fill the budget; and what it gives is what cutting the whole path gives, the end after `…` for a
/// long path, a short path whole.
#[test]
fn a_path_is_read_upward_only_as_far_as_it_is_kept() {
    use archforge_uml::package_relationships::{MERGE_PATH_BYTES, bounded_path_up};
    let mut s = session();
    let leaf = run(&mut s, "uml.package.add", json!({ "name": "Leaf" }));
    let leaf = obj(&s, &leaf);
    // The n-th name up, `len` bytes long.
    let name = |n: usize, len: usize| format!("{n:02}{}", "n".repeat(len - 2));
    // What cutting the whole path of `depth` names of `len` bytes, the leaf's last, gives.
    let cut = |depth: usize, len: usize| {
        let whole: Vec<String> = (0..depth).rev().map(|n| name(n, len)).collect();
        let whole = whole.join("::");
        if whole.len() <= MERGE_PATH_BYTES { whole } else { format!("…{}", &whole[whole.len() - (MERGE_PATH_BYTES - '…'.len_utf8())..]) }
    };
    // Each the same as cutting the whole path, two names of 127 bytes filling it exactly with a
    // third above.
    for (depth, len) in [(1, 60), (4, 60), (5, 60), (40, 60), (2, 127), (3, 127)] {
        let (mut height, mut ups) = (0usize, 0usize);
        let read = bounded_path_up(
            leaf,
            |_| {
                height += 1;
                name(height - 1, len)
            },
            |o| {
                ups += 1;
                (ups < depth).then_some(o)
            },
        );
        assert_eq!(*read, cut(depth, len), "{depth} deep, names of {len} bytes");
    }
    // No top at all: five names of 51 bytes and their four `::` pass 256 bytes, so the walk goes up
    // four times and stops, where reading the whole path would never end.
    let mut ups = 0usize;
    let read = bounded_path_up(
        leaf,
        |_| name(0, 51),
        |o| {
            ups += 1;
            assert!(ups <= 4, "read on past what is kept");
            Some(o)
        },
    );
    assert_eq!(ups, 4);
    assert!(read.starts_with('…') && read.len() <= MERGE_PATH_BYTES, "{read}");
}

/// A merge of `merged` held by `receiving`, as a loaded document may hold one, which no command
/// adds: a repeat, a cycle or one between packages that hold each other.
fn merging_stored(st: &mut Store, receiving: archforge_mof::Obj, merged: archforge_mof::Obj) -> archforge_mof::Obj {
    let m = st.create(PACKAGE_MERGE).unwrap();
    st.set(m, archforge_uml::package_merge::MERGED_PACKAGE, Value::Ref(merged)).unwrap();
    st.push(receiving, archforge_uml::package::PACKAGE_MERGE, Value::Ref(m)).unwrap();
    m
}

/// What the merge `m` holds: the package that holds it and under which property, its receiving
/// package and its merged package.
fn merge_stored(s: &S, m: archforge_mof::Obj) -> (Option<(archforge_mof::Obj, archforge_mof::PropId)>, Value, Value) {
    let st = s.doc();
    (
        st.container(m).unwrap(),
        st.get(m, archforge_uml::package_merge::RECEIVING_PACKAGE).unwrap(),
        st.get(m, archforge_uml::package_merge::MERGED_PACKAGE).unwrap(),
    )
}

/// The merge `m` from `receiving` to `merged` as a candidate of `uml.package-merge.add`: its id,
/// no name, its two packages and its current validation status as the detail (AR-611).
fn merge_candidate(m: &str, receiving: &str, merged: &str, status: &str) -> Json {
    json!({ "id": m, "name": "", "receiving_package": receiving, "merged_package": merged, "detail": { "status": status } })
}

/// The merge changed in place keeps its id: its receiving package, which then holds it in the old
/// one's place, and its merged package, each moved, a field left out keeping its value; turned the
/// other way round, it is not taken for the cycle it would close with itself. Each change is one
/// undo step named for the command, the merge selected, answered as one added is, checked with no
/// violations (AR-627): Undo puts back the rows as they were, Redo the change; a change of nothing leaves no
/// undo step (AR-611).
#[test]
fn a_changed_merge_keeps_its_id_and_moves_to_its_new_receiver_as_one_undo_step() {
    let mut s = session();
    let [sales, shared, billing, common] = ["Sales", "Shared", "Billing", "Common"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let id = merge(&mut s, &sales, &shared);
    let m = obj(&s, &id);
    let holds = |s: &S, p: &str| s.doc().list(obj(s, p), archforge_uml::package::PACKAGE_MERGE).unwrap();
    let steps = [
        (json!({ "receiving_package": billing }), &billing, &shared),
        (json!({ "merged_package": common }), &billing, &common),
        (json!({ "receiving_package": common, "merged_package": billing }), &common, &billing),
        (json!({ "receiving_package": sales, "merged_package": shared }), &sales, &shared),
        (json!({ "receiving_package": shared, "merged_package": sales }), &shared, &sales),
    ];
    for (fields, receiving, merged) in steps {
        let before = snapshot(&s);
        let p = change(&s, &id, fields);
        let out = s.execute("uml.package-merge.set", &p).unwrap().value;
        let ids = (&out["id"], &out["receiving_package"], &out["merged_package"], &out["status"], &out["total"], &out["findings"]);
        assert_eq!(ids, (&json!(id), &json!(receiving), &json!(merged), &json!("noViolations"), &json!(0), &json!([])), "{p}: {out}");
        assert!(out.get("outcome").is_none(), "{p}: no outcome, as an import's change has none");
        let receiver = obj(&s, receiving);
        let held = (Some((receiver, archforge_uml::package::PACKAGE_MERGE)), Value::Ref(receiver), Value::Ref(obj(&s, merged)));
        assert_eq!(merge_stored(&s, m), held, "{p}: held by its receiving package");
        let others = [&sales, &shared, &billing, &common].into_iter().filter(|p| *p != receiving);
        assert!(others.into_iter().all(|o| holds(&s, o).is_empty()), "{p}: no other package holds it");
        assert_eq!(holds(&s, receiving), vec![Value::Ref(m)], "{p}: held once");
        assert_eq!((s.view().selection.clone(), s.undo_label()), (vec![m], Some("Set package merge")), "{p}: selected, one step");
        let after = snapshot(&s);
        s.undo().unwrap();
        assert_eq!(snapshot(&s), before, "{p}: undone, the rows are as before");
        assert_eq!(obj(&s, &id), m, "{p}: undone, the same merge");
        s.redo().unwrap();
        assert_eq!((snapshot(&s), merge_stored(&s, m)), (after, held), "{p}: redone, as it was");
    }
    let before = state(&s);
    let p = change(&s, &id, json!({ "receiving_package": shared, "merged_package": sales }));
    s.execute("uml.package-merge.set", &p).unwrap();
    assert_eq!(state(&s), before, "{p}: a change of nothing, nothing changed and no undo step");
}

/// Every line of a changed merge follows its ends, as an import's does: on a diagram that shows
/// the new receiving package it is drawn from that package's node (AR-611).
#[test]
fn the_line_of_a_changed_merge_follows_its_ends() {
    let mut s = session();
    let ([_, sales, shared], [d, from, to]) = imports_on_a_diagram(&mut s);
    let billing = run(&mut s, "uml.package.add", json!({ "name": "Billing" }));
    let other = run(&mut s, "diagram.place", json!({ "diagram": d, "element": billing, "x": 800, "y": 0 }));
    let id = merge(&mut s, &sales, &shared);
    let e = run(&mut s, "diagram.connect", json!({ "diagram": d, "element": id, "source": from, "target": to }));
    let p = change(&s, &id, json!({ "receiving_package": billing }));
    s.execute("uml.package-merge.set", &p).unwrap();
    let ends = |s: &S| {
        (s.doc().get(obj(s, &e), archforge_diagram::edge::SOURCE).unwrap(), s.doc().get(obj(s, &e), archforge_diagram::edge::TARGET).unwrap())
    };
    assert_eq!(ends(&s), (Value::Ref(obj(&s, &other)), Value::Ref(obj(&s, &to))), "from the new receiver's node");
}

/// A change that would break a rule a new merge meets is refused, each with nothing changed and
/// no undo step, under the parameter of the end that moved: a package merging itself, a wrong end,
/// a cycle of merges it would close (C1), the merged package holding the receiving one (C2) or the
/// other way round (C3); moving it onto the two packages another merge joins the same way round is
/// refused under `relationship`, naming that one, typed as an import's is with the kind `package
/// merge`, by its packages as its line runs. Another revision, or none, is refused as stale before
/// the merge is looked at, and an id that is no merge under `relationship` (AR-611).
#[test]
fn a_merge_change_that_breaks_a_rule_or_repeats_another_is_refused_with_nothing_recorded() {
    let mut s = session();
    let [sales, shared, billing, common] = ["Sales", "Shared", "Billing", "Common"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let orders = run(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let moving = merge(&mut s, &sales, &shared);
    merge(&mut s, &shared, &billing);
    let other = merge(&mut s, &billing, &common);
    let import = add(&mut s, &billing, &common, "public");
    let itself = Some(Reason::Itself { relationship: "package merge", kind: "package" });
    let exists = Some(Reason::ConnectionExists { relationship: "package merge", existing: "Billing → Common".into() });
    let cases = [
        (json!({ "merged_package": sales }), "merged_package", itself.clone(), "itself".to_string()),
        (json!({ "receiving_package": shared }), "receiving_package", itself, "itself".into()),
        (
            json!({ "merged_package": order }),
            "merged_package",
            Some(Reason::WrongEnd { relationship: "package merge", end: End::Target, kind: "class" }),
            "is a class".into(),
        ),
        (
            json!({ "receiving_package": order }),
            "receiving_package",
            Some(Reason::WrongEnd { relationship: "package merge", end: End::Source, kind: "class" }),
            "joins packages only".into(),
        ),
        (
            json!({ "receiving_package": billing }),
            "receiving_package",
            violation("merge.general.C1", &["Model::Billing", "Model::Shared", "Model::Billing"]),
            "merge.general.C1: the merge would close a cycle of merges".into(),
        ),
        (
            json!({ "receiving_package": orders, "merged_package": sales }),
            "merged_package",
            violation("merge.general.C2", &["Model::Sales::Orders", "Model::Sales"]),
            "merge.general.C2: ".into(),
        ),
        (
            json!({ "merged_package": orders }),
            "merged_package",
            violation("merge.general.C3", &["Model::Sales", "Model::Sales::Orders"]),
            "C3".into(),
        ),
        (
            json!({ "receiving_package": billing, "merged_package": common }),
            "relationship",
            exists,
            format!("the package merge {other} joins these two packages this way already; select that one instead"),
        ),
    ];
    for (fields, key, want, said) in cases {
        let before = state(&s);
        let p = change(&s, &moving, fields);
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-merge.set", &p) else { panic!("{p} is refused") };
        assert_eq!((error.key.as_deref(), &error.reason), (Some(key), &want), "{p}: {}", error.message);
        assert!(error.message.contains(&said), "{p}: {}", error.message);
        assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
    }
    let read = token(&s);
    run(&mut s, "uml.package.add", json!({ "name": "Ledger" }));
    let current = s.token();
    let stale = Some(archforge_engine::Revision { history: read["history"].as_u64().unwrap(), revision: read["revision"].as_u64().unwrap() });
    for (revision, expected) in [(read, stale), (Json::Null, None)] {
        let before = state(&s);
        let p = json!({ "relationship": "nope", "merged_package": common, "expected_revision": revision });
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-merge.set", &p) else { panic!("{p} is refused") };
        assert_eq!((error.key.as_deref(), error.reason), (Some("expected_revision"), Some(Reason::StaleRevision { expected, current })), "{p}");
        assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
    }
    for no_merge in [import.as_str(), sales.as_str(), "nope"] {
        let before = state(&s);
        let p = change(&s, no_merge, json!({ "merged_package": common }));
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-merge.set", &p) else { panic!("{p} is refused") };
        assert_eq!(error.key.as_deref(), Some("relationship"), "{p}: {}", error.message);
        assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
    }
    let p = change(&s, &moving, json!({ "merged_package": common }));
    assert!(s.execute("uml.package-merge.set", &p).is_ok(), "on the revision read, onto no other merge's two packages");
}

/// A merge a loaded document holds that breaks a merge rule, here one of a cycle, is refused
/// whatever the change that keeps it so, a change of nothing included, under `relationship` with
/// the rule, the merge itself not counted; a change that mends it is made. A loaded merge whose end
/// that stays is no package of the model, a profile, is refused under `relationship` until that
/// end is given (AR-611).
#[test]
fn a_loaded_merge_that_breaks_a_rule_is_refused_until_a_change_mends_it() {
    let mut s = session();
    let [sales, shared, billing, ledger] = ["Sales", "Shared", "Billing", "Ledger"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let profile = run(&mut s, "uml.profile.add", json!({ "name": "Persistence" }));
    let mut st = read_back(&s);
    let o = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let (a, b, profile) = (o(&st, &sales), o(&st, &shared), o(&st, &profile));
    let [there, back, of_profile] = [(a, b), (b, a), (a, profile)].map(|(r, g)| merging_stored(&mut st, r, g));
    let [there, _back, of_profile] = [there, back, of_profile].map(|m| st.uuid(m).unwrap().to_string());
    let mut s = over(st);
    let cycle = violation("merge.general.C1", &["Model::Sales", "Model::Shared", "Model::Sales"]);
    for fields in [json!({}), json!({ "receiving_package": sales })] {
        let before = state(&s);
        let p = change(&s, &there, fields);
        let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-merge.set", &p) else { panic!("{p} is refused") };
        assert_eq!((error.key.as_deref(), &error.reason), (Some("relationship"), &cycle), "{p}: {}", error.message);
        assert_eq!(state(&s), before, "{p}: nothing changed and no undo step");
    }
    let wrong = Some(Reason::WrongEnd { relationship: "package merge", end: End::Target, kind: "profile" });
    let p = change(&s, &of_profile, json!({ "receiving_package": billing }));
    let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-merge.set", &p) else { panic!("{p} is refused") };
    assert_eq!((error.key.as_deref(), error.reason), (Some("relationship"), wrong), "{p}: {}", error.message);
    assert!(error.message.contains("the merge's merged_package is a profile"), "{}", error.message);
    let p = change(&s, &there, json!({ "merged_package": billing }));
    assert_eq!(s.execute("uml.package-merge.set", &p).unwrap().value["status"], "noViolations", "{p}: the cycle mended");
    let p = change(&s, &of_profile, json!({ "merged_package": ledger }));
    assert!(s.execute("uml.package-merge.set", &p).is_ok(), "{p}: that end given as well");
}

/// `uml.relationship.list` given a package lists its merges, those it holds and those of it, each
/// once beside its imports, with its id, kind, receiving and merged package, current validation
/// status, description and findings: every merge rule checked over its receiving package's merges,
/// no violations for packages that hold nothing (401-16), and violations for a merge of a loaded
/// cycle (AR-611).
#[test]
fn a_packages_merges_either_way_are_listed_with_their_status() {
    let mut s = session();
    let [sales, shared, billing, other] = ["Sales", "Shared", "Billing", "Other"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let out = merge(&mut s, &sales, &shared);
    let into = merge(&mut s, &billing, &sales);
    let import = add(&mut s, &sales, &shared, "public");
    merge(&mut s, &shared, &other);
    let list = |s: &mut S, pkg: &str| s.execute("uml.relationship.list", &json!({ "package": pkg })).unwrap().value["relationships"].clone();
    let listed = list(&mut s, &sales);
    let mut ids: Vec<&str> = listed.as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
    ids.sort_unstable();
    let mut want = [out.as_str(), into.as_str(), import.as_str()];
    want.sort_unstable();
    assert_eq!(ids, want, "its merges either way and its import, nothing else");
    let by = |listed: &Json, id: &str| listed.as_array().unwrap().iter().find(|r| r["id"] == id).unwrap().clone();
    let described = json!({ "id": into, "kind": "package_merge", "receiving": billing, "merged": sales, "status": "noViolations", "description": "", "findings": [] });
    assert_eq!(by(&listed, &into), described);
    assert_eq!(by(&listed, &out)["receiving"], json!(sales));
    // Shared → Sales as a loaded document may hold it, closing a cycle with Sales → Shared.
    let mut st = read_back(&s);
    let (a, b) = (st.by_uuid(Uuid::parse(&shared).unwrap()).unwrap(), st.by_uuid(Uuid::parse(&sales).unwrap()).unwrap());
    let back = merging_stored(&mut st, a, b);
    let back = st.uuid(back).unwrap().to_string();
    let mut s = over(st);
    let listed = list(&mut s, &sales);
    let status = |id: &str| by(&listed, id)["status"].clone();
    assert_eq!([status(&out), status(&back), status(&into)], [json!("violations"), json!("violations"), json!("noViolations")]);
}

/// What `st` breaks as stored of the merge rules about a merge's two packages alone
/// ([`archforge_uml::package_relationships::invalid_stored`]): each violation by its rule and route,
/// and how many there are in all; none for a model that keeps them.
fn invalid(st: &Store) -> Option<(Vec<(&'static str, Vec<String>)>, usize)> {
    let found = archforge_uml::package_relationships::invalid_stored(st)?;
    let each = found.violations.iter().map(|v| (v.rule, v.route.iter().map(ToString::to_string).collect())).collect();
    Some((each, found.total))
}

/// AR-631: a model whose stored merges break a rule about their two packages alone, which no edit
/// makes, is an invalid stored model: each merge of a cycle (Sales ⇄ Shared, Stock → Audit → Tax →
/// Stock, and Ledger merging itself) by the shortest cycle back to it, a merge into a package that
/// holds the receiving one (C2) and one into a package it holds (C3), in the order of the merges'
/// ids whatever order the store holds them in, as a merge's status reads them. A merge that only
/// reaches a cycle (Billing → Sales), one between packages beside each other and one that joins no
/// two packages are none of them.
#[test]
fn stored_merges_in_a_cycle_or_holding_one_another_make_an_invalid_stored_model() {
    let mut s = session();
    let [sales, shared, billing, ledger] = ["Sales", "Shared", "Billing", "Ledger"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let [stock, audit, tax] = ["Stock", "Audit", "Tax"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let orders = run(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    let lines = run(&mut s, "uml.package.add", json!({ "name": "Lines", "parent": shared }));
    merge(&mut s, &billing, &sales);
    merge(&mut s, &ledger, &billing);
    assert_eq!(invalid(s.doc()), None, "merges that break no rule about their packages");
    let mut st = read_back(&s);
    let o = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let ends = [
        (&sales, &shared),
        (&shared, &sales),
        (&stock, &audit),
        (&audit, &tax),
        (&tax, &stock),
        (&ledger, &ledger),
        (&orders, &sales),
        (&shared, &lines),
    ];
    for (receiving, merged) in ends {
        let (receiving, merged) = (o(&st, receiving), o(&st, merged));
        merging_stored(&mut st, receiving, merged);
    }
    // A merge that names no merged package joins no two packages.
    let open = st.create(PACKAGE_MERGE).unwrap();
    st.push(o(&st, &billing), archforge_uml::package::PACKAGE_MERGE, Value::Ref(open)).unwrap();
    let route = |r: &[&str]| r.iter().map(|p| format!("Model::{p}")).collect::<Vec<_>>();
    let expected = vec![
        ("merge.general.C1", route(&["Sales", "Shared", "Sales"])),
        ("merge.general.C1", route(&["Shared", "Sales", "Shared"])),
        ("merge.general.C1", route(&["Stock", "Audit", "Tax", "Stock"])),
        ("merge.general.C1", route(&["Audit", "Tax", "Stock", "Audit"])),
        ("merge.general.C1", route(&["Tax", "Stock", "Audit", "Tax"])),
        ("merge.general.C1", route(&["Ledger", "Ledger"])),
        ("merge.general.C2", route(&["Sales::Orders", "Sales"])),
        ("merge.general.C3", route(&["Shared", "Shared::Lines"])),
    ];
    assert_eq!(invalid(&st), Some((expected.clone(), 8)));
    // The same rows read back with the merges' rows the other way round: the store holds them in the
    // opposite order, and they are named in the same.
    let (tables, junctions) = tables();
    let mut rows = archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap();
    rows.tables[tables.iter().position(|t| t.class == PACKAGE_MERGE).unwrap()].reverse();
    let mut reversed = store(9000);
    archforge_mof::rows::restore(&mut reversed, &rows, &tables, &junctions).unwrap();
    assert_eq!(invalid(&reversed), Some((expected, 8)));
    let mut s = over(st);
    let listed = s.execute("uml.relationship.list", &json!({ "package": sales })).unwrap().value["relationships"].clone();
    let statuses = listed.as_array().unwrap().iter().filter(|r| r["receiving"] != json!(billing)).map(|r| r["status"].clone());
    assert_eq!(statuses.collect::<Vec<_>>(), vec![json!("violations"); 3], "{listed}");
}

/// AR-631: a chain of packages twenty thousand deep, each merging the package it holds (C3), is an
/// invalid stored model of every one of those merges, each the receiving package holding its
/// merged one, never the other way round, found in one walk of the packages and their owners well
/// within a generous bound, there to catch a hang.
#[test]
fn a_deep_chain_of_packages_each_merging_the_one_it_holds_is_checked_in_one_walk() {
    const DEPTH: usize = 20_000;
    let mut st = read_back(&session());
    let mut owner = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
    let mut chain = Vec::with_capacity(DEPTH);
    for level in 0..DEPTH {
        let p = st.create(archforge_uml::PACKAGE).unwrap();
        st.set(p, archforge_uml::named_element::NAME, Value::str(&format!("P{level}"))).unwrap();
        let prop = if level == 0 { archforge_core::model::MEMBER } else { archforge_uml::package::PACKAGED_ELEMENT };
        st.push(owner, prop, Value::Ref(p)).unwrap();
        chain.push(p);
        owner = p;
    }
    for pair in chain.windows(2) {
        merging_stored(&mut st, pair[0], pair[1]);
    }
    let started = std::time::Instant::now();
    let (violations, total) = invalid(&st).unwrap();
    let took = started.elapsed();
    assert_eq!((violations.len(), total), (archforge_engine::InvalidStoredModel::KEPT, DEPTH - 1));
    assert!(violations.iter().all(|(rule, _)| *rule == "merge.general.C3"), "{:?}", &violations[..2]);
    assert!(took < std::time::Duration::from_secs(30), "{took:?}");
}

/// AR-631: merges that break only the rules about what their packages hold (Shared's Order's id
/// static, Sales's not, against the property C1) make no invalid stored model: the merge's status
/// and findings say them. A model of many broken merges names the first hundred and counts
/// them all.
#[test]
fn only_content_rules_broken_make_no_invalid_stored_model_and_many_are_counted() {
    let (mut s, [sales, shared, _]) = orders(&["id"]);
    let m = merge(&mut s, &sales, &shared);
    assert_eq!(invalid(s.doc()), None);
    let page = findings(&mut s, &m, json!({}));
    assert_eq!(page["status"], "violations", "{page}");
    assert!(page["findings"].as_array().unwrap().iter().any(|f| f["rule"] == "merge.property.C1"), "{page}");
    let mut st = read_back(&session());
    let root = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
    for _ in 0..103 {
        let p = st.create(archforge_uml::PACKAGE).unwrap();
        st.push(root, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
        merging_stored(&mut st, p, p);
    }
    let (violations, total) = invalid(&st).unwrap();
    assert_eq!((violations.len(), total), (archforge_engine::InvalidStoredModel::KEPT, 103));
}

/// A merge added again between the same two packages in the same order is the one there is,
/// selected as `selected` with nothing changed and no undo step, its candidate's detail its checked
/// status (401-16);
/// the other way round and an import of the same two are no match, so one is added, `created`.
/// Several, as a loaded document may hold them, give `choiceRequired` with every candidate and
/// nothing changed; `existing` picks one, and one that does not join the two is refused as a
/// stale choice naming those that do. Each kind matches only its own metaclass (AR-611).
#[test]
fn a_merge_added_again_is_reused_and_several_need_a_choice() {
    use archforge_uml::matches::Kind;
    let mut built = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut built, "uml.package.add", json!({ "name": n })));
    let import = add(&mut built, &sales, &shared, "public");
    let p = merging(&built, &sales, &shared);
    let created = built.execute("uml.package-merge.add", &p).unwrap().value;
    assert_eq!((&created["outcome"], &created["candidates"]), (&json!("created"), &json!([])), "the import of the two is no match");
    let first = created["id"].as_str().unwrap().to_string();
    let (i, m) = (obj(&built, &import), obj(&built, &first));
    assert_eq!((Kind::PackageMerge.ends(built.doc(), i), Kind::PackageImport.ends(built.doc(), m)), (None, None), "never the other's");
    assert_eq!(Kind::PackageMerge.ends(built.doc(), m), Some((obj(&built, &sales), obj(&built, &shared))));
    let alone = merge_candidate(&first, &sales, &shared, "noViolations");
    for existing in [Json::Null, json!(first)] {
        run(&mut built, "view.select", json!({ "ids": [] }));
        let before = state(&built);
        let mut p = merging(&built, &sales, &shared);
        p["existing"] = existing.clone();
        let out = built.execute("uml.package-merge.add", &p).unwrap().value;
        assert_eq!((&out["id"], &out["outcome"], &out["candidates"]), (&json!(first), &json!("selected"), &json!([alone])), "existing {existing}");
        assert_eq!((&out["status"], &out["total"]), (&json!("noViolations"), &json!(0)), "answered with its rules checked");
        assert_eq!(state(&built), before, "existing {existing}: nothing changed and no undo step");
        assert_eq!(built.view().selection, [m], "existing {existing}: selected");
    }
    let p = merging(&built, &shared, &sales);
    let back = built.execute("uml.package-merge.add", &p);
    assert!(back.is_err(), "the other way round closes a cycle: refused, never matched");
    // A second Sales → Shared, as a loaded document may hold it.
    let mut st = read_back(&built);
    let (from, to) = (st.by_uuid(Uuid::parse(&sales).unwrap()).unwrap(), st.by_uuid(Uuid::parse(&shared).unwrap()).unwrap());
    let second = merging_stored(&mut st, from, to);
    let second = st.uuid(second).unwrap().to_string();
    let mut s = over(st);
    let before = state(&s);
    let ask = s.execute("uml.package-merge.add", &merging(&s, &sales, &shared)).unwrap().value;
    let mut all = [merge_candidate(&first, &sales, &shared, "noViolations"), merge_candidate(&second, &sales, &shared, "noViolations")];
    all.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let mut got = ask["candidates"].as_array().unwrap().clone();
    got.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    assert_eq!((&ask["id"], &ask["outcome"], got.as_slice()), (&Json::Null, &json!("choiceRequired"), all.as_slice()));
    assert_eq!(state(&s), before, "nothing changed and no undo step");
    let mut p = merging(&s, &sales, &shared);
    p["existing"] = json!(second);
    let picked = s.execute("uml.package-merge.add", &p).unwrap().value;
    assert_eq!((&picked["id"], &picked["outcome"]), (&json!(second), &json!("selected")));
    assert_eq!(state(&s), before, "picked with nothing changed and no undo step");
    let mut p = merging(&s, &sales, &shared);
    p["existing"] = json!(import);
    let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-merge.add", &p) else { panic!("{p} is refused") };
    assert_eq!(error.key.as_deref(), Some("existing"), "{}", error.message);
    assert!(matches!(error.reason, Some(Reason::StaleChoice { ref candidates }) if candidates.len() == 2), "{:?}", error.reason);
    assert!(error.message.contains("is no package merge from Sales to Shared"), "{}", error.message);
    assert_eq!(state(&s), before, "refused with nothing changed");
}

/// A session with the packages Sales, Shared and the empty Billing, Sales and Shared each holding a
/// class Order with the attributes id and code, Shared's static when `differ` names them; their ids.
fn orders(differ: &[&str]) -> (S, [String; 3]) {
    orders_in(session(), differ)
}

/// [`orders`] made in `s`, a session over a store with the project's Model.
fn orders_in(mut s: S, differ: &[&str]) -> (S, [String; 3]) {
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    for (package, in_shared) in [(&sales, false), (&shared, true)] {
        let order = run(&mut s, "uml.class.add", json!({ "package": package, "name": "Order" }));
        for name in ["id", "code"] {
            let is_static = in_shared && differ.contains(&name);
            run(&mut s, "uml.attribute.add", json!({ "class": order, "name": name, "type": "Integer", "static": is_static }));
        }
    }
    (s, [sales, shared, billing])
}

/// The merge change of the merge `m` with `fields`, which must be refused under `key` with nothing
/// changed and no undo step; the reason it gives and its message.
fn change_refused(s: &mut S, m: &str, fields: Json, key: &str) -> (Option<Reason>, String) {
    let before = state(s);
    let p = change(s, m, fields);
    let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-merge.set", &p) else { panic!("{p} is refused") };
    assert_eq!(state(s), before, "{p}: nothing changed and no undo step");
    assert_eq!(error.key.as_deref(), Some(key), "{p}: {}", error.message);
    (error.reason, error.message)
}

/// The status, total and property C1 findings of a merge's answer `out`, each finding by its
/// status and paths.
fn broken(out: &Json) -> (&Json, &Json, Vec<(&Json, &Json)>) {
    let findings = out["findings"].as_array().unwrap().iter();
    let c1 = findings.filter(|f| f["rule"] == "merge.property.C1").map(|f| (&f["status"], &f["paths"])).collect();
    (&out["status"], &out["total"], c1)
}

/// A merge that breaks a merge rule is stored, never refused (owner, 2026-12-03, AR-627): Shared's
/// Order's id static and Sales's not break the property C1, so the merge is added as one undo step,
/// answering `violations` with the finding, which names the two attributes by their paths, and C5
/// following it; undo takes it away. Changing a merge onto Shared, or changing nothing of it then,
/// is answered alike. Without the difference both answer no violations.
#[test]
fn a_merge_that_breaks_a_rule_is_stored_answering_violations_with_its_findings() {
    let id = (json!("violation"), json!(["Model::Sales::Order::id", "Model::Shared::Order::id"]));
    let expected = (&json!("violations"), &json!(2), vec![(&id.0, &id.1)]);
    let (mut s, [sales, shared, billing]) = orders(&["id"]);
    let before = snapshot(&s);
    let out = s.execute("uml.package-merge.add", &merging(&s, &sales, &shared)).unwrap().value;
    assert_eq!(broken(&out), expected, "{out}");
    assert_eq!(out["outcome"], "created", "{out}");
    assert_eq!(s.undo_label(), Some("Add package merge"), "stored as one undo step");
    s.undo().unwrap();
    assert_eq!(snapshot(&s), before, "undo takes it away");
    let m = merge(&mut s, &sales, &billing);
    let changed = s.execute("uml.package-merge.set", &change(&s, &m, json!({ "merged_package": shared }))).unwrap().value;
    assert_eq!(broken(&changed), expected, "{changed}");
    let label = s.undo_label().map(str::to_string);
    let same = s.execute("uml.package-merge.set", &change(&s, &m, json!({}))).unwrap().value;
    assert_eq!((broken(&same), s.undo_label().map(str::to_string)), (expected, label), "a change of nothing: no undo step");
    let (mut s, [sales, shared, billing]) = orders(&[]);
    let m = merge(&mut s, &sales, &billing);
    let p = change(&s, &m, json!({ "merged_package": shared }));
    assert_eq!(s.execute("uml.package-merge.set", &p).unwrap().value["status"], "noViolations", "{p}");
}

/// A merge that a broken merge of the same receiving package stands beside is stored too (owner,
/// 2026-12-03, AR-627): with Sales merging Shared stored, breaking the property C1, Sales merging
/// Billing, which breaks nothing itself, is added as one undo step, answering `violations` with the
/// stored merge's finding, since the check covers every merge of the receiving package.
#[test]
fn a_stored_merge_in_violation_does_not_stop_another_merge_of_its_package() {
    let (mut s, [sales, shared, billing]) = orders(&["id"]);
    s.execute("uml.package-merge.add", &merging(&s, &sales, &shared)).unwrap();
    let out = s.execute("uml.package-merge.add", &merging(&s, &sales, &billing)).unwrap().value;
    let id = (json!("violation"), json!(["Model::Sales::Order::id", "Model::Shared::Order::id"]));
    assert_eq!((broken(&out).0, broken(&out).2), (&json!("violations"), vec![(&id.0, &id.1)]), "{out}");
    assert_eq!((&out["outcome"], &out["merged_package"]), (&json!("created"), &json!(billing)), "{out}");
    assert_eq!(s.undo_label(), Some("Add package merge"), "stored as one undo step");
}

/// A merge whose rules leave checks unresolved is stored, not fully verified (AR-627): a hundred
/// attributes typed in Sales's Order and untyped in Shared's leave a hundred C6 checks and C5
/// unresolved, so the answer gives the total, 101, and the first page of 100 findings in the
/// findings' order, by path, then by their sources, each with its rule, status, subjects, paths and
/// the paths' names; the last in that order is left to the full listing. The merge is one undo
/// step. Changed onto Shared, a merge is answered alike.
#[test]
fn a_not_fully_verified_merge_is_stored_with_its_total_and_first_page() {
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    for (package, ty) in [(&sales, "Integer"), (&shared, "")] {
        let order = run(&mut s, "uml.class.add", json!({ "package": package, "name": "Order" }));
        for i in 0..100 {
            run(&mut s, "uml.attribute.add", json!({ "class": order, "name": format!("a{i:02}"), "type": ty }));
        }
    }
    let p = merging(&s, &sales, &shared);
    let out = s.execute("uml.package-merge.add", &p).unwrap().value;
    assert_eq!((&out["status"], &out["total"], &out["outcome"]), (&json!("notFullyVerified"), &json!(101), &json!("created")), "{out}");
    let page = out["findings"].as_array().unwrap();
    assert_eq!(page.len(), 100, "the first page");
    let key = |f: &Json| (f["paths"][0].as_str().unwrap().to_string(), f["subjects"].to_string());
    let mut sorted = page.clone();
    sorted.sort_by_key(key);
    assert_eq!(page, &sorted, "in the findings' order");
    let fields = |f: &Json| f.as_object().unwrap().keys().cloned().collect::<Vec<String>>();
    assert!(page.iter().all(|f| fields(f) == ["path_names", "paths", "rule", "status", "subjects"]), "{}", page[0]);
    let c6 = page.iter().filter(|f| f["rule"] == "merge.general.C6" && f["status"] == "unresolved").count();
    let c5: Vec<&Json> = page.iter().filter(|f| f["rule"] == "merge.general.C5").collect();
    assert_eq!((c6, c5.len()), (99, 1), "99 of the C6 findings and C5 on the page");
    assert_eq!((&c5[0]["status"], &c5[0]["subjects"]), (&json!("unresolved"), &json!([out["id"]])));
    assert!(page.iter().all(|f| key(f) < ("Sales::Order::a99".into(), String::new())), "a99 last, left off the page");
    assert_eq!(s.undo_label(), Some("Add package merge"), "stored as one undo step");
    s.undo().unwrap();
    let m = merge(&mut s, &sales, &billing);
    let p = change(&s, &m, json!({ "merged_package": shared }));
    let changed = s.execute("uml.package-merge.set", &p).unwrap().value;
    assert_eq!(
        (&changed["status"], &changed["total"], changed["findings"].as_array().map(Vec::len)),
        (&json!("notFullyVerified"), &json!(101), Some(100))
    );
}

/// A session with the packages Sales and Shared, each holding a class Order with the attributes
/// `a000` to the `n`th, typed Integer in Sales's and untyped in Shared's, so Sales merging Shared
/// leaves `n` C6 checks and C5 unresolved; their ids, and the dependency Sales → Shared.
fn untyped(n: usize) -> (S, [String; 3]) {
    let mut s = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    for (package, ty) in [(&sales, "Integer"), (&shared, "")] {
        let order = run(&mut s, "uml.class.add", json!({ "package": package, "name": "Order" }));
        for i in 0..n {
            run(&mut s, "uml.attribute.add", json!({ "class": order, "name": format!("a{i:03}"), "type": ty }));
        }
    }
    let dependency = run(&mut s, "uml.dependency.add", json!({ "client": sales, "supplier": shared }));
    (s, [sales, shared, dependency])
}

/// The page of the findings of the merge `m` that `more` asks for, which must be answered with
/// nothing changed and no undo step (AR-628).
fn findings(s: &mut S, m: &str, more: Json) -> Json {
    let before = state(s);
    let mut p = json!({ "relationship": m });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let out = s.execute("uml.package-merge.findings", &p).unwrap_or_else(|e| panic!("{p}: {e}")).value;
    assert_eq!(state(s), before, "{p}: it only reads, no undo step");
    out
}

/// The page of the findings of the merge `m` that `more` asks for, which must be refused under
/// `cursor` with nothing changed: the reason it gives and its message.
fn findings_refused(s: &mut S, m: &str, more: Json) -> (Option<Reason>, String) {
    let before = state(s);
    let mut p = json!({ "relationship": m });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-merge.findings", &p) else { panic!("{p} is refused") };
    assert_eq!(state(s), before, "{p}: nothing changed");
    assert_eq!(error.key.as_deref(), Some("cursor"), "{p}: {}", error.message);
    (error.reason, error.message)
}

/// The findings' order: by their first path, then by their subjects.
fn finding_key(f: &Json) -> (String, String) {
    (f["paths"][0].as_str().unwrap().to_string(), f["subjects"].to_string())
}

/// Every finding of a merge is listed through `uml.package-merge.findings`, a page at a time
/// (AR-628): 130 attributes typed in Sales's Order and untyped in Shared's leave 131 findings; the
/// merge's answer gives the first 100 and the cursor of the next page, which the query continues
/// with the last 31, its `offset` 100 and no next cursor. Listed from the start seven at a time,
/// every page but the last gives the cursor of the next, and the pages together are the merge's
/// answer's first page and the query's last: every finding once, in the findings' order. Each page
/// gives the merge, its status and the total, and changes nothing; the merge rules are checked once
/// for all the pages of one model, the result kept in the view.
#[test]
fn every_merge_finding_is_listed_once_in_order_page_after_page() {
    let (mut s, [sales, shared, _]) = untyped(130);
    let out = s.execute("uml.package-merge.add", &merging(&s, &sales, &shared)).unwrap().value;
    let m = out["id"].as_str().unwrap().to_string();
    assert_eq!((&out["total"], out["findings"].as_array().map(Vec::len)), (&json!(131), Some(100)), "{out}");
    let cursor = out["next_cursor"].as_str().expect("a cursor past the first page").to_string();
    let rest = findings(&mut s, &m, json!({ "cursor": cursor }));
    let meta = |page: &Json| {
        (page["relationship"].clone(), page["status"].clone(), page["total"].clone(), page["offset"].clone(), page["page_size"].clone())
    };
    assert_eq!(meta(&rest), (json!(m), json!("notFullyVerified"), json!(131), json!(100), json!(100)), "{rest}");
    assert_eq!(rest["findings"].as_array().map(Vec::len), Some(31), "the last 31");
    assert!(rest.get("next_cursor").is_none(), "the last page has no next cursor: {rest}");
    let mut whole: Vec<Json> = out["findings"].as_array().unwrap().iter().chain(rest["findings"].as_array().unwrap()).cloned().collect();
    let mut sorted = whole.clone();
    sorted.sort_by_key(finding_key);
    sorted.dedup();
    assert_eq!((whole.len(), &whole), (131, &sorted), "every finding once, in the findings' order");
    // The check the first page ran, kept in the view for the model as it is (one per model).
    let kept = |s: &S| {
        let at = (s.token().history, s.doc().changes(), obj(s, &sales));
        s.view().kept.get::<archforge_uml::merge::Checked>(at).expect("the check kept for this model")
    };
    let (mut paged, mut cursor, mut pages, mut first) = (Vec::new(), None::<String>, 0, None);
    loop {
        let more = cursor.map_or_else(|| json!({ "page_size": 7 }), |c| json!({ "page_size": 7, "cursor": c }));
        let page = findings(&mut s, &m, more);
        let checked = kept(&s);
        assert!(std::sync::Arc::ptr_eq(first.get_or_insert_with(|| checked.clone()), &checked), "page {pages}: checked once, not again");
        assert_eq!(meta(&page), (json!(m), json!("notFullyVerified"), json!(131), json!(pages * 7), json!(7)), "{page}");
        paged.extend(page["findings"].as_array().unwrap().iter().cloned());
        pages += 1;
        match page.get("next_cursor") {
            Some(next) => {
                assert_eq!(page["findings"].as_array().map(Vec::len), Some(7), "a full page before the last");
                cursor = Some(next.as_str().unwrap().to_string());
            }
            None => break,
        }
    }
    assert_eq!((pages, paged.len()), (19, 131), "18 full pages and the last 5");
    assert_eq!(paged, whole, "the same findings in the same order");
    let first = findings(&mut s, &m, json!({}));
    whole.truncate(100);
    assert_eq!((&first["offset"], first["findings"].as_array().unwrap()), (&json!(0), &whole), "the first page, as the merge's answer gave it");
    assert!(first.get("next_cursor").is_some(), "{first}");
}

/// A merge changed or converted to has its findings continued alike (AR-628): `uml.package-merge.set`
/// onto Shared and a dependency converted into a merge answer the cursor of the page after their
/// first, which the query continues with the last 31; a merge whose 100 findings, 99 attributes of
/// Billing's Order untyped and C5, fit one page gets none.
#[test]
fn a_changed_or_converted_merge_hands_out_the_cursor_of_its_next_page() {
    let (mut s, [sales, shared, _]) = untyped(130);
    let billing = run(&mut s, "uml.package.add", json!({ "name": "Billing" }));
    let order = run(&mut s, "uml.class.add", json!({ "package": billing, "name": "Order" }));
    for i in 0..99 {
        run(&mut s, "uml.attribute.add", json!({ "class": order, "name": format!("a{i:03}"), "type": "" }));
    }
    let m = merge(&mut s, &sales, &billing);
    let p = change(&s, &m, json!({}));
    let fits = s.execute("uml.package-merge.set", &p).unwrap().value;
    assert_eq!(fits["total"], 100, "{fits}");
    assert!(fits.get("next_cursor").is_none(), "one page: {fits}");
    let p = change(&s, &m, json!({ "merged_package": shared }));
    let changed = s.execute("uml.package-merge.set", &p).unwrap().value;
    let cursor = changed["next_cursor"].as_str().expect("a cursor past the first page");
    let rest = findings(&mut s, &m, json!({ "cursor": cursor }));
    assert_eq!((&rest["offset"], rest["findings"].as_array().map(Vec::len)), (&json!(100), Some(31)), "{rest}");
    let (mut s, [_, _, dependency]) = untyped(130);
    let p = json!({ "relationship": dependency, "target_kind": "package_merge" });
    let preview = s.execute("uml.relationship.convert.preview", &p).unwrap().value;
    assert_eq!(preview["validation"]["total"], 131, "{}", preview["validation"]);
    assert!(preview["validation"].get("next_cursor").is_none(), "a preview, which no model holds, gives none");
    let p = json!({ "relationship": dependency, "target_kind": "package_merge", "token": preview["token"] });
    let applied = s.execute("uml.relationship.convert.apply", &p).unwrap().value;
    let cursor = applied["validation"]["next_cursor"].as_str().expect("a cursor past the first page");
    let m = applied["id"].as_str().unwrap().to_string();
    let rest = findings(&mut s, &m, json!({ "cursor": cursor }));
    assert_eq!((&rest["offset"], rest["findings"].as_array().map(Vec::len)), (&json!(100), Some(31)), "{rest}");
}

/// A page holds 1 to 100 findings (AR-628): a page size of 0 or of 101 is refused, naming the
/// range, with nothing changed; 1 and 100 are answered.
#[test]
fn a_page_size_outside_one_to_a_hundred_is_refused() {
    let (mut s, [sales, shared, _]) = orders(&["id"]);
    let m = merge(&mut s, &sales, &shared);
    for size in [0, 101] {
        let before = state(&s);
        let p = json!({ "relationship": m, "page_size": size });
        let got = s.execute("uml.package-merge.findings", &p);
        assert!(matches!(&got, Err(EngineError::OutOfRange { key, range }) if key == "page_size" && range == "1..100"), "{size}: {got:?}");
        assert_eq!(state(&s), before, "{size}: nothing changed");
    }
    for size in [1usize, 100] {
        let page = findings(&mut s, &m, json!({ "page_size": size }));
        assert_eq!(page["findings"].as_array().map(Vec::len), Some(size.min(2)), "{page}");
    }
}

/// A cursor is bound to the model it was read from (AR-628): after a change, and still after that
/// change is undone, or in another session over the same model, it is refused as `ExpiredResult`,
/// never answered with what the model holds now; one read again is answered. The cursor is checked
/// before the merge: with the merge's own creation undone it is still `ExpiredResult`, while a
/// current cursor given with the id of no merge is refused under `relationship`.
#[test]
fn a_cursor_read_before_a_change_or_in_another_session_is_expired() {
    let expired = |reason: Option<Reason>, message: String| {
        assert_eq!(reason, Some(Reason::ExpiredResult), "{message}");
        assert!(message.starts_with("expiredResult: the model has changed"), "{message}");
    };
    let (mut s, [sales, shared, _]) = orders(&["id"]);
    let m = merge(&mut s, &sales, &shared);
    let page = findings(&mut s, &m, json!({ "page_size": 1 }));
    let cursor = page["next_cursor"].as_str().unwrap().to_string();
    assert_eq!(findings(&mut s, &m, json!({ "cursor": cursor }))["offset"], 1, "unchanged, it continues");
    // Another session over the same model, made by the same commands: only the session differs.
    let (mut other, [sales, shared, _]) = orders(&["id"]);
    let same = merge(&mut other, &sales, &shared);
    assert_eq!((&same, other.doc().changes()), (&m, s.doc().changes()), "the same model, ids, changes and all");
    let theirs = findings(&mut other, &same, json!({ "page_size": 1 }))["next_cursor"].as_str().unwrap().to_string();
    let (reason, message) = findings_refused(&mut s, &m, json!({ "cursor": theirs }));
    expired(reason, message);
    run(&mut s, "uml.package.add", json!({ "name": "Audit" }));
    let (reason, message) = findings_refused(&mut s, &m, json!({ "cursor": cursor }));
    expired(reason, message);
    s.undo().unwrap();
    let (reason, message) = findings_refused(&mut s, &m, json!({ "cursor": cursor }));
    expired(reason, message);
    let again = findings(&mut s, &m, json!({ "page_size": 1 }))["next_cursor"].as_str().unwrap().to_string();
    assert_eq!(findings(&mut s, &m, json!({ "cursor": again }))["offset"], 1, "read again, it continues");
    // The merge's own creation undone: still expired, never refused as a merge that is gone.
    let (mut s, [sales, shared, _]) = orders(&["id"]);
    let m = merge(&mut s, &sales, &shared);
    let cursor = findings(&mut s, &m, json!({ "page_size": 1 }))["next_cursor"].as_str().unwrap().to_string();
    let nothing = "00000000-0000-0000-0000-000000000001";
    let p = json!({ "relationship": nothing, "cursor": cursor });
    let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-merge.findings", &p) else { panic!("{p} is refused") };
    let none = Some(Reason::NoElement { id: nothing.into() });
    assert_eq!((error.key.as_deref(), error.reason), (Some("relationship"), none), "unchanged, a merge of nothing: {}", error.message);
    s.undo().unwrap();
    let gone = s.doc().by_uuid(Uuid::parse(&m).unwrap()).is_none_or(|o| !s.doc().is_alive(o));
    assert!(gone, "the merge is gone");
    let (reason, message) = findings_refused(&mut s, &m, json!({ "cursor": cursor }));
    expired(reason, message);
}

/// The merge rules a page checked are kept for that model alone (AR-628): another merge's
/// receiving package is checked for its own pages, and a view handed to another session, whose
/// model has as many changes and the same elements but Shared's code static in place of its id,
/// checks that session's model again, never answering the first one's findings.
#[test]
fn a_kept_check_answers_only_its_own_receiving_package_and_session() {
    let c1 = |page: &Json| {
        page["findings"].as_array().unwrap().iter().filter(|f| f["rule"] == "merge.property.C1").map(|f| f["paths"][0].clone()).collect::<Vec<_>>()
    };
    let (mut s, [sales, shared, billing]) = orders(&["id"]);
    let other = merge(&mut s, &billing, &shared);
    let fresh = findings(&mut s, &other, json!({}));
    let m = merge(&mut s, &sales, &shared);
    assert_eq!(c1(&findings(&mut s, &m, json!({}))), [json!("Model::Sales::Order::id")], "Sales's own");
    assert_eq!(findings(&mut s, &other, json!({})), fresh, "Billing's own, not Sales's kept");
    assert_eq!(c1(&findings(&mut s, &m, json!({}))), [json!("Model::Sales::Order::id")], "Sales's, kept last");
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    let handed = Session::with_view(registry().unwrap(), st, 1, Options::default(), s.view().clone());
    let (mut t, [sales, shared, billing]) = orders_in(handed, &["code"]);
    merge(&mut t, &billing, &shared);
    let n = merge(&mut t, &sales, &shared);
    assert_eq!((&n, t.doc().changes()), (&m, s.doc().changes()), "the same ids and as many changes");
    assert_eq!(c1(&findings(&mut t, &n, json!({}))), [json!("Model::Sales::Order::code")], "this session's model");
}

/// Merges of several receiving packages are paged in turn with each package checked once (AR-628):
/// pages of Sales's and Billing's merges interleaved, a page at a time, answer from the same kept
/// check each; seven more packages' merges paged then keep the last eight, Sales's the earliest
/// forgotten; and a change forgets them all, each checked again once paged.
#[test]
fn interleaved_pages_of_several_receiving_packages_check_each_once() {
    let (mut s, [sales, shared, billing]) = orders(&["id"]);
    let more: Vec<String> = (2..9).map(|i| run(&mut s, "uml.package.add", json!({ "name": format!("R{i}") }))).collect();
    let merges: Vec<(String, String)> = [&sales, &billing].into_iter().chain(&more).map(|r| (r.clone(), merge(&mut s, r, &shared))).collect();
    let kept = |s: &S, r: &str| s.view().kept.get::<archforge_uml::merge::Checked>((s.token().history, s.doc().changes(), obj(s, r)));
    let (m, b) = (&merges[0].1, &merges[1].1);
    let page = findings(&mut s, m, json!({ "page_size": 1 }));
    findings(&mut s, b, json!({ "page_size": 1 }));
    let (first_sales, first_billing) = (kept(&s, &sales).unwrap(), kept(&s, &billing).unwrap());
    findings(&mut s, m, json!({ "page_size": 1, "cursor": page["next_cursor"] }));
    findings(&mut s, b, json!({ "page_size": 1 }));
    let same = |a: Option<std::sync::Arc<archforge_uml::merge::Checked>>, b: &std::sync::Arc<archforge_uml::merge::Checked>| {
        a.is_some_and(|a| std::sync::Arc::ptr_eq(&a, b))
    };
    assert!(same(kept(&s, &sales), &first_sales) && same(kept(&s, &billing), &first_billing), "each checked once");
    for (_, r) in &merges[2..] {
        findings(&mut s, r, json!({ "page_size": 1 }));
    }
    assert!(kept(&s, &sales).is_none(), "the earliest forgotten past eight");
    assert!(same(kept(&s, &billing), &first_billing), "the other eight kept");
    let r2 = kept(&s, &more[0]).unwrap();
    run(&mut s, "uml.package.add", json!({ "name": "Audit" }));
    findings(&mut s, b, json!({ "page_size": 1 }));
    assert!(!same(kept(&s, &billing), &first_billing), "checked again after the change");
    findings(&mut s, &merges[2].1, json!({ "page_size": 1 }));
    assert!(!same(kept(&s, &more[0]), &r2), "every package's check forgotten by the change");
}

/// A cursor is passed back as it was given (AR-628): text that is no cursor, one cut short or
/// made longer, one with a digit changed or a character no cursor has, one of another merge and one past the
/// findings are each refused under `cursor`, untyped, with nothing changed.
#[test]
fn a_malformed_cursor_or_one_of_another_merge_is_refused() {
    let (mut s, [sales, shared, billing]) = orders(&["id"]);
    let m = merge(&mut s, &sales, &shared);
    let other = merge(&mut s, &billing, &shared);
    let cursor = findings(&mut s, &m, json!({ "page_size": 1 }))["next_cursor"].as_str().unwrap().to_string();
    let swapped = |at: usize, to: char| {
        let mut c: Vec<char> = cursor.chars().collect();
        c[at] = if c[at] == to { '1' } else { to };
        c.into_iter().collect::<String>()
    };
    let malformed = [String::from("next"), cursor[..cursor.len() - 1].to_string(), format!("{cursor}00"), swapped(70, '0'), swapped(3, 'g')];
    for word in malformed {
        let (reason, message) = findings_refused(&mut s, &m, json!({ "cursor": word }));
        assert_eq!(reason, None, "{word}: {message}");
        assert!(message.starts_with("this is no cursor a merge's findings gave"), "{word}: {message}");
    }
    let (reason, message) = findings_refused(&mut s, &other, json!({ "cursor": cursor }));
    assert_eq!(reason, None, "{message}");
    assert!(message.contains("another merge"), "{message}");
    let history = s.token().history;
    let past = archforge_uml::pages::Cursor::at(s.doc(), history, Uuid::parse(&m).unwrap(), 2).word();
    let (reason, message) = findings_refused(&mut s, &m, json!({ "cursor": past }));
    assert_eq!(reason, None, "{message}");
    assert!(message.contains("past the merge's findings"), "{message}");
    let last = archforge_uml::pages::Cursor::at(s.doc(), history, Uuid::parse(&m).unwrap(), 1).word();
    let page = findings(&mut s, &m, json!({ "cursor": last.to_uppercase(), "page_size": 1 }));
    assert_eq!((&page["offset"], page.get("next_cursor")), (&json!(1), None), "its last finding, and no page after it");
}

/// The model of `s` read back with the packages L1 to L257 nested below the package `top`, as a
/// loaded project holds them, faster than a command each; and the deepest.
fn nested_below(s: &S, top: &str) -> (Store, archforge_mof::Obj) {
    let mut st = read_back(s);
    let mut deep = st.by_uuid(Uuid::parse(top).unwrap()).unwrap();
    for level in 1..258 {
        let p = st.create(archforge_uml::PACKAGE).unwrap();
        st.set(p, archforge_uml::named_element::NAME, Value::str(&format!("L{level}"))).unwrap();
        st.push(deep, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(p)).unwrap();
        deep = p;
    }
    (st, deep)
}

/// A merge whose check reaches a limit is refused, typed as the limit with the value it would have
/// reached and the cap (AR-627): a receiving package nested 258 deep passes the 256 levels a check
/// enters, so the merge is never stored, nothing changes and no undo step is recorded; a merge
/// changed onto it as its receiving package is refused alike.
#[test]
fn a_merge_whose_check_reaches_a_limit_is_refused_with_nothing_recorded() {
    use archforge_uml::limits::Resource;
    assert_eq!([Resource::Depth.word(), Resource::Work.word()], ["depth", "work"]);
    let mut s = session();
    let [shared, billing, top] = ["Shared", "Billing", "L0"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let (st, deep) = nested_below(&s, &top);
    let deep = st.uuid(deep).unwrap().to_string();
    let mut s = over(st);
    let limit = Some(Reason::ResourceLimit(Box::new(archforge_engine::ResourceLimit { resource: "depth", attempted: 257, cap: 256 })));
    let (reason, message) = merge_refused(&mut s, &deep, &shared);
    assert_eq!(reason, limit, "{message}");
    assert!(message.contains("past its cap of 256"), "{message}");
    let m = merge(&mut s, &billing, &shared);
    assert_eq!(change_refused(&mut s, &m, json!({ "receiving_package": deep }), "receiving_package").0, limit);
}

/// A merge added again that a loaded project holds with a known violation is reused as it is, with
/// nothing changed: its rules are checked as the model stores them, so its status is `violations`,
/// with its findings, never a refusal of a change that is not made (AR-627).
#[test]
fn a_reused_merge_is_answered_with_its_stored_violations() {
    let (s, [sales, shared, _]) = orders(&["id"]);
    let mut st = read_back(&s);
    let (r, g) = (st.by_uuid(Uuid::parse(&sales).unwrap()).unwrap(), st.by_uuid(Uuid::parse(&shared).unwrap()).unwrap());
    let m = merging_stored(&mut st, r, g);
    let m = st.uuid(m).unwrap().to_string();
    let mut s = over(st);
    let before = state(&s);
    let out = s.execute("uml.package-merge.add", &merging(&s, &sales, &shared)).unwrap().value;
    assert_eq!(
        (&out["id"], &out["outcome"], &out["status"], &out["total"]),
        (&json!(m), &json!("selected"), &json!("violations"), &json!(2)),
        "{out}"
    );
    let rules: Vec<&Json> = out["findings"].as_array().unwrap().iter().map(|f| &f["rule"]).collect();
    assert_eq!(rules, [&json!("merge.general.C5"), &json!("merge.property.C1")], "{out}");
    assert_eq!(state(&s), before, "nothing changed and no undo step");
}

/// What a package holds for one merge rule group (AR-635), made through the commands in `package`,
/// with the difference that breaks the group's rule when `differ`.
type Holds = fn(&mut S, &str, bool);

/// The classes Order and Line in `package`; their ids.
fn order_and_line(s: &mut S, package: &str) -> [String; 2] {
    ["Order", "Line"].map(|n| run(s, "uml.class.add", json!({ "package": package, "name": n })))
}

/// Sales merging Shared, each holding what `holds` makes, Shared's with its difference when
/// `differ`, the merge added through the command to the model as made and to the model read back
/// with every table's and junction's rows the other way round, so the store holds them in the
/// opposite order; the two answers.
fn grouped(holds: Holds, differ: bool) -> [Json; 2] {
    let mut s = session();
    let [sales, shared] = [("Sales", false), ("Shared", differ)].map(|(name, differ)| {
        let package = run(&mut s, "uml.package.add", json!({ "name": name }));
        holds(&mut s, &package, differ);
        package
    });
    let (tables, junctions) = tables();
    let rows = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut reversed = rows.clone();
    reversed.tables.iter_mut().for_each(|t| t.reverse());
    reversed.junctions.iter_mut().for_each(|j| j.reverse());
    [rows, reversed].map(|rows| {
        let mut st = store(5000);
        archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
        let mut s = over(st);
        s.execute("uml.package-merge.add", &merging(&s, &sales, &shared)).unwrap().value
    })
}

/// Every merge rule group of UML 2.5.1 §12.2.3.3–10 through `uml.package-merge.add` (AR-635), each
/// made by the commands in both store orders: alike in Sales and Shared, nothing is found; with
/// Shared's difference, the merge is stored all the same, a merge rule never refusing it, and the
/// group's finding is listed with the same findings in either order, every pair once. The general
/// group by an interface no exact copy (C4); the package group by an unnamed association class
/// (C1), unnamed associations never; the class group by an attribute of a nested class (T2, then the
/// property C1); the property group by uniqueness (C2), and by constraints on an attribute that
/// differ, the property C3's alone though the constraint C1 sees them too; the association group by
/// a composite end (C2); the operation group by a difference no rule settles (T2); the enumeration
/// group by literals in another order (C1); the constraint group by expressions never evaluated (C1).
#[test]
fn every_merge_rule_group_is_found_by_the_merge_command_in_either_store_order() {
    let groups: [(&str, Holds, &str, &str); 9] = [
        (
            "merge.general.C4",
            |s, p, differ| {
                let pay = run(s, "uml.interface.add", json!({ "package": p, "name": "Pay" }));
                if differ {
                    run(s, "uml.attribute.add", json!({ "class": pay, "name": "id", "type": "Integer" }));
                }
            },
            "violation",
            "Pay",
        ),
        (
            "merge.package.C1",
            |s, p, differ| {
                let [order, line] = order_and_line(s, p);
                run(s, "uml.association.add", json!({ "from": order, "to": line }));
                if differ {
                    run(s, "uml.association-class.add", json!({ "from": order, "to": line }));
                }
            },
            "violation",
            "Model::Shared::",
        ),
        (
            "merge.property.C1",
            |s, p, differ| {
                let order = run(s, "uml.class.add", json!({ "package": p, "name": "Order" }));
                let line = run(s, "uml.nested.add", json!({ "owner": order, "name": "Line" }));
                run(s, "uml.attribute.add", json!({ "class": line, "name": "qty", "type": "Integer", "static": differ }));
            },
            "violation",
            "Order::Line::qty",
        ),
        (
            "merge.property.C2",
            |s, p, differ| {
                let order = run(s, "uml.class.add", json!({ "package": p, "name": "Order" }));
                run(s, "uml.attribute.add", json!({ "class": order, "name": "code", "type": "Integer", "multiplicity": "*", "unique": !differ }));
            },
            "violation",
            "Order::code",
        ),
        (
            "merge.property.C3",
            |s, p, differ| {
                let order = run(s, "uml.class.add", json!({ "package": p, "name": "Order" }));
                let total = run(s, "uml.attribute.add", json!({ "class": order, "name": "total", "type": "Integer" }));
                let rule = if differ { "total >= 0" } else { "total > 0" };
                run(s, "uml.constraint.add", json!({ "context": order, "name": "positive", "expression": rule, "constrained": [total] }));
            },
            "unresolved",
            "Order::positive",
        ),
        (
            "merge.association.C2",
            |s, p, differ| {
                let [order, line] = order_and_line(s, p);
                let kind = if differ { "composition" } else { "association" };
                run(s, "uml.association.add", json!({ "from": order, "to": line, "name": "lines", "kind": kind }));
            },
            "violation",
            "::lines::",
        ),
        (
            "merge.operation.T2",
            |s, p, differ| {
                let order = run(s, "uml.class.add", json!({ "package": p, "name": "Order" }));
                run(s, "uml.operation.add", json!({ "class": order, "name": "total", "returns": "Integer", "static": differ }));
            },
            "unresolved",
            "Order::total",
        ),
        (
            "merge.enumeration.C1",
            |s, p, differ| {
                let status = run(s, "uml.enumeration.add", json!({ "package": p, "name": "Status" }));
                let literals = if differ { ["closed", "open"] } else { ["open", "closed"] };
                for name in literals {
                    run(s, "uml.literal.add", json!({ "enumeration": status, "name": name }));
                }
            },
            "violation",
            "Status",
        ),
        (
            "merge.constraint.C1",
            |s, p, differ| {
                let order = run(s, "uml.class.add", json!({ "package": p, "name": "Order" }));
                let rule = if differ { "self.lines->notEmpty()" } else { "self.lines->size() > 0" };
                run(s, "uml.constraint.add", json!({ "context": order, "name": "filled", "expression": rule }));
            },
            "unresolved",
            "Order",
        ),
    ];
    for (rule, holds, status, path) in groups {
        let [alike, alike_other] = grouped(holds, false);
        assert_eq!((&alike["status"], &alike["total"]), (&json!("noViolations"), &json!(0)), "{rule}: alike, {alike}");
        assert_eq!(alike, alike_other, "{rule}: alike, the same answer in either store order");
        let [out, other] = grouped(holds, true);
        assert_eq!(out, other, "{rule}: the same answer in either store order");
        assert_eq!(out["outcome"], "created", "{rule}: stored, never refused");
        let worst = if status == "violation" { "violations" } else { "notFullyVerified" };
        assert_eq!(out["status"], worst, "{rule}: {out}");
        let findings = out["findings"].as_array().unwrap();
        let theirs = findings.iter().filter(|f| f["rule"] == rule && f["status"] == status);
        let names_its_path = |f: &Json| {
            let paths = f["paths"].as_array().unwrap();
            !paths.is_empty() && paths.iter().all(|p| p.as_str().unwrap().contains(path))
        };
        assert_eq!(theirs.clone().filter(|f| names_its_path(f)).count(), 1, "{rule}: found exactly once, {out}");
        let subjects = |f: &Json| {
            let mut each: Vec<String> = f["subjects"].as_array().unwrap().iter().map(ToString::to_string).collect();
            each.sort();
            each
        };
        let c3: Vec<Vec<String>> = findings.iter().filter(|f| f["rule"] == "merge.property.C3").map(subjects).collect();
        let again = findings.iter().filter(|f| f["rule"] == "merge.constraint.C1").any(|f| c3.contains(&subjects(f)));
        assert!(!again, "{rule}: a pair the property C3 finds is reported once, {out}");
    }
}

/// A diamond, made through the commands (AR-635): Sales merges Shared and Billing, which both
/// merge Base, and Base's Order's id is static where Sales's is not; the merges added in the order
/// given or its reverse. The session, Sales's merge of Shared, and the merges in the order added.
fn diamond(reversed: bool) -> (S, String, Vec<String>) {
    let mut s = session();
    let [sales, shared, billing, base] = ["Sales", "Shared", "Billing", "Base"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    for (package, is_static) in [(&sales, false), (&base, true)] {
        let order = run(&mut s, "uml.class.add", json!({ "package": package, "name": "Order" }));
        run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "id", "type": "Integer", "static": is_static }));
    }
    let mut ends = [(&shared, &base), (&billing, &base), (&sales, &shared), (&sales, &billing)];
    if reversed {
        ends.reverse();
    }
    let added: Vec<String> = ends.iter().map(|(receiving, merged)| merge(&mut s, receiving, merged)).collect();
    let of_shared = added[if reversed { 1 } else { 2 }].clone();
    (s, of_shared, added)
}

/// A diamond's shared package is one contribution reaching the receiving package by both routes
/// (AR-635): Base's Order, through Shared and through Billing, gives Sales's merges the property C1
/// finding once, naming Sales's id and Base's, with C5 naming both merges, in whichever order the
/// merges are added, C5 naming them in the order of their ids. With Sales's merge of Billing undone
/// Base still reaches Sales through Shared, and redone the findings are exactly those before. Saved
/// and read back, the project answers them exactly as before, the sources unchanged.
#[test]
fn a_diamond_brings_its_shared_package_once_through_undo_redo_and_reopening() {
    let (mut s, m, added) = diamond(false);
    let page = findings(&mut s, &m, json!({}));
    let named = |page: &Json| {
        page["findings"].as_array().unwrap().iter().map(|f| (f["rule"].clone(), f["status"].clone(), f["paths"].clone())).collect::<Vec<_>>()
    };
    let id = json!(["Model::Sales::Order::id", "Model::Base::Order::id"]);
    let both = json!(["Model::Sales → Model::Shared", "Model::Sales → Model::Billing"]);
    let want = vec![(json!("merge.general.C5"), json!("violation"), both), (json!("merge.property.C1"), json!("violation"), id.clone())];
    assert_eq!((&page["status"], named(&page)), (&json!("violations"), want.clone()), "{page}");
    // Added the other way round, the merges take their ids in that order, and C5 names them so:
    // Sales's merge of Billing first.
    let (mut other, m_other, _) = diamond(true);
    let by_id = json!(["Model::Sales → Model::Billing", "Model::Sales → Model::Shared"]);
    let want_other = vec![(json!("merge.general.C5"), json!("violation"), by_id), (json!("merge.property.C1"), json!("violation"), id.clone())];
    assert_eq!(named(&findings(&mut other, &m_other, json!({}))), want_other, "the merges added the other way round");
    s.undo().unwrap();
    assert!(!alive(&s, &added[3]), "Sales's merge of Billing undone");
    let shared = (json!("merge.general.C5"), json!("violation"), json!(["Model::Sales → Model::Shared"]));
    let c1 = (json!("merge.property.C1"), json!("violation"), id);
    assert_eq!(named(&findings(&mut s, &m, json!({}))), [shared, c1], "still reached through Shared, C5 naming one merge");
    s.redo().unwrap();
    assert_eq!(findings(&mut s, &m, json!({})), page, "redone, exactly as before");
    let before = snapshot(&s);
    let mut reopened = reread(&s);
    assert_eq!(findings(&mut reopened, &m, json!({})), page, "read back, exactly as before");
    assert_eq!(snapshot(&reopened), before, "the sources unchanged");
}

/// The edit `cmd` with `p`, which must be refused about no parameter with nothing changed and no
/// undo step (401-16); the reason it gives and its message.
fn edit_refused(s: &mut S, cmd: &str, p: Json) -> (Option<Reason>, String) {
    let before = state(s);
    let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused") };
    assert_eq!(state(s), before, "{cmd} {p}: nothing changed and no undo step");
    assert_eq!(error.key, None, "{cmd} {p}: {}", error.message);
    (error.reason, error.message)
}

/// The parameters of `uml.package.move` putting `package` into `to`.
fn moving(package: &str, to: &str) -> Json {
    json!({ "package": package, "to": to })
}

/// A move anywhere that would leave a merge's packages one holding the other is refused with
/// 401-1's refusal, naming the rule and the packages by their paths, with nothing changed and no
/// undo step (401-16): the merged package moved into the receiving one (C3), the receiving package
/// into the merged one (C2), a package holding either end moved under the other, at any depth;
/// a move that leaves every merge as it may be is made.
#[test]
fn a_move_that_leaves_a_merges_packages_holding_one_another_is_refused_with_nothing_recorded() {
    let mut s = session();
    let [sales, shared, top, billing] = ["Sales", "Shared", "Top", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let inner = run(&mut s, "uml.package.add", json!({ "name": "Inner", "parent": shared }));
    merge(&mut s, &sales, &shared);
    let (reason, message) = edit_refused(&mut s, "uml.package.move", moving(&shared, &sales));
    assert_eq!(reason, violation("merge.general.C3", &["Model::Sales", "Model::Sales::Shared"]), "{message}");
    assert!(message.starts_with("merge.general.C3: the receiving package holds the merged package"), "{message}");
    let c2 = violation("merge.general.C2", &["Model::Shared::Sales", "Model::Shared"]);
    assert_eq!(edit_refused(&mut s, "uml.package.move", moving(&sales, &shared)).0, c2, "the receiving package into the merged one");
    run(&mut s, "uml.package.move", moving(&sales, &top));
    let c2 = violation("merge.general.C2", &["Model::Shared::Top::Sales", "Model::Shared"]);
    assert_eq!(edit_refused(&mut s, "uml.package.move", moving(&top, &shared)).0, c2, "a package holding the receiving one");
    merge(&mut s, &billing, &inner);
    let c3 = violation("merge.general.C3", &["Model::Billing", "Model::Billing::Shared::Inner"]);
    assert_eq!(edit_refused(&mut s, "uml.package.move", moving(&shared, &billing)).0, c3, "a package holding the merged one");
    run(&mut s, "uml.package.move", moving(&billing, &top));
    assert_eq!(holder(&s, &billing), Some(obj(&s, &top)), "a move that breaks no merge is made");
}

/// Merges whose packages hold one another as the model held them before, as a project from an
/// earlier version or edited by hand may hold them, Sales merging Inner, which it holds, and Inner
/// merging Sales, refuse no edit that leaves them as they were (401-16): Sales moved, a package
/// moved into it and a class added there are made; mending them is made too. A merge that names no
/// merged package is listed not fully verified.
#[test]
fn a_merge_broken_before_an_edit_refuses_no_edit_that_leaves_it_as_it_was() {
    let mut s = session();
    let [sales, top, billing] = ["Sales", "Top", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let inner = run(&mut s, "uml.package.add", json!({ "name": "Inner", "parent": sales }));
    let mut st = read_back(&s);
    let (r, m) = (st.by_uuid(Uuid::parse(&sales).unwrap()).unwrap(), st.by_uuid(Uuid::parse(&inner).unwrap()).unwrap());
    merging_stored(&mut st, r, m);
    merging_stored(&mut st, m, r);
    let b = st.by_uuid(Uuid::parse(&billing).unwrap()).unwrap();
    let dangling = st.create(PACKAGE_MERGE).unwrap();
    st.push(b, archforge_uml::package::PACKAGE_MERGE, Value::Ref(dangling)).unwrap();
    let dangling = st.uuid(dangling).unwrap().to_string();
    let mut s = over(st);
    assert_eq!(listed_status(&mut s, &billing, &dangling), json!("notFullyVerified"));
    run(&mut s, "uml.package.move", moving(&sales, &top));
    run(&mut s, "uml.package.move", moving(&billing, &sales));
    run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    run(&mut s, "uml.package.move", moving(&inner, &top));
    assert_eq!((holder(&s, &sales), holder(&s, &billing), holder(&s, &inner)), (Some(obj(&s, &top)), Some(obj(&s, &sales)), Some(obj(&s, &top))));
}

/// The edit that `change` makes to a store read back from `s`, as the store records it, and the
/// commit check's answer to it.
fn checked_raw(s: &S, change: impl FnOnce(&mut Store, &dyn Fn(&str) -> archforge_mof::Obj)) -> Result<(), archforge_engine::CommandError> {
    use archforge_engine::Document;
    let mut st = read_back(s);
    let ids: Vec<(String, archforge_mof::Obj)> = st.alive().filter_map(|o| Some((st.uuid(o).ok()?.to_string(), o))).collect();
    let o = move |id: &str| ids.iter().find(|(u, _)| u == id).unwrap().1;
    st.begin();
    change(&mut st, &o);
    let delta = st.end().unwrap();
    archforge_uml::revalidation::commit_check(&st, &delta)
}

/// A merge that any edit gives another merged package or puts into another receiving package, as
/// no command does without checking it first, is checked as the merge commands check it (401-16):
/// one that closes a cycle is refused as `merge.general.C1`, about no parameter; one new that
/// breaks nothing passes.
#[test]
fn a_merge_any_edit_sets_is_checked_as_the_merge_commands_check_it() {
    let mut s = session();
    let [sales, shared, billing, audit] = ["Sales", "Shared", "Billing", "Audit"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let m = merge(&mut s, &sales, &shared);
    let n = merge(&mut s, &shared, &billing);
    let cycle = |answer: Result<(), archforge_engine::CommandError>| match answer {
        Err(e) => e.key.is_none() && matches!(e.reason, Some(Reason::MergeViolation(v)) if v.rule == "merge.general.C1"),
        Ok(()) => false,
    };
    let merged_set = checked_raw(&s, |st, o| st.set(o(&n), archforge_uml::package_merge::MERGED_PACKAGE, Value::Ref(o(&sales))).unwrap());
    assert!(cycle(merged_set), "Shared merging Sales instead closes Sales → Shared → Sales");
    let moved = checked_raw(&s, |st, o| {
        st.remove_value(o(&sales), archforge_uml::package::PACKAGE_MERGE, &Value::Ref(o(&m))).unwrap();
        st.push(o(&billing), archforge_uml::package::PACKAGE_MERGE, Value::Ref(o(&m))).unwrap();
    });
    assert!(cycle(moved), "Sales's merge held by Billing closes Billing → Shared → Billing");
    assert!(checked_raw(&s, |st, o| _ = merging_stored(st, o(&audit), o(&shared))).is_ok(), "a new merge that breaks nothing");
}

/// The status of the merge `m` as `uml.relationship.list` lists it among the relationships of
/// `package`.
fn listed_status(s: &mut S, package: &str, m: &str) -> Json {
    let listed = s.execute("uml.relationship.list", &json!({ "package": package })).unwrap().value;
    listed["relationships"].as_array().unwrap().iter().find(|r| r["id"] == m).unwrap()["status"].clone()
}

/// The rules of every finding of the merge `m`, in the findings' order.
fn rules_of(s: &mut S, m: &str) -> Vec<Json> {
    findings(s, m, json!({}))["findings"].as_array().unwrap().iter().map(|f| f["rule"].clone()).collect()
}

/// A stored merge answers its rules checked over the model as it is now (401-16), Sales merging
/// Shared, which merges Base: an edit in Base that breaks a rule of Sales's merge, Base's Order's id
/// made static where Sales's is not, is made, and the merge then answers violations with the
/// property C1 finding; the edit that clears it brings no violations back; undo and redo answer the
/// state they restore.
#[test]
fn a_change_in_a_package_reached_through_merges_is_seen_in_the_status_of_the_merge_that_reaches_it() {
    let mut s = session();
    let [sales, shared, base] = ["Sales", "Shared", "Base"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let mut id_of_base = String::new();
    for package in [&sales, &base] {
        let order = run(&mut s, "uml.class.add", json!({ "package": package, "name": "Order" }));
        id_of_base = run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "id", "type": "Integer" }));
    }
    merge(&mut s, &shared, &base);
    let m = merge(&mut s, &sales, &shared);
    assert_eq!(listed_status(&mut s, &sales, &m), json!("noViolations"));
    run(&mut s, "uml.attribute.set", json!({ "attribute": id_of_base, "static": true }));
    assert_eq!(listed_status(&mut s, &sales, &m), json!("violations"), "the edit in Base made, Sales's merge broken");
    assert!(rules_of(&mut s, &m).contains(&json!("merge.property.C1")), "with the finding");
    run(&mut s, "uml.attribute.set", json!({ "attribute": id_of_base, "static": false }));
    assert_eq!(listed_status(&mut s, &sales, &m), json!("noViolations"), "cleared");
    s.undo().unwrap();
    assert_eq!(listed_status(&mut s, &sales, &m), json!("violations"), "undone");
    s.redo().unwrap();
    assert_eq!(listed_status(&mut s, &sales, &m), json!("noViolations"), "redone");
}

/// A stored merge's status follows the types and references its rules read (401-16): Sales's and
/// Shared's Order's item typed by two classes of Other that share no supertype break C6, so the
/// merge and its candidate answer violations; a generalization added between the two in Other
/// makes them conform with no result type picked, not fully verified, and undone brings the
/// violation back; a reference from Sales's Order to Shared's Note breaks C7, and taken back clears it.
#[test]
fn a_change_to_a_type_or_a_reference_a_merge_reads_changes_its_status() {
    let mut s = session();
    let [sales, shared, other] = ["Sales", "Shared", "Other"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let [t1, t2] = ["T1", "T2"].map(|n| run(&mut s, "uml.class.add", json!({ "package": other, "name": n })));
    let mut orders = Vec::new();
    for (package, t) in [(&sales, &t1), (&shared, &t2)] {
        let order = run(&mut s, "uml.class.add", json!({ "package": package, "name": "Order" }));
        run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "item", "type": t }));
        orders.push(order);
    }
    let m = merge(&mut s, &sales, &shared);
    let candidate =
        |s: &mut S| s.execute("uml.package-merge.add", &merging(s, &sales, &shared)).unwrap().value["candidates"][0]["detail"]["status"].clone();
    assert_eq!((listed_status(&mut s, &sales, &m), candidate(&mut s)), (json!("violations"), json!("violations")));
    assert!(rules_of(&mut s, &m).contains(&json!("merge.general.C6")));
    run(&mut s, "uml.generalization.add", json!({ "specific": t1, "general": t2 }));
    assert_eq!((listed_status(&mut s, &sales, &m), candidate(&mut s)), (json!("notFullyVerified"), json!("notFullyVerified")), "T1 now a T2");
    s.undo().unwrap();
    assert_eq!(listed_status(&mut s, &sales, &m), json!("violations"), "undone");
    s.redo().unwrap();
    let note = run(&mut s, "uml.class.add", json!({ "package": shared, "name": "Note" }));
    let extra = run(&mut s, "uml.attribute.add", json!({ "class": orders[0], "name": "note", "type": "Integer" }));
    assert_eq!(listed_status(&mut s, &sales, &m), json!("notFullyVerified"));
    run(&mut s, "uml.attribute.set", json!({ "attribute": extra, "type": note }));
    assert_eq!(listed_status(&mut s, &sales, &m), json!("violations"), "Sales's Order refers to Shared's Note");
    assert!(rules_of(&mut s, &m).contains(&json!("merge.general.C7")));
    run(&mut s, "uml.attribute.set", json!({ "attribute": extra, "type": "Integer" }));
    assert_eq!(listed_status(&mut s, &sales, &m), json!("notFullyVerified"), "the reference taken back");
}

/// An edit that leaves an affected merge's rules past their limits is refused, typed as the limit,
/// with nothing changed and no undo step, since a merge is never kept unchecked (401-16): a package
/// 258 deep that merges Shared, which merges Base, built in the store as no command nests it, refuses
/// its class Order renamed, a class of Base renamed, reached through Shared, and the class its
/// Order's item is typed by renamed in Other, which its C6 reads. An edit no merge reads, a package
/// renamed and a class added to Other, is made; so is an edit of that package while no merge was
/// there, a model without merges doing no merge work.
#[test]
fn an_edit_that_leaves_an_affected_merge_past_its_limits_is_refused_and_one_elsewhere_is_made() {
    let mut s = session();
    let [shared, base, other, billing, top] =
        ["Shared", "Base", "Other", "Billing", "L0"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let [t, x] = [(&other, "T"), (&base, "X")].map(|(p, n)| run(&mut s, "uml.class.add", json!({ "package": p, "name": n })));
    let (st, deep) = nested_below(&s, &top);
    let deep = st.uuid(deep).unwrap().to_string();
    let mut alone = over(st);
    run(&mut alone, "uml.package.rename", json!({ "package": deep, "name": "Deepest" }));
    merge(&mut s, &shared, &base);
    let (mut st, r) = nested_below(&s, &top);
    let order = st.create(archforge_uml::CLASS).unwrap();
    st.set(order, archforge_uml::named_element::NAME, Value::str("Order")).unwrap();
    st.push(r, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(order)).unwrap();
    let item = st.create(archforge_uml::PROPERTY).unwrap();
    st.set(item, archforge_uml::named_element::NAME, Value::str("item")).unwrap();
    st.set(item, archforge_uml::typed_element::TYPE, Value::Ref(st.by_uuid(Uuid::parse(&t).unwrap()).unwrap())).unwrap();
    st.push(order, archforge_uml::class::OWNED_ATTRIBUTE, Value::Ref(item)).unwrap();
    let merged = st.by_uuid(Uuid::parse(&shared).unwrap()).unwrap();
    merging_stored(&mut st, r, merged);
    let order = st.uuid(order).unwrap().to_string();
    let mut s = over(st);
    let limit = Some(Reason::ResourceLimit(Box::new(archforge_engine::ResourceLimit { resource: "depth", attempted: 257, cap: 256 })));
    let refused = [
        ("uml.class.rename", json!({ "class": order, "name": "Invoice" })),
        ("uml.class.rename", json!({ "class": x, "name": "Y" })),
        ("uml.class.rename", json!({ "class": t, "name": "U" })),
    ];
    for (cmd, p) in refused {
        let (reason, message) = edit_refused(&mut s, cmd, p.clone());
        assert_eq!(reason, limit, "{cmd} {p}: {message}");
    }
    run(&mut s, "uml.package.rename", json!({ "package": billing, "name": "Invoicing" }));
    run(&mut s, "uml.class.add", json!({ "package": other, "name": "Z" }));
}

/// A merge whose rules cannot read the model, as a damaged project may hold it, refuses no edit
/// near it, since a merge rule never refuses one (401-16): with Shared's Order gone while Shared
/// still lists it, a class added to Sales, which merges Shared, is made as one undo step, and
/// reading the merge's status answers the problem instead; so it is with the type Shared's Order's
/// item reads gone while the item still names it.
#[test]
fn a_merge_whose_rules_cannot_read_a_damaged_model_refuses_no_edit() {
    use archforge_mof::{Delta, Op};
    for item_type_gone in [false, true] {
        let mut s = session();
        let [sales, shared, other] = ["Sales", "Shared", "Other"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
        let t = run(&mut s, "uml.class.add", json!({ "package": other, "name": "T" }));
        let order = run(&mut s, "uml.class.add", json!({ "package": shared, "name": "Order" }));
        run(&mut s, "uml.attribute.add", json!({ "class": order, "name": "item", "type": t }));
        merge(&mut s, &sales, &shared);
        let mut st = read_back(&s);
        let gone = st.by_uuid(Uuid::parse(if item_type_gone { &t } else { &order }).unwrap()).unwrap();
        let (class, uuid) = (st.class_of(gone).unwrap(), st.uuid(gone).unwrap());
        st.apply_delta(&Delta(vec![Op::Destroy { obj: gone, class, uuid }])).unwrap();
        let mut s = over(st);
        let invoice = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Invoice" }));
        assert_eq!((holder(&s, &invoice), s.undo_label()), (Some(obj(&s, &sales)), Some("Add class")), "made, as one undo step");
        if !item_type_gone {
            let Err(read) = s.execute("uml.relationship.list", &json!({ "package": sales })) else { panic!("the merge's status answers it") };
            assert!(read.to_string().contains("was destroyed"), "{read}");
        }
    }
}

/// A merge removed alone goes alone, both its packages staying; a package that goes takes along,
/// in the same step, the merges it holds and the merges of it, never moving an end onto another
/// package, while a merge elsewhere stays unchanged and a nested package handed up keeps its own.
/// The counts are those the delete dialog says before; each removal is one undo step bringing back
/// every id and end, and the rows read back are the rows (AR-611).
#[test]
fn a_package_removed_takes_its_merges_and_the_merges_of_it_along_never_retargeted() {
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let ledger = run(&mut s, "uml.package.add", json!({ "name": "Ledger", "parent": sales }));
    let root = holder(&s, &sales);
    let own = merge(&mut s, &sales, &shared);
    let of_sales = merge(&mut s, &billing, &sales);
    let elsewhere = merge(&mut s, &billing, &shared);
    let ledgers = merge(&mut s, &ledger, &billing);
    let import = add(&mut s, &sales, &billing, "public");
    let was = snapshot(&s);
    let ends = |s: &S| [&own, &of_sales, &elsewhere, &ledgers].map(|m| merge_stored(s, obj(s, m)));
    let before = ends(&s);
    // Alone.
    assert_eq!(going(&mut s, &[&own]), 0, "named, it takes no other relationship along");
    assert_eq!(counts(&removal(&mut s, &[&own])), (0, 0, 0, 1));
    assert!(!alive(&s, &own) && alive(&s, &sales) && alive(&s, &shared), "the merge went, its packages stay");
    s.undo().unwrap();
    // The receiving package of one and the merged package of another, holding Ledger.
    assert_eq!(going(&mut s, &[&sales]), 3, "its merge, the merge of it and its import");
    let answer = removal(&mut s, &[&sales]);
    assert_eq!(counts(&answer), (1, 0, 0, 3), "{answer}");
    assert!(!alive(&s, &own) && !alive(&s, &of_sales) && !alive(&s, &import), "Sales went with its merge, the merge of it and its import");
    assert_eq!(holder(&s, &ledger), root, "Ledger is handed up");
    let [.., kept_elsewhere, kept_ledgers] = before.clone();
    assert_eq!([merge_stored(&s, obj(&s, &elsewhere)), merge_stored(&s, obj(&s, &ledgers))], [kept_elsewhere, kept_ledgers], "the others unchanged");
    assert_eq!(snapshot(&reread(&s)), snapshot(&s), "the rows read back are the rows");
    s.undo().unwrap();
    assert_eq!((snapshot(&s), ends(&s)), (was.clone(), before), "undone, every merge is back with its id and ends");
    // The merged package of two.
    assert_eq!(going(&mut s, &[&shared]), 2);
    assert_eq!(counts(&removal(&mut s, &[&shared])), (0, 0, 0, 2));
    assert!(!alive(&s, &own) && !alive(&s, &elsewhere) && alive(&s, &of_sales), "both merges of Shared went, the others stay");
    s.undo().unwrap();
    assert_eq!(snapshot(&s), was);
}

/// The packages Commerce, Sales and Shared, the ids of the three, and of a structure diagram of
/// Commerce placing Sales and Shared once each: the diagram and the two nodes.
fn imports_on_a_diagram(s: &mut S) -> ([String; 3], [String; 3]) {
    let [commerce, sales, shared] = ["Commerce", "Sales", "Shared"].map(|n| run(s, "uml.package.add", json!({ "name": n })));
    let d = run(s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": commerce, "name": "Commerce" }));
    let [from, to] = [(&sales, 0), (&shared, 400)].map(|(p, x)| run(s, "diagram.place", json!({ "diagram": d, "element": p, "x": x, "y": 0 })));
    ([commerce, sales, shared], [d, from, to])
}

/// The parameters of `uml.package-import.add` from `importing` to `imported` with `visibility`, on
/// the revision `s` is at, with `extra` beside them, such as a diagram and its nodes.
fn import_with(s: &S, importing: &str, imported: &str, visibility: &str, extra: Json) -> Json {
    let mut p = import(s, importing, imported, visibility);
    p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    p
}

/// The lines of the diagram `d`, each as its element, its two nodes and its number of labels.
fn import_lines(s: &S, d: &str) -> Vec<(archforge_mof::Obj, Value, Value, usize)> {
    use archforge_diagram::{diagram, edge};
    let st = s.doc();
    st.list(obj(s, d), diagram::EDGE)
        .unwrap()
        .iter()
        .filter_map(Value::as_ref)
        .map(|e| {
            (
                st.get(e, edge::ELEMENT).unwrap().as_ref().unwrap(),
                st.get(e, edge::SOURCE).unwrap(),
                st.get(e, edge::TARGET).unwrap(),
                st.list(e, edge::LABEL).unwrap().len(),
            )
        })
        .collect()
}

/// The number of imports in the session's model.
fn imports(s: &S) -> usize {
    s.doc().alive().filter(|o| s.doc().class_of(*o).ok() == Some(PACKAGE_IMPORT)).count()
}

/// A new import with a diagram and its packages' nodes is added with its line there, from the
/// importing package's node to the imported one's, with no name, as one undo step, `created` as
/// without a diagram; Undo takes the import and its line back together (AR-602).
#[test]
fn on_a_diagram_a_new_import_gets_its_line_in_the_same_undo_step() {
    let mut s = session();
    let ([_, sales, shared], [d, from, to]) = imports_on_a_diagram(&mut s);
    let before = state(&s);
    let p = import_with(&s, &sales, &shared, "private", json!({ "diagram": d, "source": from, "target": to }));
    let out = s.execute("uml.package-import.add", &p).unwrap().value;
    let i = out["id"].as_str().unwrap().to_string();
    assert_eq!((&out["outcome"], &out["candidates"], &out["visibility"]), (&json!("created"), &json!([]), &json!("private")));
    assert_eq!(import_lines(&s, &d), [(obj(&s, &i), Value::Ref(obj(&s, &from)), Value::Ref(obj(&s, &to)), 0)]);
    assert_eq!((s.view().selection.clone(), s.undo_label()), (vec![obj(&s, &i)], Some("Add package import")));
    s.undo().unwrap();
    assert_eq!(state(&s).0, before.0, "one undo step takes the import and its line back");
    assert_eq!(s.undo_label(), before.2.as_deref());
}

/// An import added again on a diagram that shows it already is selected, as `selected` with its
/// candidate `shown`, its visibility kept though the other one is asked: nothing changes, no undo
/// step is added, and its line keeps its route (AR-602).
#[test]
fn on_a_diagram_that_shows_the_import_it_is_selected_its_visibility_and_route_untouched() {
    let mut s = session();
    let ([_, sales, shared], [d, from, to]) = imports_on_a_diagram(&mut s);
    let at = json!({ "diagram": d, "source": from, "target": to });
    let p = import_with(&s, &sales, &shared, "public", at.clone());
    let i = run(&mut s, "uml.package-import.add", p);
    let edge = s.doc().uuid(s.doc().list(obj(&s, &d), archforge_diagram::diagram::EDGE).unwrap()[0].as_ref().unwrap()).unwrap().to_string();
    run(&mut s, "diagram.route", json!({ "edge": edge, "points": [{ "x": 150, "y": 120 }, { "x": 220, "y": 120 }] }));
    run(&mut s, "view.select", json!({ "ids": [] }));
    let waypoints = |s: &S| format!("{:?}", s.doc().list(obj(s, &edge), archforge_diagram::edge::WAYPOINT).unwrap());
    let (before, route) = (state(&s), waypoints(&s));
    let p = import_with(&s, &sales, &shared, "private", at);
    let again = s.execute("uml.package-import.add", &p).unwrap().value;
    let mut chosen = candidate(&i, &sales, &shared, json!("public"));
    chosen["shown"] = json!(true);
    let want = json!({ "id": i, "importing_package": sales, "imported_package": shared, "visibility": "public", "outcome": "selected", "candidates": [chosen] });
    assert_eq!(again, want);
    assert_eq!(state(&s), before, "nothing changed and no undo step");
    assert_eq!(waypoints(&s), route, "the line's route untouched");
    assert_eq!(s.view().selection, [obj(&s, &i)], "selected");
}

/// An import added again on a diagram that does not show it gets its line there and nothing else,
/// its visibility kept though the other one is asked, as `appearanceAdded` with its candidate not
/// `shown` before, one undo step; Undo takes the line back and the model keeps its import (AR-602).
#[test]
fn on_a_diagram_that_does_not_show_the_import_only_its_line_is_added() {
    let mut s = session();
    let ([_, sales, shared], [d, from, to]) = imports_on_a_diagram(&mut s);
    let i = add(&mut s, &sales, &shared, "private");
    let (before, ends) = (state(&s), stored(&s, obj(&s, &i)));
    let p = import_with(&s, &sales, &shared, "public", json!({ "diagram": d, "source": from, "target": to }));
    let out = s.execute("uml.package-import.add", &p).unwrap().value;
    let mut chosen = candidate(&i, &sales, &shared, json!("private"));
    chosen["shown"] = json!(false);
    let want = json!({ "id": i, "importing_package": sales, "imported_package": shared, "visibility": "private", "outcome": "appearanceAdded", "candidates": [chosen] });
    assert_eq!(out, want);
    assert_eq!(import_lines(&s, &d), [(obj(&s, &i), Value::Ref(obj(&s, &from)), Value::Ref(obj(&s, &to)), 0)]);
    assert_eq!(stored(&s, obj(&s, &i)), ends, "the import as it was, its visibility kept");
    assert_eq!((imports(&s), s.undo_label()), (1, Some("Add package import")), "the line alone, as one undo step");
    s.undo().unwrap();
    assert_eq!(state(&s).0, before.0, "Undo takes the line back");
    assert_eq!(imports(&s), 1, "the import kept");
}

/// Several imports joining the two packages in that order, as a loaded document may hold them,
/// asked with a diagram that shows one, give `choiceRequired` with each candidate saying whether
/// the diagram shows it, nothing changed; `existing` then picks the one not shown, whose line alone
/// is added (AR-602).
#[test]
fn several_imports_on_a_diagram_each_say_whether_it_shows_them() {
    let mut built = session();
    let ([_, sales, shared], [d, from, to]) = imports_on_a_diagram(&mut built);
    let at = json!({ "diagram": d, "source": from, "target": to });
    let p = import_with(&built, &sales, &shared, "public", at.clone());
    let shown = run(&mut built, "uml.package-import.add", p);
    let mut st = read_back(&built);
    let ends = [&sales, &shared].map(|id| st.by_uuid(Uuid::parse(id).unwrap()).unwrap());
    let hidden = importing(&mut st, ends[0], ends[1], 1);
    let hidden = st.uuid(hidden).unwrap().to_string();
    let mut s = over(st);
    let before = state(&s);
    let p = import_with(&s, &sales, &shared, "public", at.clone());
    let ask = s.execute("uml.package-import.add", &p).unwrap().value;
    let mut all = [candidate(&shown, &sales, &shared, json!("public")), candidate(&hidden, &sales, &shared, json!("private"))];
    all[0]["shown"] = json!(true);
    all[1]["shown"] = json!(false);
    assert_eq!(ask, json!({ "id": null, "outcome": "choiceRequired", "candidates": all }));
    assert_eq!(state(&s), before, "nothing changed and no undo step");
    let mut p = import_with(&s, &sales, &shared, "public", at);
    p["existing"] = json!(hidden);
    let picked = s.execute("uml.package-import.add", &p).unwrap().value;
    assert_eq!((&picked["id"], &picked["outcome"], &picked["candidates"]), (&json!(hidden), &json!("appearanceAdded"), &json!([all[1]])));
    let drawn: Vec<_> = import_lines(&s, &d).into_iter().map(|(e, ..)| e).collect();
    assert_eq!(drawn, [obj(&s, &shown), obj(&s, &hidden)], "the chosen one's line added beside the other");
    assert_eq!(imports(&s), 2, "never merged, none added");
}

/// Nodes that do not show the importing and the imported package, in that order, are refused as
/// `diagram.connect` refuses them, and so are a diagram that is none, a node of another diagram, a
/// node missing and nodes without a diagram: with no match, with one not shown and with one shown,
/// with nothing changed and no line drawn (AR-602).
#[test]
fn import_nodes_that_do_not_show_the_packages_are_refused_with_nothing_changed() {
    let mut s = session();
    let ([commerce, sales, shared], [d, from, to]) = imports_on_a_diagram(&mut s);
    let other = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": commerce, "name": "other" }));
    let elsewhere = run(&mut s, "diagram.place", json!({ "diagram": other, "element": sales, "x": 0, "y": 0 }));
    let billing = run(&mut s, "uml.package.add", json!({ "name": "Billing" }));
    let b = run(&mut s, "diagram.place", json!({ "diagram": d, "element": billing, "x": 800, "y": 0 }));
    let cases = [
        (json!({ "diagram": d, "source": to, "target": from }), "source", Reason::NotAtEnd { end: End::Source }),
        (json!({ "diagram": d, "source": from, "target": b }), "target", Reason::NotAtEnd { end: End::Target }),
        (json!({ "diagram": d, "source": elsewhere, "target": to }), "source", Reason::OtherDiagram),
        (json!({ "diagram": sales, "source": from, "target": to }), "diagram", Reason::NotA { kind: "diagram", name: "Sales".into() }),
        (json!({ "diagram": d, "source": from }), "target", Reason::IdEmpty { kind: "node" }),
        (json!({ "source": from, "target": to }), "diagram", Reason::IdEmpty { kind: "diagram" }),
        (json!({ "diagram": null, "target": to }), "diagram", Reason::IdEmpty { kind: "diagram" }),
    ];
    let refused = |s: &mut S, what: &str| {
        for (extra, key, reason) in &cases {
            let p = import_with(s, &sales, &shared, "public", extra.clone());
            let before = (state(s), import_lines(s, &d).len(), s.view().selection.clone());
            let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-import.add", &p) else { panic!("{what}: {p} is refused") };
            assert_eq!((error.key.as_deref(), error.reason.as_ref()), (Some(*key), Some(reason)), "{what}: {p}");
            assert_eq!((state(s), import_lines(s, &d).len(), s.view().selection.clone()), before, "{what}: {p} changed nothing");
        }
    };
    refused(&mut s, "no match");
    assert_eq!(imports(&s), 0, "none added");
    add(&mut s, &sales, &shared, "public");
    refused(&mut s, "a match not shown");
    let p = import_with(&s, &sales, &shared, "public", json!({ "diagram": d, "source": from, "target": to }));
    s.execute("uml.package-import.add", &p).unwrap();
    refused(&mut s, "a match shown");
}

/// The ids of a structure diagram of a new package Commerce placing `receiving` and `merged`, given
/// by their ids, once each: the diagram and the two nodes (AR-870).
fn merges_on_a_diagram(s: &mut S, receiving: &str, merged: &str) -> [String; 3] {
    let commerce = run(s, "uml.package.add", json!({ "name": "Commerce" }));
    let d = run(s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": commerce, "name": "Commerce" }));
    let [from, to] = [(receiving, 0), (merged, 400)].map(|(p, x)| run(s, "diagram.place", json!({ "diagram": d, "element": p, "x": x, "y": 0 })));
    [d, from, to]
}

/// The parameters of `uml.package-merge.add` from `receiving` to `merged`, on the revision `s` is
/// at, with `extra` beside them, such as a diagram and its nodes.
fn merging_with(s: &S, receiving: &str, merged: &str, extra: Json) -> Json {
    let mut p = merging(s, receiving, merged);
    p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    p
}

/// The number of merges in the session's model.
fn merges(s: &S) -> usize {
    s.doc().alive().filter(|o| s.doc().class_of(*o).ok() == Some(PACKAGE_MERGE)).count()
}

/// A merge's answer `out` as text, its id `m` written `<merge>`, so answers of two merges made
/// alike compare equal: the merge rules name it among the receiving package's merges.
fn merge_id_hidden(out: &Json, m: &str) -> String {
    out.to_string().replace(m, "<merge>")
}

/// A new merge with a diagram and its packages' nodes is added with its line there, from the
/// receiving package's node to the merged one's, labelled by its figure alone, as one undo step,
/// `created` as without a diagram; Undo takes the merge and its line back together. Its answer,
/// the property C1 broken, is the one the same merge gets without a diagram: a line is no part of
/// what the merge rules read (AR-870).
#[test]
fn on_a_diagram_a_new_merge_gets_its_line_in_the_same_undo_step_answered_as_without() {
    let (mut s, [sales, shared, _]) = orders(&["id"]);
    let [d, from, to] = merges_on_a_diagram(&mut s, &sales, &shared);
    let before = state(&s);
    let plain = s.execute("uml.package-merge.add", &merging(&s, &sales, &shared)).unwrap().value;
    s.undo().unwrap();
    let p = merging_with(&s, &sales, &shared, json!({ "diagram": d, "source": from, "target": to }));
    let out = s.execute("uml.package-merge.add", &p).unwrap().value;
    let m = out["id"].as_str().unwrap().to_string();
    assert_eq!((&out["outcome"], &out["candidates"], &out["status"]), (&json!("created"), &json!([]), &json!("violations")), "{out}");
    let plain_id = plain["id"].as_str().unwrap();
    assert_eq!(merge_id_hidden(&out, &m), merge_id_hidden(&plain, plain_id), "answered as without a diagram");
    assert_eq!(import_lines(&s, &d), [(obj(&s, &m), Value::Ref(obj(&s, &from)), Value::Ref(obj(&s, &to)), 0)]);
    assert_eq!((s.view().selection.clone(), s.undo_label()), (vec![obj(&s, &m)], Some("Add package merge")));
    s.undo().unwrap();
    assert_eq!(state(&s).0, before.0, "one undo step takes the merge and its line back");
    assert_eq!((merges(&s), import_lines(&s, &d).len()), (0, 0));
}

/// A merge added again on a diagram that shows it already is selected, as `selected` with its
/// candidate `shown`: nothing changes, no undo step is added, and its line keeps its route
/// (AR-870).
#[test]
fn on_a_diagram_that_shows_the_merge_it_is_selected_its_route_untouched() {
    let mut s = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let [d, from, to] = merges_on_a_diagram(&mut s, &sales, &shared);
    let at = json!({ "diagram": d, "source": from, "target": to });
    let p = merging_with(&s, &sales, &shared, at.clone());
    let m = run(&mut s, "uml.package-merge.add", p);
    let edge = s.doc().uuid(s.doc().list(obj(&s, &d), archforge_diagram::diagram::EDGE).unwrap()[0].as_ref().unwrap()).unwrap().to_string();
    run(&mut s, "diagram.route", json!({ "edge": edge, "points": [{ "x": 150, "y": 120 }, { "x": 220, "y": 120 }] }));
    run(&mut s, "view.select", json!({ "ids": [] }));
    let waypoints = |s: &S| format!("{:?}", s.doc().list(obj(s, &edge), archforge_diagram::edge::WAYPOINT).unwrap());
    let (before, route) = (state(&s), waypoints(&s));
    let again = s.execute("uml.package-merge.add", &merging_with(&s, &sales, &shared, at)).unwrap().value;
    let mut chosen = merge_candidate(&m, &sales, &shared, "noViolations");
    chosen["shown"] = json!(true);
    let want = json!({
        "id": m, "receiving_package": sales, "merged_package": shared, "status": "noViolations", "total": 0, "findings": [],
        "outcome": "selected", "candidates": [chosen],
    });
    assert_eq!(again, want);
    assert_eq!(state(&s), before, "nothing changed and no undo step");
    assert_eq!(waypoints(&s), route, "the line's route untouched");
    assert_eq!(s.view().selection, [obj(&s, &m)], "selected");
}

/// A merge added again on a diagram that does not show it gets its line there and nothing else,
/// as `appearanceAdded` with its candidate not `shown` before, one undo step, answered with its
/// validation as it is without a diagram; Undo takes the line back and the model keeps its one
/// merge, as it was (AR-870).
#[test]
fn on_a_diagram_that_does_not_show_the_merge_only_its_line_is_added() {
    let (mut s, [sales, shared, _]) = orders(&["id"]);
    let [d, from, to] = merges_on_a_diagram(&mut s, &sales, &shared);
    let m = merge(&mut s, &sales, &shared);
    let plain = s.execute("uml.package-merge.add", &merging(&s, &sales, &shared)).unwrap().value;
    assert_eq!(plain["outcome"], "selected", "{plain}");
    let (before, held) = (state(&s), merge_stored(&s, obj(&s, &m)));
    let p = merging_with(&s, &sales, &shared, json!({ "diagram": d, "source": from, "target": to }));
    let out = s.execute("uml.package-merge.add", &p).unwrap().value;
    let mut chosen = merge_candidate(&m, &sales, &shared, "violations");
    chosen["shown"] = json!(false);
    assert_eq!((&out["id"], &out["outcome"], &out["candidates"]), (&json!(m), &json!("appearanceAdded"), &json!([chosen])), "{out}");
    let validation = |o: &Json| (o["status"].clone(), o["total"].clone(), o["findings"].clone());
    assert_eq!(validation(&out), validation(&plain), "its validation as without a diagram");
    assert_eq!(import_lines(&s, &d), [(obj(&s, &m), Value::Ref(obj(&s, &from)), Value::Ref(obj(&s, &to)), 0)]);
    assert_eq!(merge_stored(&s, obj(&s, &m)), held, "the merge as it was");
    assert_eq!((merges(&s), s.undo_label()), (1, Some("Add package merge")), "the line alone, as one undo step");
    assert_eq!(s.view().selection, [obj(&s, &m)], "selected");
    s.undo().unwrap();
    assert_eq!(state(&s).0, before.0, "Undo takes the line back");
    assert_eq!((merges(&s), merge_stored(&s, obj(&s, &m))), (1, held), "the merge kept as it was");
}

/// Several merges joining the two packages in that order, as a loaded document may hold them,
/// asked with a diagram that shows one, give `choiceRequired` with each candidate saying whether
/// the diagram shows it, nothing changed; `existing` then picks the one not shown, whose line alone
/// is added (AR-870).
#[test]
fn several_merges_on_a_diagram_each_say_whether_it_shows_them() {
    let mut built = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut built, "uml.package.add", json!({ "name": n })));
    let [d, from, to] = merges_on_a_diagram(&mut built, &sales, &shared);
    let at = json!({ "diagram": d, "source": from, "target": to });
    let p = merging_with(&built, &sales, &shared, at.clone());
    let shown = run(&mut built, "uml.package-merge.add", p);
    let mut st = read_back(&built);
    let ends = [&sales, &shared].map(|id| st.by_uuid(Uuid::parse(id).unwrap()).unwrap());
    let hidden = merging_stored(&mut st, ends[0], ends[1]);
    let hidden = st.uuid(hidden).unwrap().to_string();
    let mut s = over(st);
    let before = state(&s);
    let ask = s.execute("uml.package-merge.add", &merging_with(&s, &sales, &shared, at.clone())).unwrap().value;
    let mut all = [merge_candidate(&shown, &sales, &shared, "noViolations"), merge_candidate(&hidden, &sales, &shared, "noViolations")];
    all[0]["shown"] = json!(true);
    all[1]["shown"] = json!(false);
    assert_eq!(ask, json!({ "id": null, "outcome": "choiceRequired", "candidates": all }));
    assert_eq!(state(&s), before, "nothing changed and no undo step");
    let mut p = merging_with(&s, &sales, &shared, at);
    p["existing"] = json!(hidden);
    let picked = s.execute("uml.package-merge.add", &p).unwrap().value;
    assert_eq!((&picked["id"], &picked["outcome"], &picked["candidates"]), (&json!(hidden), &json!("appearanceAdded"), &json!([all[1]])));
    let drawn: Vec<_> = import_lines(&s, &d).into_iter().map(|(e, ..)| e).collect();
    assert_eq!(drawn, [obj(&s, &shown), obj(&s, &hidden)], "the chosen one's line added beside the other");
    assert_eq!(merges(&s), 2, "never merged into one, none added");
}

/// Nodes that do not show the receiving and the merged package, in that order, are refused as
/// `diagram.connect` refuses them, and so are a diagram that is none, a node of another diagram, a
/// node missing and nodes without a diagram: with no match, with one not shown and with one shown,
/// with nothing changed and no line drawn (AR-870).
#[test]
fn merge_nodes_that_do_not_show_the_packages_are_refused_with_nothing_changed() {
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let [d, from, to] = merges_on_a_diagram(&mut s, &sales, &shared);
    let other = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": billing, "name": "other" }));
    let elsewhere = run(&mut s, "diagram.place", json!({ "diagram": other, "element": sales, "x": 0, "y": 0 }));
    let b = run(&mut s, "diagram.place", json!({ "diagram": d, "element": billing, "x": 800, "y": 0 }));
    let cases = [
        (json!({ "diagram": d, "source": to, "target": from }), "source", Reason::NotAtEnd { end: End::Source }),
        (json!({ "diagram": d, "source": from, "target": b }), "target", Reason::NotAtEnd { end: End::Target }),
        (json!({ "diagram": d, "source": elsewhere, "target": to }), "source", Reason::OtherDiagram),
        (json!({ "diagram": sales, "source": from, "target": to }), "diagram", Reason::NotA { kind: "diagram", name: "Sales".into() }),
        (json!({ "diagram": d, "source": from }), "target", Reason::IdEmpty { kind: "node" }),
        (json!({ "source": from, "target": to }), "diagram", Reason::IdEmpty { kind: "diagram" }),
        (json!({ "diagram": null, "target": to }), "diagram", Reason::IdEmpty { kind: "diagram" }),
    ];
    let refused = |s: &mut S, what: &str| {
        for (extra, key, reason) in &cases {
            let p = merging_with(s, &sales, &shared, extra.clone());
            let before = (state(s), import_lines(s, &d).len(), s.view().selection.clone());
            let Err(EngineError::Failed { error, .. }) = s.execute("uml.package-merge.add", &p) else { panic!("{what}: {p} is refused") };
            assert_eq!((error.key.as_deref(), error.reason.as_ref()), (Some(*key), Some(reason)), "{what}: {p}");
            assert_eq!((state(s), import_lines(s, &d).len(), s.view().selection.clone()), before, "{what}: {p} changed nothing");
        }
    };
    refused(&mut s, "no match");
    assert_eq!(merges(&s), 0, "none added");
    merge(&mut s, &sales, &shared);
    refused(&mut s, "a match not shown");
    s.execute("uml.package-merge.add", &merging_with(&s, &sales, &shared, json!({ "diagram": d, "source": from, "target": to }))).unwrap();
    refused(&mut s, "a match shown");
}
