//! Relating packages through the engine (AR-589): a package imports another publicly or privately,
//! the import held by the importing package with its visibility, as one undo step; every wrong end,
//! a package importing itself, a visibility that is no import's and a stale revision refused with
//! nothing changed and no undo step; imports saved as rows and read back; kept apart from the
//! classifier relationships; drawn on a structure diagram as dashed open arrows labelled «import»
//! or «access», once each (AR-591); imports removed alone or with their packages, counted, as one
//! undo step, their lines going with them, while a line removed keeps its import (AR-592); the
//! sweep.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::testing::sweep_with;
use archforge_engine::{End, EngineError, Options, Reason, Session};
use archforge_mof::{CompositeSlabs, Store, Uuid, Value};
use archforge_uml::{ALONE, PACKAGE_IMPORT, namespace, package_import, registry};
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
            json!({ "id": id, "importing_package": importing, "imported_package": imported, "visibility": visibility }),
            "{visibility}: its id, ends and visibility"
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
        (gone.as_str(), shared.as_str(), "importing_package", None, "there is no element"),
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

/// Imports are package relationships, not among the classifier ones: `uml.relationship.reconnect`
/// takes no import, with nothing changed.
#[test]
fn imports_are_package_relationships_and_reconnect_takes_none() {
    assert_eq!(archforge_uml::PACKAGE_RELATIONSHIPS, [PACKAGE_IMPORT]);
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

/// The relationships removing `ids` takes along beside those named, as the delete dialog and the
/// Models toast count them before and after (`relationships_going`).
fn going(s: &S, ids: &[&str]) -> usize {
    let objs: Vec<archforge_mof::Obj> = ids.iter().map(|id| obj(s, id)).collect();
    archforge_uml::commands::relationships_going(s.doc(), &objs).len()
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
    assert_eq!(going(&s, &[&public]), 0, "named, it takes no other relationship along");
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
    assert_eq!(going(&s, &[&sales]), 2);
    let answer = removal(&mut s, &[&sales]);
    assert_eq!(counts(&answer), (1, 0, 0, 2), "{answer}");
    assert!(!alive(&s, &sales) && !alive(&s, &own) && !alive(&s, &of_sales), "Sales went with its import and the import of it");
    assert_eq!(holder(&s, &order), root, "its class is handed up");
    assert_eq!(stored(&s, obj(&s, &elsewhere)), ends, "the import elsewhere is unchanged");
    assert_eq!(snapshot(&reread(&s)), snapshot(&s), "the rows read back are the rows");
    s.undo().unwrap();
    assert_eq!(snapshot(&s), was);
    // The imported package.
    assert_eq!(going(&s, &[&shared]), 2);
    let answer = removal(&mut s, &[&shared]);
    assert_eq!(counts(&answer), (0, 0, 0, 2), "{answer}");
    assert!(!alive(&s, &shared) && !alive(&s, &own) && !alive(&s, &elsewhere), "Shared went with both imports of it");
    assert!(alive(&s, &sales) && alive(&s, &billing) && alive(&s, &order) && alive(&s, &of_sales), "the importing packages stay");
    assert_eq!(snapshot(&reread(&s)), snapshot(&s), "the rows read back are the rows");
    s.undo().unwrap();
    // Named beside its package, an import goes once, counted once.
    assert_eq!(going(&s, &[&shared, &own]), 1);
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
    assert_eq!(going(&s, &[top]), 3, "every import at it and within it");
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
    assert_eq!(going(&s, &[&persistence]), 3, "the two imports and the dependency");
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
    assert_eq!(going(&s, &[&billing]), 2);
    let answer = removal(&mut s, &[&billing]);
    assert_eq!(counts(&answer), (1, 0, 0, 2), "{answer}");
    assert!(!alive(&s, &billing) && !alive(&s, &own) && !alive(&s, &of_billing), "Billing went with its import and the import of it");
    assert_eq!(holder(&s, &ledger), root, "Ledger is handed up");
    assert_eq!([&ledgers, &of_ledger].map(|i| stored(&s, obj(&s, i))), ends, "Ledger's import and the import of it stay unchanged");
    assert_eq!(snapshot(&reread(&s)), snapshot(&s), "the rows read back are the rows");
}

/// A structure diagram draws an import as a line from its importing package to its imported one,
/// dashed in a relationship's own look with an open arrow at the imported package, as a dependency
/// is, and labelled with its keyword as UML writes it, untranslated: «import» for a public import,
/// «access» for a private one. It has no name and no texts at its ends (AR-591).
#[test]
fn an_import_is_a_dashed_open_arrow_to_the_imported_package_labelled_import_or_access() {
    use archforge_diagram::Notation;
    use archforge_diagram::figure::EndMark;
    let uml = archforge_uml::UmlNotation;
    assert!(uml.connects(archforge_uml::STRUCTURE_DIAGRAM, PACKAGE_IMPORT), "a structure diagram draws imports");
    assert!(uml.text_slots(PACKAGE_IMPORT).is_empty(), "no name, nor any other text along it");
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let public = add(&mut s, &sales, &shared, "public");
    let private = add(&mut s, &billing, &shared, "private");
    for (i, importing, keyword) in [(&public, &sales, "«import»"), (&private, &billing, "«access»")] {
        let i = obj(&s, i);
        assert_eq!(uml.ends(s.doc(), i), Some((obj(&s, importing), obj(&s, &shared))), "{keyword}: from the importer to the imported package");
        let line = uml.line(s.doc(), i).unwrap();
        assert_eq!(line.ends.each_ref().map(|e| e.mark), [EndMark::None, EndMark::OpenArrow], "{keyword}: the arrow at the imported package");
        assert!(line.dashed && line.styled, "{keyword}: dashed, in a relationship's own look");
        assert!(line.ends.iter().all(|e| e.text.is_none() && e.role.is_none()), "{keyword}: nothing at its ends");
        assert_eq!(line.keyword.as_deref(), Some(keyword));
    }
}

/// A stereotype on an import, as a project's rows may hold one, is written after the import's
/// keyword in the same guillemets, the keyword first: «import, Audited», «access, Audited».
#[test]
fn an_imports_keyword_comes_before_its_stereotypes() {
    let mut s = session();
    let audit = run(&mut s, "uml.profile.add", json!({ "name": "Audit" }));
    let audited = run(&mut s, "uml.stereotype.add", json!({ "profile": audit, "name": "Audited", "extends": ["Package"] }));
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let public = add(&mut s, &sales, &shared, "public");
    let private = add(&mut s, &billing, &shared, "private");
    let (tables, junctions) = tables();
    let rows = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(1000);
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    let model = archforge_uml::commands::model(&st).unwrap();
    let at = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let stereotype = at(&st, &audited);
    for (i, keyword) in [(&public, "«import, Audited»"), (&private, "«access, Audited»")] {
        let i = at(&st, i);
        let application = st.create(archforge_uml::INSTANCE_SPECIFICATION).unwrap();
        st.push(application, archforge_uml::instance_specification::CLASSIFIER, Value::Ref(stereotype)).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(application)).unwrap();
        archforge_core::link(&mut st, model, archforge_uml::profiles::APPLICATION_LINK, application, i, None).unwrap();
        assert_eq!(archforge_uml::figures::line(&st, i).unwrap().keyword.as_deref(), Some(keyword));
    }
}

/// `diagram.connect` draws an import between the two packages a diagram shows, from the importer's
/// node to the imported package's, as one undo step; the other way round, and a second line for
/// the same import, are refused with nothing changed; `diagram.connect-all` draws it too (AR-591).
#[test]
fn an_import_between_two_packages_on_a_diagram_is_connected_once() {
    let mut s = session();
    let [commerce, sales, shared] = ["Commerce", "Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let d = run(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": commerce, "name": "Commerce" }));
    let [from, to] = [(&sales, 0), (&shared, 400)].map(|(p, x)| run(&mut s, "diagram.place", json!({ "diagram": d, "element": p, "x": x, "y": 0 })));
    let i = add(&mut s, &sales, &shared, "public");
    let edges = |s: &S| s.doc().list(obj(s, &d), archforge_diagram::diagram::EDGE).unwrap();
    let before = state(&s);
    let edge = run(&mut s, "diagram.connect", json!({ "diagram": d, "element": i, "source": from, "target": to }));
    assert_eq!(edges(&s), vec![Value::Ref(obj(&s, &edge))], "one line on the diagram");
    assert_eq!(s.doc().get(obj(&s, &edge), archforge_diagram::edge::ELEMENT).unwrap(), Value::Ref(obj(&s, &i)), "it shows the import");
    let after = state(&s);
    for (source, target, why) in [(&to, &from, Reason::NotAtEnd { end: End::Source }), (&from, &to, Reason::ShownAlready { name: i.clone() })] {
        let p = json!({ "diagram": d, "element": i, "source": source, "target": target });
        let Err(EngineError::Failed { error, .. }) = s.execute("diagram.connect", &p) else { panic!("{p} is refused") };
        assert_eq!(error.reason, Some(why), "{p}: {}", error.message);
        assert_eq!(state(&s), after, "{p}: nothing changed and no undo step");
    }
    s.undo().unwrap();
    assert_eq!(state(&s), before, "one undo step");
    assert_eq!(s.execute("diagram.connect-all", &json!({ "diagram": d })).unwrap().value["added"], 1);
    assert_eq!(edges(&s).len(), 1, "connect-all draws it");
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

/// The sweep over a model with an import: no command panics, takes too long or changes anything
/// when it refuses.
#[test]
fn the_sweep_over_a_model_with_an_import_finds_nothing() {
    let mut s = session();
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let i = add(&mut s, &sales, &shared, "private");
    let calls = sweep_with(&mut s, &[sales.as_str(), shared.as_str(), order.as_str(), i.as_str(), "not-an-id"], |st| {
        let (tables, junctions) = tables();
        format!("{:?}", archforge_mof::rows::snapshot(st, &tables, &junctions).unwrap())
    })
    .unwrap();
    assert!(calls > 100, "{calls}");
}
