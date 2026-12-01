//! A relationship's conversion previewed through the engine (AR-708): each of the six directions
//! among a dependency, a package import and a package merge, with the ends' roles kept in their
//! direction, the final fields, the fields removed with their values and the losses in fixed
//! sentences; a classifier end refused for an import and a merge, an import's visibility needed and
//! never assumed, the same kind refused, the merge rules refused and the rest not fully verified;
//! a damaged document's relationship on one package refused; the token's parts; and nothing
//! changed by any preview, refused or not, with no undo step.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::{End, EngineError, Options, Reason, Session};
use archforge_mof::{CompositeSlabs, Store, Uuid, Value};
use archforge_uml::{ALONE, package_import, packageable_element, registry};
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

/// The session's model as the rows it would save, its revision and its undo step's name.
fn state(s: &S) -> (String, archforge_engine::Revision, Option<String>) {
    let (tables, junctions) = tables();
    let rows = format!("{:?}", archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap());
    (rows, s.token(), s.undo_label().map(str::to_string))
}

/// The session's model saved as rows and read back into a store, to change as a damaged document may be.
fn read_back(s: &S) -> Store {
    let (tables, junctions) = tables();
    let rows = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(5000);
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    st
}

/// The revision `s` is at, as `expected_revision` takes it.
fn token(s: &S) -> Json {
    let at = s.token();
    json!({ "history": at.history, "revision": at.revision })
}

/// The element with the id `id` in `st`.
fn obj(st: &Store, id: &str) -> archforge_mof::Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

/// The preview of converting `relationship` with the further parameters `more`, which must
/// succeed, checked to change nothing and keep no undo step.
fn preview(s: &mut S, relationship: &str, more: Json) -> Json {
    let before = state(s);
    let mut p = json!({ "relationship": relationship });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let out = s.execute("uml.relationship.convert.preview", &p).unwrap_or_else(|e| panic!("{p}: {e}")).value;
    assert_eq!(state(s), before, "{p}: nothing changed, no undo step");
    out
}

/// The preview with the parameters `more`, which must be refused with nothing changed and no undo
/// step: its parameter, its reason and its message.
fn refused(s: &mut S, relationship: &str, more: Json) -> (Option<String>, Option<Reason>, String) {
    let before = state(s);
    let mut p = json!({ "relationship": relationship });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let Err(EngineError::Failed { error, .. }) = s.execute("uml.relationship.convert.preview", &p) else { panic!("{p} is refused") };
    assert_eq!(state(s), before, "{p}: nothing changed, no undo step");
    (error.key, error.reason, error.message)
}

/// Two packages, Sales and Shared, and between them, Sales to Shared, the dependency "Pricing
/// lookup", a public import and a merge; and Billing's private import of Shared.
struct Model {
    sales: String,
    shared: String,
    dependency: String,
    import: String,
    private: String,
    merge: String,
}

/// The session with [`Model`] made.
fn model() -> (S, Model) {
    let mut s = session();
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let dependency = run(&mut s, "uml.dependency.add", json!({ "client": sales, "supplier": shared, "name": "Pricing lookup" }));
    let import = |s: &mut S, from: &str, visibility: &str| {
        let p = json!({ "importing_package": from, "imported_package": shared, "visibility": visibility, "expected_revision": token(s) });
        run(s, "uml.package-import.add", p)
    };
    let (import, private) = (import(&mut s, &sales, "public"), import(&mut s, &billing, "private"));
    let p = json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": token(&s) });
    let merge = run(&mut s, "uml.package-merge.add", p);
    (s, Model { sales, shared, dependency, import, private, merge })
}

/// The ends as a preview gives them: each id, its role and the role it becomes.
fn ends(out: &Json) -> Vec<(String, String, String)> {
    let end = |e: &Json| (e["id"].as_str().unwrap().into(), e["role"].as_str().unwrap().into(), e["becomes"].as_str().unwrap().into());
    out["ends"].as_array().unwrap().iter().map(end).collect()
}

/// The losses' codes as a preview gives them.
fn losses(out: &Json) -> Vec<&str> {
    out["losses"].as_array().unwrap().iter().map(|l| l["loss"].as_str().unwrap()).collect()
}

/// Each of the six directions keeps the direction, the end drawn from owning the result, with its
/// final fields, the fields removed with their values and the losses in fixed sentences: a
/// dependency's name and its own visibility, public as every new one is, are removed; an import's visibility, and with
/// it the availability of its members and, for a public one only, their passing on; a merge's
/// contribution, with no member deleted. A dependency and an import meet every rule checked; a
/// merge is not fully verified, naming the rules unchecked. Nothing changes.
#[test]
fn each_of_the_six_directions_keeps_the_direction_and_says_what_is_lost() {
    let (mut s, m) = model();
    let (sales, shared) = (m.sales.as_str(), m.shared.as_str());
    let roles = |from: [&str; 2], to: [&str; 2]| vec![(sales.into(), from[0].into(), to[0].into()), (shared.into(), from[1].into(), to[1].into())];
    let [dependency, import, merge] = [["client", "supplier"], ["importing_package", "imported_package"], ["receiving_package", "merged_package"]];
    let name_removed = json!([{ "field": "name", "value": "Pricing lookup" }, { "field": "visibility", "value": "public" }]);
    let visibility_removed = json!([{ "field": "visibility", "value": "public" }]);
    let unverified = |out: &Json| {
        let v = &out["validation"];
        assert_eq!((v["status"].as_str(), v["total"].as_u64()), (Some("notFullyVerified"), Some(1)), "{out}");
        let f = &v["findings"][0];
        assert_eq!((f["rule"].as_str(), f["status"].as_str()), (Some("merge.unchecked"), Some("unresolved")));
        assert_eq!((f["subjects"].clone(), f["paths"].clone()), (json!([sales, shared]), json!(["Model::Sales", "Model::Shared"])));
        assert!(!f["unchecked"].as_array().unwrap().is_empty());
    };
    let clean = json!({ "status": "noViolations", "total": 0, "findings": [] });

    let out = preview(&mut s, &m.dependency, json!({ "target_kind": "package_import", "visibility": "private" }));
    assert_eq!((out["kind"].as_str(), out["target_kind"].as_str()), (Some("dependency"), Some("package_import")));
    assert_eq!(ends(&out), roles(dependency, import));
    assert_eq!(out["ends"][0]["path"], "Model::Sales");
    assert_eq!(out["final"], json!({ "owner": sales, "visibility": "private" }));
    assert_eq!((out["removed"].clone(), losses(&out)), (name_removed.clone(), vec![]));
    assert_eq!(out["validation"], clean);

    let out = preview(&mut s, &m.dependency, json!({ "target_kind": "package_merge" }));
    assert_eq!(ends(&out), roles(dependency, merge));
    assert_eq!((out["final"].clone(), out["removed"].clone(), losses(&out)), (json!({ "owner": sales }), name_removed, vec![]));
    unverified(&out);

    let new_dependency = json!({ "owner": sales, "name": "", "name_expression": null, "visibility": "public" });
    let out = preview(&mut s, &m.import, json!({ "target_kind": "dependency" }));
    assert_eq!(ends(&out), roles(import, dependency));
    assert_eq!((out["final"].clone(), out["removed"].clone()), (new_dependency.clone(), visibility_removed.clone()));
    assert_eq!(losses(&out), ["importAvailability", "importReexport"]);
    assert_eq!(out["losses"][0]["said"], "The imported package's members are no longer available in the importing package through this import.");
    assert_eq!(out["validation"], clean);

    let out = preview(&mut s, &m.import, json!({ "target_kind": "package_merge" }));
    assert_eq!(ends(&out), roles(import, merge));
    assert_eq!((out["removed"].clone(), losses(&out)), (visibility_removed, vec!["importAvailability", "importReexport"]));
    unverified(&out);

    // A private import passes nothing on, so it loses no passing on.
    let out = preview(&mut s, &m.private, json!({ "target_kind": "dependency" }));
    assert_eq!((out["removed"].clone(), losses(&out)), (json!([{ "field": "visibility", "value": "private" }]), vec!["importAvailability"]));
    assert_eq!(out["final"]["owner"], out["ends"][0]["id"], "the importing package, a package, owns the dependency");

    let out = preview(&mut s, &m.merge, json!({ "target_kind": "dependency" }));
    assert_eq!(ends(&out), roles(merge, dependency));
    assert_eq!((out["final"].clone(), out["removed"].clone(), losses(&out)), (new_dependency, json!([]), vec!["mergeContribution"]));
    let said = "The receiving package no longer takes in the merged package's contents; no member of either package is deleted.";
    assert_eq!(out["losses"][0]["said"], said);

    let out = preview(&mut s, &m.merge, json!({ "target_kind": "package_import", "visibility": "public" }));
    assert_eq!(ends(&out), roles(merge, import));
    assert_eq!((out["final"].clone(), losses(&out)), (json!({ "owner": sales, "visibility": "public" }), vec!["mergeContribution"]));
    assert_eq!(out["validation"], clean);
}

/// The parameters that convert to `target`, with a public visibility for an import, which needs one.
fn to(target: &str) -> Json {
    if target == "package_import" { json!({ "target_kind": target, "visibility": "public" }) } else { json!({ "target_kind": target }) }
}

/// A dependency whose client or supplier is a classifier converts to no import and no merge: the
/// end is refused under `target_kind` as the wrong end of the new kind, typed with the end and its
/// kind, the sentence naming the package-only rule; nothing changes.
#[test]
fn a_classifier_end_is_refused_for_an_import_and_a_merge() {
    let (mut s, m) = model();
    let order = run(&mut s, "uml.class.add", json!({ "package": m.sales, "name": "Order" }));
    let from_class = run(&mut s, "uml.dependency.add", json!({ "client": order, "supplier": m.shared }));
    let to_class = run(&mut s, "uml.dependency.add", json!({ "client": m.shared, "supplier": order }));
    for (d, role, end) in [(&from_class, "client", End::Source), (&to_class, "supplier", End::Target)] {
        for (target, relationship) in [("package_import", "package import"), ("package_merge", "package merge")] {
            let message = format!("the {role} is a class; a {relationship} joins two packages of this model only");
            let want = (Some("target_kind".to_string()), Some(Reason::WrongEnd { relationship, end, kind: "class" }), message);
            assert_eq!(refused(&mut s, d, to(target)), want, "{role} {target}");
        }
    }
}

/// An import's visibility is said, never assumed: left out it is refused as needed, a word other
/// than public or private before the command runs; the other two kinds take none here. Nothing
/// changes.
#[test]
fn an_import_needs_its_visibility_and_the_other_kinds_take_none() {
    let (mut s, m) = model();
    let (key, reason, _) = refused(&mut s, &m.dependency, json!({ "target_kind": "package_import" }));
    assert_eq!((key.as_deref(), reason), (Some("visibility"), Some(Reason::VisibilityNeeded)));
    let p = json!({ "relationship": m.merge, "target_kind": "package_import", "visibility": "protected" });
    let got = s.execute("uml.relationship.convert.preview", &p);
    assert!(matches!(&got, Err(EngineError::NotAChoice { key, choices }) if key == "visibility" && *choices == ["public", "private"]), "{got:?}");
    for (r, target) in [(&m.import, "dependency"), (&m.dependency, "package_merge"), (&m.merge, "dependency")] {
        let (key, reason, message) = refused(&mut s, r, json!({ "target_kind": target, "visibility": "public" }));
        assert_eq!((key.as_deref(), reason), (Some("visibility"), None), "{target}");
        assert!(message.ends_with("takes no visibility here; leave it out"), "{message}");
    }
}

/// A relationship is never converted to the kind it is: refused under `target_kind`, typed with
/// that kind; a kind no conversion knows is refused before the command runs, and an element that is
/// no dependency, import or merge under `relationship`.
#[test]
fn the_same_kind_and_what_is_no_such_relationship_are_refused() {
    let (mut s, m) = model();
    for (r, target, kind) in
        [(&m.dependency, "dependency", "dependency"), (&m.import, "package_import", "package import"), (&m.merge, "package_merge", "package merge")]
    {
        let (key, reason, message) = refused(&mut s, r, to(target));
        assert_eq!((key.as_deref(), reason), (Some("target_kind"), Some(Reason::SameKind { relationship: kind })));
        assert_eq!(message, format!("the relationship is a {kind} already; choose another kind"));
    }
    let got = s.execute("uml.relationship.convert.preview", &json!({ "relationship": m.dependency, "target_kind": "usage" }));
    assert!(matches!(&got, Err(EngineError::NotAChoice { key, .. }) if key == "target_kind"), "{got:?}");
    let (key, reason, message) = refused(&mut s, &m.sales, to("dependency"));
    assert_eq!((key.as_deref(), reason), (Some("relationship"), None));
    assert!(message.ends_with("is no dependency, package import or package merge"), "{message}");
}

/// A merge the merge rules about its two packages refuse is refused as adding it would be, under
/// `target_kind`: one that would close a cycle of merges (C1) and one whose receiving package holds
/// the merged one (C3). Nothing changes.
#[test]
fn the_merge_rules_refuse_a_conversion_to_a_merge() {
    let (mut s, m) = model();
    let back = run(&mut s, "uml.dependency.add", json!({ "client": m.shared, "supplier": m.sales }));
    let orders = run(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": m.sales }));
    let down = run(&mut s, "uml.dependency.add", json!({ "client": m.sales, "supplier": orders }));
    for (d, rule) in [(&back, "merge.general.C1"), (&down, "merge.general.C3")] {
        let (key, reason, message) = refused(&mut s, d, to("package_merge"));
        assert_eq!(key.as_deref(), Some("target_kind"), "{rule}");
        assert!(matches!(reason, Some(Reason::MergeViolation(v)) if v.rule == rule), "{rule}: {message}");
    }
}

/// The token is the history and the revision the preview read and a digest of what it says: the
/// same preview has the same digest, another visibility or a renamed dependency another, the latter
/// on a later revision.
#[test]
fn the_token_holds_the_revision_read_and_a_digest_of_the_preview() {
    let (mut s, m) = model();
    let read = |s: &mut S, visibility: &str| preview(s, &m.dependency, json!({ "target_kind": "package_import", "visibility": visibility }));
    let first = read(&mut s, "public");
    let at = s.token();
    let token = &first["token"];
    assert_eq!((token["history"].as_u64(), token["revision"].as_u64()), (Some(at.history), Some(at.revision)));
    let digest = token["digest"].as_str().unwrap();
    assert!(digest.len() == 16 && digest.chars().all(|c| c.is_ascii_hexdigit()), "{digest}");
    assert_eq!(read(&mut s, "public")["token"], first["token"], "the same preview, the same token");
    assert_ne!(read(&mut s, "private")["token"]["digest"], first["token"]["digest"], "another final visibility");
    run(&mut s, "uml.relationship.rename", json!({ "relationship": m.dependency, "name": "Rates" }));
    let renamed = read(&mut s, "public");
    assert_ne!(renamed["token"]["revision"], first["token"]["revision"]);
    assert_ne!(renamed["token"]["digest"], first["token"]["digest"], "another name removed");
}

/// A dependency a document holds with a name expression and a visibility of its own loses both
/// beside its name, each with its value; an import a damaged document holds on one package alone
/// converts to no dependency and no merge, refused as joining a package to itself.
#[test]
fn a_loaded_dependency_s_own_fields_are_removed_and_a_relationship_on_one_package_refused() {
    let (s, m) = model();
    let mut st = read_back(&s);
    let d = obj(&st, &m.dependency);
    let expression = st.create(archforge_uml::STRING_EXPRESSION).unwrap();
    st.set(d, archforge_uml::named_element::NAME_EXPRESSION, Value::Ref(expression)).unwrap();
    st.set(d, packageable_element::VISIBILITY, Value::Enum(archforge_uml::VisibilityKind::Private.index())).unwrap();
    st.set(obj(&st, &m.import), package_import::IMPORTED_PACKAGE, Value::Ref(obj(&st, &m.sales))).unwrap();
    let expression = st.uuid(expression).unwrap().to_string();
    let mut s = over(st);
    let out = preview(&mut s, &m.dependency, to("package_merge"));
    let removed = json!([
        { "field": "name", "value": "Pricing lookup" },
        { "field": "name_expression", "value": expression },
        { "field": "visibility", "value": "private" },
    ]);
    assert_eq!(out["removed"], removed);
    let (key, reason, _) = refused(&mut s, &m.import, to("dependency"));
    assert_eq!((key.as_deref(), reason), (Some("target_kind"), Some(Reason::DependsOnItself { kind: "package" })));
    let (key, reason, _) = refused(&mut s, &m.import, to("package_merge"));
    assert_eq!((key.as_deref(), reason), (Some("target_kind"), Some(Reason::Itself { relationship: "package merge", kind: "package" })));
}

/// What a damaged document may hold is checked as the new kind needs it: an unnamed dependency
/// loses no name; a dependency of two suppliers joins no one element to one other and is refused
/// under `relationship`; an import held by a class converts to a dependency owned by the class's
/// package but to no merge, the class its wrong end; and an import of a package outside the model
/// converts to no merge and no dependency, that package its wrong end.
#[test]
fn a_damaged_document_s_ends_are_checked_as_the_new_kind_needs_them() {
    let (mut s, m) = model();
    let order = run(&mut s, "uml.class.add", json!({ "package": m.sales, "name": "Order" }));
    let unnamed = run(&mut s, "uml.dependency.add", json!({ "client": m.shared, "supplier": m.sales }));
    let out = preview(&mut s, &unnamed, to("package_import"));
    assert_eq!(out["removed"], json!([{ "field": "visibility", "value": "public" }]), "no name to remove");
    let mut st = read_back(&s);
    let d = obj(&st, &m.dependency);
    st.push(d, archforge_uml::dependency::SUPPLIER, Value::Ref(obj(&st, &m.sales))).unwrap();
    let (class, imported) = (obj(&st, &order), obj(&st, &m.shared));
    let by_class = st.create(archforge_uml::PACKAGE_IMPORT).unwrap();
    st.set(by_class, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).unwrap();
    st.set(by_class, package_import::VISIBILITY, Value::Enum(archforge_uml::VisibilityKind::Public.index())).unwrap();
    st.push(class, archforge_uml::namespace::PACKAGE_IMPORT, Value::Ref(by_class)).unwrap();
    let stray = st.create(archforge_uml::PACKAGE).unwrap();
    st.set(obj(&st, &m.import), package_import::IMPORTED_PACKAGE, Value::Ref(stray)).unwrap();
    let by_class = st.uuid(by_class).unwrap().to_string();
    let mut s = over(st);
    let (key, reason, message) = refused(&mut s, &m.dependency, to("package_import"));
    assert_eq!((key.as_deref(), reason, message.as_str()), (Some("relationship"), None, "the dependency joins no one element to one other"));
    let out = preview(&mut s, &by_class, to("dependency"));
    assert_eq!((out["final"]["owner"].as_str(), out["ends"][0]["id"].as_str()), (Some(m.sales.as_str()), Some(order.as_str())));
    let (_, reason, _) = refused(&mut s, &by_class, to("package_merge"));
    assert_eq!(reason, Some(Reason::WrongEnd { relationship: "package merge", end: End::Source, kind: "class" }));
    let (_, reason, message) = refused(&mut s, &m.import, to("package_merge"));
    assert_eq!(reason, Some(Reason::WrongEnd { relationship: "package merge", end: End::Target, kind: "package" }), "{message}");
    let (_, reason, message) = refused(&mut s, &m.import, to("dependency"));
    assert_eq!(reason, Some(Reason::WrongEnd { relationship: "dependency", end: End::Target, kind: "package" }));
    assert_eq!(message, "the imported_package is a package; a dependency joins packages and classifiers of this model only");
}
