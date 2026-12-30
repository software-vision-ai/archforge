#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::{EDGE, LABEL, ProjectView, diagram, edge, label};
use archforge_engine::{End, EngineError, Options, Reason, Session};
use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::{
    ALONE, COMMENT, DEPENDENCY, PACKAGE_IMPORT, PACKAGE_MERGE, STRUCTURE_DIAGRAM, comment, convert, dependency, element, named_element,
    package_import, packageable_element, registry,
};
use serde_json::{Value as Json, json};
type S = Session<Store, ProjectView>;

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

fn over(st: Store) -> S {
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

fn session() -> S {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    over(st)
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

fn tables() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect(),
    )
}

fn state(s: &S) -> (String, archforge_engine::Revision, Option<String>) {
    let (tables, junctions) = tables();
    let rows = format!("{:?}", archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap());
    (rows, s.token(), s.undo_label().map(str::to_string))
}

fn read_back(s: &S) -> Store {
    read_back_at(s, 5000)
}

fn read_back_at(s: &S, start: u64) -> Store {
    let (tables, junctions) = tables();
    let rows = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(start);
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    st
}

fn token(s: &S) -> Json {
    let at = s.token();
    json!({ "history": at.history, "revision": at.revision })
}

fn obj(st: &Store, id: &str) -> archforge_mof::Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

fn preview(s: &mut S, relationship: &str, more: Json) -> Json {
    let before = state(s);
    let mut p = json!({ "relationship": relationship });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let out = s.execute("uml.relationship.convert.preview", &p).unwrap_or_else(|e| panic!("{p}: {e}")).value;
    assert_eq!(state(s), before, "{p}: nothing changed, no undo step");
    out
}

fn unnumbered(mut out: Json) -> Json {
    out["token"].as_object_mut().unwrap().remove("preview");
    out
}

fn refused(s: &mut S, relationship: &str, more: Json) -> (Option<String>, Option<Reason>, String) {
    let before = state(s);
    let mut p = json!({ "relationship": relationship });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let Err(EngineError::Failed { error, .. }) = s.execute("uml.relationship.convert.preview", &p) else { panic!("{p} is refused") };
    assert_eq!(state(s), before, "{p}: nothing changed, no undo step");
    (error.key, error.reason, error.message)
}

struct Model {
    sales: String,
    shared: String,
    billing: String,
    dependency: String,
    import: String,
    private: String,
    merge: String,
}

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
    (s, Model { sales, shared, billing, dependency, import, private, merge })
}

fn remove(s: &mut S, ids: &[&String]) {
    run(s, "element.remove", json!({ "ids": ids }));
}

fn lone(keep: fn(&Model) -> &String) -> (S, Model) {
    let (mut s, m) = model();
    let gone: Vec<&String> = [&m.dependency, &m.import, &m.merge].into_iter().filter(|r| *r != keep(&m)).collect();
    remove(&mut s, &gone);
    (s, m)
}

fn ends(out: &Json) -> Vec<(String, String, String)> {
    let end = |e: &Json| (e["id"].as_str().unwrap().into(), e["role"].as_str().unwrap().into(), e["becomes"].as_str().unwrap().into());
    out["ends"].as_array().unwrap().iter().map(end).collect()
}

fn losses(out: &Json) -> Vec<&str> {
    out["losses"].as_array().unwrap().iter().map(|l| l["loss"].as_str().unwrap()).collect()
}

#[test]
fn each_of_the_six_directions_keeps_the_direction_and_says_what_is_lost() {
    let (mut s, m) = lone(|m| &m.dependency);
    let (sales, shared) = (m.sales.as_str(), m.shared.as_str());
    let roles = |from: [&str; 2], to: [&str; 2]| vec![(sales.into(), from[0].into(), to[0].into()), (shared.into(), from[1].into(), to[1].into())];
    let [dependency, import, merge] = [["client", "supplier"], ["importing_package", "imported_package"], ["receiving_package", "merged_package"]];
    let name_removed = json!([{ "field": "name", "value": "Pricing lookup" }, { "field": "visibility", "value": "public" }]);
    let visibility_removed = json!([{ "field": "visibility", "value": "public" }]);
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
    assert_eq!(out["validation"], clean);

    let new_dependency = json!({ "owner": sales, "name": "", "name_expression": null, "visibility": "public" });
    let (mut s, m) = lone(|m| &m.import);
    let out = preview(&mut s, &m.import, json!({ "target_kind": "dependency" }));
    assert_eq!(ends(&out), roles(import, dependency));
    assert_eq!((out["final"].clone(), out["removed"].clone()), (new_dependency.clone(), visibility_removed.clone()));
    assert_eq!(losses(&out), ["importAvailability", "importReexport"]);
    assert_eq!(out["losses"][0]["said"], "The imported package's members are no longer available in the importing package through this import.");
    assert_eq!(out["validation"], clean);

    let out = preview(&mut s, &m.import, json!({ "target_kind": "package_merge" }));
    assert_eq!(ends(&out), roles(import, merge));
    assert_eq!((out["removed"].clone(), losses(&out)), (visibility_removed, vec!["importAvailability", "importReexport"]));
    assert_eq!(out["validation"], clean);

    let out = preview(&mut s, &m.private, json!({ "target_kind": "dependency" }));
    assert_eq!((out["removed"].clone(), losses(&out)), (json!([{ "field": "visibility", "value": "private" }]), vec!["importAvailability"]));
    assert_eq!(out["final"]["owner"], out["ends"][0]["id"], "the importing package, a package, owns the dependency");

    let (mut s, m) = lone(|m| &m.merge);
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

fn to(target: &str) -> Json {
    if target == "package_import" { json!({ "target_kind": target, "visibility": "public" }) } else { json!({ "target_kind": target }) }
}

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

const UNMADE: &str = "00000000-0000-0000-0000-000000000000";

fn validation_of(out: &Json) -> Json {
    json!({ "status": out["status"], "total": out["total"], "findings": out["findings"] })
}

fn orders(shared: Json) -> (S, [String; 3]) {
    let mut s = session();
    let [sales, shared_id] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    for (package, more) in [(&sales, json!({})), (&shared_id, shared)] {
        let order = run(&mut s, "uml.class.add", json!({ "package": package, "name": "Order" }));
        let mut p = json!({ "class": order, "name": "id", "type": "Integer" });
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        run(&mut s, "uml.attribute.add", p);
    }
    let dependency = run(&mut s, "uml.dependency.add", json!({ "client": sales, "supplier": shared_id }));
    (s, [sales, shared_id, dependency])
}

fn as_added(shared: Json, id: &str) -> String {
    let (mut s, [sales, shared, dependency]) = orders(shared);
    remove(&mut s, &[&dependency]);
    let p = json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": token(&s) });
    let out = s.execute("uml.package-merge.add", &p).unwrap().value;
    validation_of(&out).to_string().replace(out["id"].as_str().unwrap(), id)
}

#[test]
fn a_conversion_into_a_merge_answers_its_merge_check_as_adding_the_merge_does() {
    let broken = json!({ "static": true });
    let (mut s, [_, _, dependency]) = orders(broken.clone());
    let before = state(&s);
    let previewed = preview(&mut s, &dependency, to("package_merge"));
    let v = &previewed["validation"];
    assert_eq!((&v["status"], &v["total"]), (&json!("violations"), &json!(2)), "{v}");
    let rules: Vec<&Json> = v["findings"].as_array().unwrap().iter().map(|f| &f["rule"]).collect();
    assert_eq!(rules, [&json!("merge.general.C5"), &json!("merge.property.C1")], "{v}");
    assert_eq!(v["findings"][0]["subjects"], json!([UNMADE]), "the merge it makes, by the nil id");
    assert_eq!(v["findings"][1]["paths"], json!(["Model::Sales::Order::id", "Model::Shared::Order::id"]));
    let applied = apply(&mut s, &dependency, to("package_merge"));
    let new = applied["id"].as_str().unwrap();
    assert_eq!(applied["validation"].to_string(), v.to_string().replace(UNMADE, new), "applied as previewed");
    assert_eq!(applied["validation"].to_string(), as_added(broken, new), "as adding the merge answers");
    assert_eq!(s.undo_label(), Some("Apply relationship conversion"), "one undo step");
    step(&mut s, "edit.undo");
    assert_eq!(state(&s), before, "undone, the model as it was");
    for (shared, status, total) in [(json!({}), "noViolations", 0), (json!({ "type": "" }), "notFullyVerified", 2)] {
        let (mut s, [_, _, dependency]) = orders(shared.clone());
        let previewed = preview(&mut s, &dependency, to("package_merge"));
        assert_eq!((&previewed["validation"]["status"], &previewed["validation"]["total"]), (&json!(status), &json!(total)), "{shared}");
        let applied = apply(&mut s, &dependency, to("package_merge"));
        let new = applied["id"].as_str().unwrap();
        assert_eq!(applied["validation"].to_string(), previewed["validation"].to_string().replace(UNMADE, new), "{shared}");
        assert_eq!(applied["validation"].to_string(), as_added(shared.clone(), new), "{shared}");
    }
}

#[test]
fn a_merge_in_violation_does_not_stop_a_conversion_beside_it() {
    let (mut s, [sales, shared, dependency]) = orders(json!({ "static": true }));
    let p = json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": token(&s) });
    let stored = run(&mut s, "uml.package-merge.add", p);
    let reused = preview(&mut s, &dependency, to("package_merge"));
    assert_eq!(reused["survivor"]["id"], json!(stored), "{reused}");
    let v = &reused["validation"];
    assert_eq!((&v["status"], &v["findings"][0]["subjects"]), (&json!("violations"), &json!([stored])), "the survivor by its id: {v}");
    let billing = run(&mut s, "uml.package.add", json!({ "name": "Billing" }));
    let other = run(&mut s, "uml.dependency.add", json!({ "client": sales, "supplier": billing }));
    let previewed = preview(&mut s, &other, to("package_merge"));
    let c1 = |v: &Json| v["findings"].as_array().unwrap().iter().find(|f| f["rule"] == "merge.property.C1").map(|f| f["paths"].clone());
    let v = &previewed["validation"];
    assert_eq!((&v["status"], c1(v)), (&json!("violations"), Some(json!(["Model::Sales::Order::id", "Model::Shared::Order::id"]))), "{v}");
    assert_eq!(v["findings"][0]["subjects"], json!([stored, UNMADE]), "C5 names both merges: {v}");
    let applied = apply(&mut s, &other, to("package_merge"));
    let new = applied["id"].as_str().unwrap();
    assert_eq!(applied["validation"].to_string(), v.to_string().replace(UNMADE, new), "applied as previewed");
    assert_eq!(s.undo_label(), Some("Apply relationship conversion"), "applied as one undo step");
}

#[test]
fn a_conversion_whose_merge_check_reaches_a_limit_is_refused() {
    let mut s = session();
    let [shared, deep, top] = ["Shared", "Deep", "L0"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let dependency = run(&mut s, "uml.dependency.add", json!({ "client": deep, "supplier": shared }));
    let mut st = read_back(&s);
    let (mut last, deep) = (obj(&st, &top), obj(&st, &deep));
    for level in 1..257 {
        let p = st.create(archforge_uml::PACKAGE).unwrap();
        st.set(p, named_element::NAME, Value::str(&format!("L{level}"))).unwrap();
        st.push(last, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(p)).unwrap();
        last = p;
    }
    st.push(last, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(deep)).unwrap();
    let mut s = over(st);
    let (key, reason, message) = refused(&mut s, &dependency, to("package_merge"));
    let limit = archforge_engine::ResourceLimit { resource: "depth", attempted: 257, cap: 256 };
    assert_eq!((key.as_deref(), reason), (Some("target_kind"), Some(Reason::ResourceLimit(Box::new(limit)))), "{message}");
}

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
    let again = read(&mut s, "public");
    assert_eq!(again["token"]["digest"], first["token"]["digest"], "the same preview, the same digest");
    assert_ne!(again["token"]["preview"], first["token"]["preview"], "each preview numbered");
    assert!(again["token"]["preview"].is_u64());
    assert_ne!(read(&mut s, "private")["token"]["digest"], first["token"]["digest"], "another final visibility");
    run(&mut s, "uml.relationship.rename", json!({ "relationship": m.dependency, "name": "Rates" }));
    let renamed = read(&mut s, "public");
    assert_ne!(renamed["token"]["revision"], first["token"]["revision"]);
    assert_ne!(renamed["token"]["digest"], first["token"]["digest"], "another name removed");
}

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

struct Drawn {
    both: String,
    original_only: String,
    survivor_only: String,
    line: String,
    beside: String,
    alone: String,
    label: String,
}

fn drawn(s: &mut S, m: &Model) -> Drawn {
    let billing = obj(s.doc(), &m.private);
    let billing = s.doc().container(billing).unwrap().unwrap().0;
    let billing = s.doc().uuid(billing).unwrap().to_string();
    let add = |s: &mut S, of: &str, name: &str| run(s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": of, "name": name }));
    let survivor_only = add(s, &m.shared, "Shared overview");
    let original_only = add(s, &m.sales, "Sales overview");
    let both = add(s, &billing, "Billing view");
    let lines = |s: &mut S, d: &str, shown: &[&str]| -> Vec<String> {
        let [from, to] =
            [(&m.sales, 0), (&m.shared, 400)].map(|(e, x)| run(s, "diagram.place", json!({ "diagram": d, "element": e, "x": x, "y": 0 })));
        shown.iter().map(|r| run(s, "diagram.connect", json!({ "diagram": d, "source": from, "target": to, "element": r }))).collect()
    };
    let [line_in_both, beside] = lines(s, &both, &[&m.dependency, &m.import]).try_into().unwrap();
    lines(s, &original_only, &[&m.dependency]);
    let alone = lines(s, &survivor_only, &[&m.import]).remove(0);
    run(s, "diagram.route", json!({ "edge": line_in_both, "points": [{ "x": 200, "y": 150 }, { "x": 300, "y": 150 }] }));
    run(s, "diagram.style", json!({ "ids": [line_in_both], "stroke": "#cc0000" }));
    let label = run(s, "diagram.label", json!({ "edge": line_in_both, "kind": "name", "dx": 4, "dy": 12 }));
    Drawn { both, original_only, survivor_only, line: line_in_both, beside, alone, label }
}

fn per_diagram(out: &Json) -> Vec<(String, Json, Json, Json, u64, u64)> {
    let row = |a: &Json| {
        (
            a["name"].as_str().unwrap().into(),
            a["kept"]["id"].clone(),
            a["survivor_line"].clone(),
            a["removed_edges"].clone(),
            a["before"].as_u64().unwrap(),
            a["after"].as_u64().unwrap(),
        )
    };
    out.as_array().unwrap().iter().map(row).collect()
}

#[test]
fn the_original_line_is_kept_with_its_route_and_style_and_its_name_label_removed() {
    let (mut s, m) = model();
    let d = drawn(&mut s, &m);
    remove(&mut s, &[&m.import, &m.merge]);
    let out = preview(&mut s, &m.dependency, json!({ "target_kind": "package_import", "visibility": "public" }));
    let lines = &out["appearances"];
    let both = &lines[0];
    assert_eq!((both["diagram"].as_str(), both["path"].as_str()), (Some(d.both.as_str()), Some("Model::Billing")));
    let kept = &both["kept"];
    assert_eq!((kept["id"].as_str(), kept["element"].as_str()), (Some(d.line.as_str()), Some(m.dependency.as_str())));
    assert_eq!(kept["points"], json!([{ "x": 200.0, "y": 150.0 }, { "x": 300.0, "y": 150.0 }]));
    assert_eq!((kept["style"]["stroke"].as_str(), kept["labels"].clone()), (Some("#cc0000"), json!([])));
    let removed = json!([{ "id": d.label, "kind": "name", "at": "middle", "dx": 4.0, "dy": 12.0, "text": "Pricing lookup" }]);
    assert_eq!(both["removed_labels"], removed);
    assert_eq!((both["redirected_links"].clone(), both["removed_links"].clone()), (json!([]), json!([])), "no survivor, no link moved");
    let line_of = |a: &Json| a["kept"]["id"].clone();
    assert_eq!(
        per_diagram(lines),
        [
            ("Billing view".into(), json!(d.line), Json::Null, json!([]), 1, 1),
            ("Sales overview".into(), line_of(&lines[1]), Json::Null, json!([]), 1, 1),
        ]
    );
    assert_eq!(lines[1]["diagram"].as_str(), Some(d.original_only.as_str()));
    assert_eq!(lines[1]["removed_labels"], json!([]), "no label on that line");
    assert_eq!(out["references"], json!([]), "a line is no reference; the lines are the appearances");

    let (mut s, m) = model();
    let d = drawn(&mut s, &m);
    remove(&mut s, &[&m.dependency]);
    let out = preview(&mut s, &m.import, json!({ "target_kind": "dependency" }));
    let rows = per_diagram(&out["appearances"]);
    assert_eq!(
        rows,
        [
            ("Billing view".into(), json!(d.beside), Json::Null, json!([]), 1, 1),
            ("Shared overview".into(), json!(d.alone), Json::Null, json!([]), 1, 1)
        ]
    );
    assert_eq!(out["appearances"][0]["removed_labels"], json!([]));
    assert_eq!(preview(&mut s, &m.merge, json!({ "target_kind": "dependency" }))["appearances"], json!([]), "a merge drawn nowhere");
}

#[test]
fn a_label_the_new_kind_has_is_kept_and_an_unknown_one_refused() {
    let (mut s, m) = model();
    let d = drawn(&mut s, &m);
    let mut st = read_back(&s);
    let labelled = |st: &mut Store, line: &str, slot: &str| {
        let l = st.create(LABEL).unwrap();
        st.set(l, label::KIND, Value::str(slot)).unwrap();
        st.push(obj(st, line), edge::LABEL, Value::Ref(l)).unwrap();
        st.uuid(l).unwrap().to_string()
    };
    let name = labelled(&mut st, &d.alone, "name");
    labelled(&mut st, &d.line, "colour");
    let mut s = over(st);
    let out = preview(&mut s, &m.import, json!({ "target_kind": "dependency" }));
    let shared = out["appearances"].as_array().unwrap().iter().find(|a| a["name"] == "Shared overview").unwrap();
    assert_eq!((shared["name"].as_str(), shared["removed_labels"].clone()), (Some("Shared overview"), json!([])));
    assert_eq!(shared["kept"]["labels"][0]["id"].as_str(), Some(name.as_str()));
    let (key, reason, message) = refused(&mut s, &m.dependency, json!({ "target_kind": "package_merge" }));
    assert_eq!(
        (key.as_deref(), reason),
        (Some("relationship"), Some(Reason::InvalidLabelSlot { slot: "colour".into(), diagram: "Billing view".into() }))
    );
    assert_eq!(message, format!("the line {} has a label of the unknown text slot \"colour\"; remove it first", d.line));
}

#[test]
fn a_relationship_shown_twice_in_a_diagram_is_refused_naming_the_lines() {
    let (mut s, m) = model();
    let d = drawn(&mut s, &m);
    let mut st = read_back(&s);
    let line = obj(&st, &d.line);
    let twice = st.create(EDGE).unwrap();
    for prop in [edge::ELEMENT, edge::SOURCE, edge::TARGET] {
        let v = st.get(line, prop).unwrap();
        st.set(twice, prop, v).unwrap();
    }
    st.push(obj(&st, &d.both), diagram::EDGE, Value::Ref(twice)).unwrap();
    let mut edges = [d.line.clone(), st.uuid(twice).unwrap().to_string()];
    edges.sort();
    st.set(obj(&st, &d.original_only), diagram::KIND, Value::str("retired.kind")).unwrap();
    let mut s = over(st);
    let (key, reason, message) = refused(&mut s, &m.dependency, json!({ "target_kind": "package_merge" }));
    let want = Reason::DuplicateAppearanceIntegrity { diagram: "Billing view".into(), edges: edges.iter().map(|e| e.as_str().into()).collect() };
    assert_eq!((key.as_deref(), reason), (Some("relationship"), Some(want)));
    assert_eq!(message, format!("the diagram {} shows the relationship as 2 lines, {}; remove the extra ones first", d.both, edges.join(", ")));
    let mut st = read_back(&s);
    let twice = obj(&st, &edges.iter().find(|e| **e != d.line).unwrap().clone());
    st.destroy(twice).unwrap();
    let mut s = over(st);
    let (key, reason, _) = refused(&mut s, &m.dependency, json!({ "target_kind": "package_merge" }));
    assert_eq!((key.as_deref(), reason), (Some("target_kind"), Some(Reason::NotShown { name: "Pricing lookup".into() })));
}

#[test]
fn a_survivor_s_line_beside_the_original_is_removed_and_its_note_links_moved() {
    let (mut s, m) = model();
    let d = drawn(&mut s, &m);
    let note = |s: &mut S, text: &str| run(s, "diagram.note", json!({ "diagram": d.both, "text": text, "x": 0, "y": 300 }));
    let (twice, once) = (note(&mut s, "Checked twice"), note(&mut s, "Checked once"));
    let link = |s: &mut S, note: &str, target: &str| run(s, "diagram.link-note", json!({ "diagram": d.both, "note": note, "target": target }));
    link(&mut s, &twice, &d.line);
    let duplicate = link(&mut s, &twice, &d.beside);
    let moved = link(&mut s, &once, &d.beside);
    let back = run(&mut s, "diagram.note", json!({ "diagram": d.both, "text": "Linked back", "x": 0, "y": 400 }));
    let mut st = read_back(&s);
    let reversed = st.create(EDGE).unwrap();
    st.set(reversed, edge::SOURCE, Value::Ref(obj(&st, &d.beside))).unwrap();
    st.set(reversed, edge::TARGET, Value::Ref(obj(&st, &back))).unwrap();
    st.push(obj(&st, &d.both), diagram::EDGE, Value::Ref(reversed)).unwrap();
    let reversed = st.uuid(reversed).unwrap().to_string();
    let s = over(st);
    let changes = convert::appearance(s.doc(), s.view(), obj(s.doc(), &m.dependency), PACKAGE_IMPORT, Some(obj(s.doc(), &m.import))).unwrap();
    let out = convert::appearances_json(s.doc(), obj(s.doc(), &m.dependency), &changes).unwrap();
    assert_eq!(
        per_diagram(&out),
        [
            ("Billing view".into(), json!(d.line), json!(d.beside), json!([d.beside]), 2, 1),
            ("Sales overview".into(), out[1]["kept"]["id"].clone(), Json::Null, json!([]), 1, 1),
            ("Shared overview".into(), Json::Null, json!(d.alone), json!([]), 1, 1),
        ]
    );
    let by_link = |links: Vec<Json>| {
        let mut links = links;
        links.sort_by_key(|l| l["link"].as_str().unwrap().to_string());
        links
    };
    let want = by_link(vec![json!({ "link": moved, "note": once }), json!({ "link": reversed, "note": back })]);
    assert_eq!(by_link(out[0]["redirected_links"].as_array().unwrap().clone()), want);
    assert_eq!(out[0]["removed_links"], json!([{ "link": duplicate, "note": twice }]));
    assert_eq!(
        (out[2]["diagram"].as_str(), out[2]["removed_labels"].clone()),
        (Some(d.survivor_only.as_str()), json!([])),
        "the survivor's diagram as it is"
    );
    assert_eq!(out[0]["removed_labels"][0]["id"].as_str(), Some(d.label.as_str()), "the kept line's labels against the new kind");
}

#[test]
fn the_digest_changes_when_a_line_changes() {
    let (mut s, m) = model();
    let d = drawn(&mut s, &m);
    let to_merge = |s: &mut S| preview(s, &m.dependency, json!({ "target_kind": "package_merge" }))["token"]["digest"].clone();
    let first = to_merge(&mut s);
    run(&mut s, "diagram.route", json!({ "edge": d.line, "points": [{ "x": 210, "y": 150 }] }));
    assert_ne!(to_merge(&mut s), first, "another route");
}

fn comment_on(st: &mut Store, owner: Obj, annotated: &[Obj], body: &str) -> String {
    let c = st.create(COMMENT).unwrap();
    st.set(c, comment::BODY, Value::str(body)).unwrap();
    st.push(owner, element::OWNED_COMMENT, Value::Ref(c)).unwrap();
    for a in annotated {
        st.push(c, comment::ANNOTATED_ELEMENT, Value::Ref(*a)).unwrap();
    }
    st.uuid(c).unwrap().to_string()
}

fn redirected(refs: &Json) -> Vec<(String, String, bool)> {
    let one = |r: &Json| (r["referrer"].as_str().unwrap().into(), r["field"].as_str().unwrap().into(), r["joins_survivor"].as_bool().unwrap());
    refs.as_array().unwrap().iter().map(one).collect()
}

#[test]
fn comments_keep_their_identity_and_references_are_redirected() {
    let (mut s, m) = model();
    run(&mut s, "element.describe", json!({ "element": m.dependency, "text": "Looked up nightly" }));
    let to_import = json!({ "target_kind": "package_import", "visibility": "public" });
    let before = preview(&mut s, &m.dependency, to_import.clone());
    let p = json!({ "context": m.sales, "expression": "prices current", "constrained": [m.dependency] });
    let constraint = run(&mut s, "uml.constraint.add", p);
    let mut st = read_back(&s);
    let d = obj(&st, &m.dependency);
    let description = st.list(d, element::OWNED_COMMENT).unwrap()[0].as_ref().unwrap();
    let description = st.uuid(description).unwrap().to_string();
    let sales = obj(&st, &m.sales);
    let note = comment_on(&mut st, sales, &[d], "See the price list");
    let mut s = over(st);
    let out = preview(&mut s, &m.dependency, to_import);
    assert_eq!(out["comments"], json!([{ "comment": description, "body": "Looked up nightly", "from": "original" }]));
    let mut want = vec![
        (description.clone(), "annotatedElement".to_string(), false),
        (constraint, "constrainedElement".into(), false),
        (note, "annotatedElement".into(), false),
    ];
    want.sort();
    assert_eq!(redirected(&out["references"]), want);
    assert_eq!(out["applications"], json!([]));
    assert_ne!(out["token"]["digest"], before["token"]["digest"], "a reference moved, another digest");
    let out = preview(&mut s, &m.private, json!({ "target_kind": "dependency" }));
    assert_eq!((out["comments"].clone(), out["references"].clone()), (json!([]), json!([])));
}

#[test]
fn a_typed_reference_the_new_kind_cannot_fill_is_refused_naming_the_referrer_and_field() {
    let (s, m) = model();
    let mut st = read_back(&s);
    let (shared, d) = (obj(&st, &m.shared), obj(&st, &m.dependency));
    let trail = st.create(DEPENDENCY).unwrap();
    st.set(trail, named_element::NAME, Value::str("Audit trail")).unwrap();
    st.push(shared, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(trail)).unwrap();
    st.push(trail, archforge_uml::dependency::CLIENT, Value::Ref(shared)).unwrap();
    st.push(trail, archforge_uml::dependency::SUPPLIER, Value::Ref(d)).unwrap();
    let mut s = over(st);
    for (target, metaclass) in [("package_import", "PackageImport"), ("package_merge", "PackageMerge")] {
        let (key, reason, message) = refused(&mut s, &m.dependency, to(target));
        let want = Reason::UnsupportedReferenceMapping { referrer: "Audit trail".into(), field: "supplier".into() };
        assert_eq!((key.as_deref(), reason), (Some("target_kind"), Some(want)), "{target}");
        let said = format!("the Dependency Audit trail refers to the relationship as its supplier, which a {metaclass} cannot be; change that first");
        assert_eq!(message, said);
    }
}

fn stereotyped(customer: &str) -> (Store, Model, [String; 3]) {
    let (mut s, m) = model();
    let audit = run(&mut s, "uml.profile.add", json!({ "name": "Audit" }));
    let tracked = run(&mut s, "uml.stereotype.add", json!({ "profile": audit, "name": "Tracked", "extends": ["Class"] }));
    run(&mut s, "uml.attribute.add", json!({ "class": tracked, "name": "level", "type": "String" }));
    let legacy = run(&mut s, "uml.stereotype.add", json!({ "profile": audit, "name": "Legacy", "extends": ["Interface"] }));
    run(&mut s, "uml.profile.apply", json!({ "package": m.sales, "profile": audit }));
    let mut applied = Vec::new();
    for (kind, name, stereotype, level) in [
        ("uml.class.add", "Order", &tracked, Some("high")),
        ("uml.class.add", "Customer", &tracked, Some(customer)),
        ("uml.interface.add", "Port", &legacy, None),
    ] {
        let e = run(&mut s, kind, json!({ "package": m.sales, "name": name }));
        applied.push(run(&mut s, "uml.stereotype.apply", json!({ "element": e, "stereotype": stereotype })));
        if let Some(level) = level {
            run(&mut s, "uml.stereotype.set-value", json!({ "element": e, "stereotype": stereotype, "property": "level", "values": [level] }));
        }
    }
    let mut st = read_back(&s);
    for (from, to) in [("Class", "DirectedRelationship"), ("Interface", "Dependency")] {
        let metaclass = archforge_uml::profiles::metaclass(&st, from).unwrap();
        st.set(metaclass, named_element::NAME, Value::str(to)).unwrap();
    }
    let applied: [String; 3] = applied.try_into().unwrap();
    move_application(&mut st, &applied[0], &m.dependency);
    (st, m, applied)
}

fn move_application(st: &mut Store, application: &str, onto: &str) {
    let link = st.referrers(obj(st, application)).into_iter().find(|(_, p)| *p == archforge_core::link::SOURCE).unwrap().0;
    st.set(link, archforge_core::link::TARGET, Value::Ref(obj(st, onto))).unwrap();
}

#[test]
fn a_stereotype_is_kept_where_it_extends_the_new_kind_and_refused_where_not() {
    let (st, m, [order, _, port]) = stereotyped("low");
    let tracked = archforge_uml::applications::stereotype_of(&st, obj(&st, &order)).unwrap();
    let tracked = st.uuid(tracked).unwrap().to_string();
    let mut s = over(st);
    let out = preview(&mut s, &m.dependency, to("package_import"));
    assert_eq!(out["applications"], json!([{ "application": order, "stereotype": tracked, "name": "Tracked", "joins": null }]));
    assert_eq!(out["references"], json!([]), "an application's link is no reference; the applications list it");
    let mut st = read_back(&s);
    move_application(&mut st, &port, &m.dependency);
    let mut s = over(st);
    let (key, reason, message) = refused(&mut s, &m.dependency, to("package_import"));
    let want = Reason::InapplicableStereotype { stereotype: "Legacy".into(), metaclass: "PackageImport".into() };
    assert_eq!((key.as_deref(), reason), (Some("target_kind"), Some(want)));
    assert_eq!(
        message,
        "the stereotype Legacy applied to the relationship extends no metaclass a PackageImport is; remove it from the relationship first"
    );
}

#[test]
fn a_survivor_s_comments_come_first_and_its_stereotypes_must_agree() {
    let (mut st, m, [order, customer, _]) = stereotyped("high");
    move_application(&mut st, &customer, &m.import);
    let (d, i) = (obj(&st, &m.dependency), obj(&st, &m.import));
    let first = comment_on(&mut st, i, &[i], "Kept");
    let second = comment_on(&mut st, i, &[], "Also kept");
    let moved = comment_on(&mut st, d, &[d], "Moved");
    let sales = obj(&st, &m.sales);
    let both = comment_on(&mut st, sales, &[i, d], "On both");
    let changes = convert::references(&st, d, PACKAGE_IMPORT, Some(i)).unwrap();
    let [comments, references, applications] = convert::references_json(&st, &changes).unwrap();
    let from: Vec<(&str, &str)> =
        comments.as_array().unwrap().iter().map(|c| (c["comment"].as_str().unwrap(), c["from"].as_str().unwrap())).collect();
    assert_eq!(from, [(first.as_str(), "survivor"), (second.as_str(), "survivor"), (moved.as_str(), "original")]);
    let mut want = vec![(moved, "annotatedElement".to_string(), false), (both, "annotatedElement".into(), true)];
    want.sort();
    assert_eq!(redirected(&references), want);
    assert_eq!((applications[0]["application"].as_str(), applications[0]["joins"].as_str()), (Some(order.as_str()), Some(customer.as_str())));

    let (mut st, m, [_, customer, _]) = stereotyped("low");
    move_application(&mut st, &customer, &m.import);
    let got = convert::references(&st, obj(&st, &m.dependency), PACKAGE_IMPORT, Some(obj(&st, &m.import))).unwrap_err();
    assert_eq!(
        (got.key.as_deref(), got.reason),
        (Some("survivor"), Some(Reason::ConflictingStereotype { stereotype: "Tracked".into(), property: "level".into() }))
    );
    assert_eq!(got.message, "the stereotype Tracked is applied to the survivor too, with other values of level; make them agree first");
}

#[test]
fn no_match_makes_a_new_relationship_and_one_match_is_offered_as_survivor() {
    let (mut s, m) = model();
    let out = preview(&mut s, &m.private, to("dependency"));
    let new = json!({ "owner": m.billing, "name": "", "name_expression": null, "visibility": "public" });
    assert_eq!((out["candidates"].clone(), out["survivor"].clone(), out["existing"].clone()), (json!([]), Json::Null, Json::Null));
    assert_eq!((out["requested"].clone(), out["final"].clone(), out["changes"].clone()), (new.clone(), new, json!([])));
    let out = preview(&mut s, &m.import, to("dependency"));
    let candidate = json!({ "id": m.dependency, "name": "Pricing lookup", "detail": {}, "client": m.sales, "supplier": m.shared });
    assert_eq!(out["candidates"], json!([candidate]));
    let mut offered = candidate;
    offered["action"] = json!("Reuse existing and remove original");
    assert_eq!(out["survivor"], offered);
    let existing = json!({ "owner": m.sales, "name": "Pricing lookup", "name_expression": null, "visibility": "public" });
    assert_eq!((out["existing"].clone(), out["final"].clone(), out["changes"].clone()), (existing.clone(), existing, json!([])));
    assert_eq!(out["requested"]["name"], "", "a new one's name, requested only");
    let chosen = preview(&mut s, &m.import, json!({ "target_kind": "dependency", "survivor": m.dependency }));
    assert_eq!(unnumbered(chosen), unnumbered(out), "the only one, chosen or not");
}

#[test]
fn several_matches_need_a_survivor_chosen_among_them() {
    let (s, m) = model();
    let mut st = read_back(&s);
    let (sales, shared) = (obj(&st, &m.sales), obj(&st, &m.shared));
    let second = st.create(DEPENDENCY).unwrap();
    st.push(sales, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(second)).unwrap();
    st.push(second, dependency::CLIENT, Value::Ref(sales)).unwrap();
    st.push(second, dependency::SUPPLIER, Value::Ref(shared)).unwrap();
    let second = st.uuid(second).unwrap().to_string();
    let mut s = over(st);
    let candidates = || -> Box<[Box<str>]> { Box::new([m.dependency.as_str().into(), second.as_str().into()]) };
    let (key, reason, message) = refused(&mut s, &m.import, to("dependency"));
    assert_eq!((key.as_deref(), reason), (Some("survivor"), Some(Reason::SurvivorNeeded { candidates: candidates() })));
    assert_eq!(message, format!("{}, {second} join Sales to Shared as a dependency already; choose one of them as survivor", m.dependency));
    let chosen = |s: &mut S, survivor: &str| preview(s, &m.import, json!({ "target_kind": "dependency", "survivor": survivor }));
    let (first, other) = (chosen(&mut s, &m.dependency), chosen(&mut s, &second));
    assert_eq!((first["survivor"]["id"].as_str(), other["survivor"]["id"].as_str()), (Some(m.dependency.as_str()), Some(second.as_str())));
    assert_eq!(other["candidates"].as_array().unwrap().len(), 2);
    assert_eq!((first["final"]["name"].as_str(), other["final"]["name"].as_str()), (Some("Pricing lookup"), Some("")), "each its own values");
    assert_ne!(first["token"]["digest"], other["token"]["digest"], "another survivor, another digest");
    let (key, reason, _) = refused(&mut s, &m.import, json!({ "target_kind": "dependency", "survivor": m.merge }));
    assert_eq!((key.as_deref(), reason), (Some("survivor"), Some(Reason::StaleChoice { candidates: candidates() })));
    let (key, reason, _) = refused(&mut s, &m.private, json!({ "target_kind": "dependency", "survivor": m.dependency }));
    assert_eq!((key.as_deref(), reason), (Some("survivor"), Some(Reason::StaleChoice { candidates: Box::new([]) })));
}

#[test]
fn an_existing_private_import_stays_private_unless_a_final_visibility_changes_it() {
    let (mut s, m) = model();
    let uses = run(&mut s, "uml.dependency.add", json!({ "client": m.billing, "supplier": m.shared }));
    let ask = |s: &mut S, more: Json| {
        let mut p = json!({ "target_kind": "package_import", "visibility": "public" });
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        preview(s, &uses, p)
    };
    let kept = ask(&mut s, json!({}));
    assert_eq!(kept["survivor"]["id"].as_str(), Some(m.private.as_str()));
    let private = json!({ "owner": m.billing, "visibility": "private" });
    assert_eq!((kept["existing"].clone(), kept["requested"]["visibility"].clone()), (private.clone(), json!("public")));
    assert_eq!((kept["final"].clone(), kept["changes"].clone()), (private, json!([])), "Private kept, no change");
    let public = ask(&mut s, json!({ "final_visibility": "public" }));
    assert_eq!(public["final"], json!({ "owner": m.billing, "visibility": "public" }));
    assert_eq!(public["changes"], json!([{ "field": "visibility", "existing": "private", "final": "public" }]));
    assert_ne!(public["token"]["digest"], kept["token"]["digest"], "a change to the import, another digest");
    let again = ask(&mut s, json!({ "final_visibility": "private" }));
    assert_eq!(unnumbered(again), unnumbered(kept), "Private again restores the preview");
    let unmatched = run(&mut s, "uml.dependency.add", json!({ "client": m.shared, "supplier": m.sales }));
    let p = json!({ "target_kind": "package_import", "visibility": "public", "final_visibility": "public" });
    let (key, reason, message) = refused(&mut s, &unmatched, p);
    assert_eq!((key.as_deref(), reason), (Some("final_visibility"), None));
    assert_eq!(message, "only an existing package import reused in the relationship's place takes a final visibility; leave it out");
    let (key, _, _) = refused(&mut s, &m.dependency, json!({ "target_kind": "package_merge", "final_visibility": "public" }));
    assert_eq!(key.as_deref(), Some("final_visibility"), "a merge reused takes none");
}

#[test]
fn the_survivor_offered_reaches_the_lines_the_comments_and_the_validation() {
    let (mut s, m) = model();
    let d = drawn(&mut s, &m);
    run(&mut s, "element.describe", json!({ "element": m.dependency, "text": "Looked up nightly" }));
    let out = preview(&mut s, &m.import, to("dependency"));
    assert_eq!(out["survivor"]["id"].as_str(), Some(m.dependency.as_str()));
    let rows = per_diagram(&out["appearances"]);
    assert_eq!(rows[0], ("Billing view".into(), json!(d.beside), json!(d.line), json!([d.line]), 2, 1));
    assert_eq!((rows[1].0.as_str(), &rows[1].1, rows[1].3.clone()), ("Sales overview", &Json::Null, json!([])), "the survivor's alone, as it is");
    assert_eq!(rows[2], ("Shared overview".into(), json!(d.alone), Json::Null, json!([]), 1, 1));
    assert_eq!((out["comments"][0]["body"].as_str(), out["comments"][0]["from"].as_str()), (Some("Looked up nightly"), Some("survivor")));
    let out = preview(&mut s, &m.dependency, json!({ "target_kind": "package_merge" }));
    let p = json!({ "receiving_package": m.sales, "merged_package": m.shared, "expected_revision": token(&s) });
    let again = s.execute("uml.package-merge.add", &p).unwrap().value;
    assert_eq!(again["outcome"], "selected", "{again}");
    assert_eq!(out["validation"], validation_of(&again), "as adding it again answers");
}

fn apply(s: &mut S, relationship: &str, more: Json) -> Json {
    let token = preview(s, relationship, more.clone())["token"].clone();
    let mut p = json!({ "relationship": relationship, "token": token });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    s.execute("uml.relationship.convert.apply", &p).unwrap_or_else(|e| panic!("{p}: {e}")).value
}

fn apply_refused(s: &mut S, relationship: &str, more: Json, token: Json) -> (Option<String>, Option<Reason>, String) {
    let before = state(s);
    let mut p = json!({ "relationship": relationship, "token": token });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let Err(EngineError::Failed { error, .. }) = s.execute("uml.relationship.convert.apply", &p) else { panic!("{p} is refused") };
    assert_eq!(state(s), before, "{p}: nothing changed, no undo step");
    (error.key, error.reason, error.message)
}

fn step(s: &mut S, cmd: &str) {
    s.execute(cmd, &json!({})).unwrap_or_else(|e| panic!("{cmd}: {e}"));
}

#[test]
fn each_of_the_six_directions_is_applied_as_a_new_relationship_with_a_fresh_id() {
    let import = |v: &str| json!({ "target_kind": "package_import", "visibility": v });
    let cases: [(fn(&Model) -> &String, Json, archforge_mof::ClassId); 6] = [
        (|m| &m.dependency, import("private"), PACKAGE_IMPORT),
        (|m| &m.dependency, to("package_merge"), archforge_uml::PACKAGE_MERGE),
        (|m| &m.import, to("dependency"), DEPENDENCY),
        (|m| &m.import, to("package_merge"), archforge_uml::PACKAGE_MERGE),
        (|m| &m.merge, to("dependency"), DEPENDENCY),
        (|m| &m.merge, import("public"), PACKAGE_IMPORT),
    ];
    for (keep, more, class) in cases {
        let (mut s, m) = lone(keep);
        let original = keep(&m).clone();
        let before = state(&s);
        let out = apply(&mut s, &original, more.clone());
        let new = out["id"].as_str().unwrap().to_string();
        assert_ne!(new, original, "{more}: a fresh id");
        assert_eq!((out["kind"].clone(), out["mapping"].clone()), (more["target_kind"].clone(), json!({ "old": original, "new": new })));
        let st = s.doc();
        let n = obj(st, &new);
        assert!(st.by_uuid(Uuid::parse(&original).unwrap()).is_none(), "{more}: the original retired");
        assert_eq!(st.class_of(n).unwrap(), class, "{more}");
        assert_eq!(archforge_uml::figures::ends(st, n), Some((obj(st, &m.sales), obj(st, &m.shared))), "{more}: the direction kept");
        assert_eq!(st.container(n).unwrap().map(|(o, _)| o), Some(obj(st, &m.sales)), "{more}: held by the end drawn from");
        match more["visibility"].as_str() {
            Some(v) => assert_eq!(archforge_uml::package_relationships::visibility_of(st, n).map(|v| v.literal()), Some(v)),
            None if class == DEPENDENCY => assert_eq!(st.get(n, named_element::NAME).unwrap(), Value::str(""), "unnamed"),
            None => {}
        }
        assert_eq!((s.view().selection.clone(), s.undo_label()), (vec![n], Some("Apply relationship conversion")), "{more}");
        step(&mut s, "edit.undo");
        assert_eq!(state(&s).0, before.0, "{more}: undone, the model as it was");
    }
}

#[test]
fn undo_restores_the_original_whole_and_redo_the_same_new_relationship() {
    let (st, m, [order, _, _]) = stereotyped("low");
    let mut s = over(st);
    let d = drawn(&mut s, &m);
    run(&mut s, "element.describe", json!({ "element": m.dependency, "text": "Looked up nightly" }));
    let constraint = run(&mut s, "uml.constraint.add", json!({ "context": m.sales, "expression": "prices current", "constrained": [m.dependency] }));
    let note = run(&mut s, "diagram.note", json!({ "diagram": d.both, "text": "Checked", "x": 0, "y": 300 }));
    let link = run(&mut s, "diagram.link-note", json!({ "diagram": d.both, "note": note, "target": d.line }));
    remove(&mut s, &[&m.import, &m.merge]);
    let mut st = read_back_at(&s, 9000);
    let (sales, dep) = (obj(&st, &m.sales), obj(&st, &m.dependency));
    let description = st.list(dep, element::OWNED_COMMENT).unwrap()[0].as_ref().unwrap();
    let model = archforge_uml::commands::model(&st).unwrap();
    let trace = archforge_core::link(&mut st, model, archforge_core::LinkKind::Trace, sales, dep, None).unwrap();
    let both = comment_on(&mut st, sales, &[dep, sales], "On both");
    let mut s = over(st);
    let before = state(&s);
    let out = apply(&mut s, &m.dependency, to("package_import"));
    let st = s.doc();
    let new = obj(st, out["id"].as_str().unwrap());
    let line = obj(st, &d.line);
    assert_eq!(st.get(line, edge::ELEMENT).unwrap(), Value::Ref(new), "the line kept, showing the import");
    let got = archforge_diagram::commands::edge_json(st, line);
    assert_eq!(
        (got["points"].clone(), got["style"]["stroke"].clone()),
        (json!([{ "x": 200.0, "y": 150.0 }, { "x": 300.0, "y": 150.0 }]), json!("#cc0000"))
    );
    assert_eq!(got["labels"], json!([]), "the name label removed");
    assert!(st.by_uuid(Uuid::parse(&d.label).unwrap()).is_none());
    let other = archforge_diagram::views_of(st, new).1;
    assert_eq!(other.len(), 2, "both lines show the import");
    assert_eq!(st.list(new, element::OWNED_COMMENT).unwrap(), [Value::Ref(description)], "the same comment");
    assert_eq!(st.list(obj(st, &constraint), archforge_uml::constraint::CONSTRAINED_ELEMENT).unwrap(), [Value::Ref(new)]);
    assert_eq!(st.get(trace, archforge_core::link::TARGET).unwrap(), Value::Ref(new), "a single-valued field redirected");
    let annotated = st.list(obj(st, &both), archforge_uml::comment::ANNOTATED_ELEMENT).unwrap();
    assert_eq!(annotated, [Value::Ref(new), Value::Ref(obj(st, &m.sales))], "redirected in its place");
    let applied: Vec<Obj> = archforge_uml::applications::applied_to(st, new).into_iter().map(|(_, i)| i).collect();
    assert_eq!(applied, [obj(st, &order)], "the stereotype carried with its values");
    assert!(st.is_alive(obj(st, &link)), "the note's link stays");
    assert_eq!(st.get(obj(st, &link), edge::TARGET).unwrap(), Value::Ref(line));
    let after = state(&s);
    step(&mut s, "edit.undo");
    assert_eq!(state(&s), before, "the original back by its identity, with its comments, links, labels and geometry");
    step(&mut s, "edit.redo");
    assert_eq!(state(&s), after, "the same import by the same id");
}

fn keeps_nothing(_: &Store, _: &archforge_mof::Delta) -> Result<(), archforge_engine::CommandError> {
    Err(archforge_engine::CommandError::new("nothing is kept"))
}

#[test]
fn a_conversion_the_commit_check_refuses_leaves_nothing() {
    let (mut s, m) = model();
    drawn(&mut s, &m);
    remove(&mut s, &[&m.import, &m.merge]);
    let mut specs = archforge_engine::cmd::edit::specs();
    specs.extend(archforge_uml::relations::specs());
    let checked = archforge_engine::Registry::with_commit_check(specs, keeps_nothing).unwrap();
    let mut s = Session::with_view(checked, read_back(&s), 1, Options::default(), ProjectView::new(ALONE));
    let token = preview(&mut s, &m.dependency, to("package_merge"))["token"].clone();
    let selected = s.view().selection.clone();
    let (key, reason, message) = apply_refused(&mut s, &m.dependency, to("package_merge"), token);
    assert_eq!((key, reason, message.as_str()), (None, None, "nothing is kept"));
    assert_eq!(s.view().selection, selected, "the selection as it was");
}

#[test]
fn a_stale_token_is_refused_as_review_required() {
    let (mut s, m) = lone(|m| &m.dependency);
    let more = to("package_import");
    let token = preview(&mut s, &m.dependency, more.clone())["token"].clone();
    run(&mut s, "uml.relationship.rename", json!({ "relationship": m.dependency, "name": "Rates" }));
    let said = "the preview this token was read with is not what converting the relationship does now: the model changed what it says, or the token is another session's; preview it again and review that";
    let review = (Some("token".to_string()), Some(Reason::ReviewRequired), said.to_string());
    assert_eq!(apply_refused(&mut s, &m.dependency, more.clone(), token), review, "renamed since");
    let mut token = preview(&mut s, &m.dependency, more.clone())["token"].clone();
    token["history"] = json!(token["history"].as_u64().unwrap() + 1);
    assert_eq!(apply_refused(&mut s, &m.dependency, more.clone(), token.clone()), review, "another history");
    token["history"] = json!(s.token().history);
    run(&mut s, "uml.package.add", json!({ "name": "Elsewhere" }));
    let p = json!({ "relationship": m.dependency, "target_kind": "package_import", "visibility": "public", "token": token });
    assert!(s.execute("uml.relationship.convert.apply", &p).is_ok(), "an edit the preview does not list");
}

#[test]
fn a_survivor_keeps_its_own_values_unless_a_final_visibility_changes_them() {
    for (final_visibility, want) in [(None, "private"), (Some("public"), "public")] {
        let (mut s, m) = model();
        let uses = run(&mut s, "uml.dependency.add", json!({ "client": m.billing, "supplier": m.shared }));
        let before = state(&s);
        let mut more = json!({ "target_kind": "package_import", "visibility": "public" });
        if let Some(v) = final_visibility {
            more["final_visibility"] = json!(v);
        }
        let out = apply(&mut s, &uses, more);
        assert_eq!((out["id"].as_str(), out["mapping"].clone()), (Some(m.private.as_str()), json!({ "old": uses, "new": m.private })));
        let st = s.doc();
        let i = obj(st, &m.private);
        assert_eq!(archforge_uml::package_relationships::visibility_of(st, i).map(|v| v.literal()), Some(want), "{final_visibility:?}");
        assert_eq!(archforge_uml::figures::ends(st, i), Some((obj(st, &m.billing), obj(st, &m.shared))), "the same ends");
        assert_eq!(st.container(i).unwrap().map(|(o, _)| o), Some(obj(st, &m.billing)), "the same owner");
        assert!(st.by_uuid(Uuid::parse(&uses).unwrap()).is_none(), "the original retired");
        let imports = st.list(obj(st, &m.billing), archforge_uml::namespace::PACKAGE_IMPORT).unwrap();
        assert_eq!(imports, [Value::Ref(i)], "no import beside it");
        assert_eq!((s.view().selection.clone(), s.undo_label()), (vec![i], Some("Apply relationship conversion")));
        step(&mut s, "edit.undo");
        assert_eq!(state(&s).0, before.0, "{final_visibility:?}: both back as they were");
    }
}

#[test]
fn the_original_s_line_takes_the_survivor_s_place_only_where_both_are_drawn() {
    let (mut s, m) = model();
    let d = drawn(&mut s, &m);
    let note = |s: &mut S, text: &str| run(s, "diagram.note", json!({ "diagram": d.both, "text": text, "x": 0, "y": 300 }));
    let (twice, once) = (note(&mut s, "Checked twice"), note(&mut s, "Checked once"));
    let link = |s: &mut S, note: &str, target: &str| run(s, "diagram.link-note", json!({ "diagram": d.both, "note": note, "target": target }));
    let stays = link(&mut s, &twice, &d.line);
    let duplicate = link(&mut s, &twice, &d.beside);
    let moved = link(&mut s, &once, &d.beside);
    let back = run(&mut s, "diagram.note", json!({ "diagram": d.both, "text": "Linked back", "x": 0, "y": 400 }));
    let mut st = read_back(&s);
    let reversed = st.create(EDGE).unwrap();
    st.set(reversed, edge::SOURCE, Value::Ref(obj(&st, &d.beside))).unwrap();
    st.set(reversed, edge::TARGET, Value::Ref(obj(&st, &back))).unwrap();
    st.push(obj(&st, &d.both), diagram::EDGE, Value::Ref(reversed)).unwrap();
    let reversed = st.uuid(reversed).unwrap().to_string();
    let mut s = over(st);
    let alone = archforge_diagram::commands::edge_json(s.doc(), obj(s.doc(), &d.alone));
    let before = state(&s);
    let out = apply(&mut s, &m.dependency, to("package_import"));
    assert_eq!(out["mapping"], json!({ "old": m.dependency, "new": m.import }));
    let st = s.doc();
    let (import, line) = (obj(st, &m.import), obj(st, &d.line));
    assert_eq!(st.get(line, edge::ELEMENT).unwrap(), Value::Ref(import), "the original's line shows the survivor");
    let got = archforge_diagram::commands::edge_json(st, line);
    assert_eq!(
        (got["points"].clone(), got["style"]["stroke"].clone(), got["labels"].clone()),
        (json!([{ "x": 200.0, "y": 150.0 }, { "x": 300.0, "y": 150.0 }]), json!("#cc0000"), json!([]))
    );
    let gone = |id: &str| st.by_uuid(Uuid::parse(id).unwrap()).is_none_or(|o| !st.is_alive(o));
    assert!(gone(&d.beside) && gone(&duplicate) && gone(&d.label), "the survivor's line, the duplicate link and the name label removed");
    let end = |link: &str, prop| st.get(obj(st, link), prop).unwrap();
    let ends = [end(&moved, edge::TARGET), end(&stays, edge::TARGET), end(&reversed, edge::SOURCE)];
    assert_eq!(ends, [Value::Ref(line), Value::Ref(line), Value::Ref(line)], "moved onto the kept line, either way round");
    let mut lines: Vec<Option<Obj>> = archforge_diagram::views_of(st, import).1.into_iter().map(|e| archforge_diagram::diagram_of(st, e)).collect();
    lines.sort();
    let mut want = vec![Some(obj(st, &d.both)), Some(obj(st, &d.original_only)), Some(obj(st, &d.survivor_only))];
    want.sort();
    assert_eq!(lines, want, "one line per diagram");
    assert_eq!(archforge_diagram::commands::edge_json(st, obj(st, &d.alone)), alone, "the survivor's diagram as it was");
    let after = state(&s);
    step(&mut s, "edit.undo");
    assert_eq!(state(&s), before, "both relationships, every line, label, link and route back");
    step(&mut s, "edit.redo");
    assert_eq!(state(&s), after, "the same result");
}

#[test]
fn comments_references_and_stereotypes_join_the_survivor_as_previewed() {
    let (mut st, m, [order, customer, _]) = stereotyped("high");
    move_application(&mut st, &customer, &m.import);
    let (d, i) = (obj(&st, &m.dependency), obj(&st, &m.import));
    let kept = comment_on(&mut st, i, &[i], "Kept");
    let moved = comment_on(&mut st, d, &[d], "Moved");
    let sales = obj(&st, &m.sales);
    let both = comment_on(&mut st, sales, &[i, d], "On both");
    let mut s = over(st);
    let constraint = run(&mut s, "uml.constraint.add", json!({ "context": m.sales, "expression": "prices current", "constrained": [m.dependency] }));
    let before = state(&s);
    let out = preview(&mut s, &m.dependency, to("package_import"));
    assert_eq!(out["applications"][0]["joins"].as_str(), Some(customer.as_str()), "previewed as joining");
    apply(&mut s, &m.dependency, to("package_import"));
    let st = s.doc();
    let i = obj(st, &m.import);
    assert_eq!(st.list(i, element::OWNED_COMMENT).unwrap(), [Value::Ref(obj(st, &kept)), Value::Ref(obj(st, &moved))], "the survivor's first");
    assert_eq!(st.list(obj(st, &moved), comment::ANNOTATED_ELEMENT).unwrap(), [Value::Ref(i)]);
    assert_eq!(st.list(obj(st, &both), comment::ANNOTATED_ELEMENT).unwrap(), [Value::Ref(i)], "joined, not doubled");
    assert_eq!(st.list(obj(st, &constraint), archforge_uml::constraint::CONSTRAINED_ELEMENT).unwrap(), [Value::Ref(i)]);
    let applied: Vec<Obj> = archforge_uml::applications::applied_to(st, i).into_iter().map(|(_, a)| a).collect();
    assert_eq!(applied, [obj(st, &customer)], "the survivor's application alone");
    assert!(st.by_uuid(Uuid::parse(&order).unwrap()).is_none_or(|o| !st.is_alive(o)), "the joining application gone");
    let after = state(&s);
    step(&mut s, "edit.undo");
    assert_eq!(state(&s), before, "both back with their comments, references and stereotypes");
    step(&mut s, "edit.redo");
    assert_eq!(state(&s), after, "the same result");
}

#[test]
fn a_survivor_removed_reconnected_or_changed_during_review_is_refused() {
    let changes: [fn(&mut S, &Model); 3] = [
        |s, m| remove(s, &[&m.import]),
        |s, m| {
            let p = json!({ "relationship": m.import, "imported_package": m.billing, "expected_revision": token(s) });
            run(s, "uml.package-import.set", p);
        },
        |s, m| {
            run(s, "uml.package-import.set", json!({ "relationship": m.import, "visibility": "private", "expected_revision": token(s) }));
        },
    ];
    for (n, change) in changes.into_iter().enumerate() {
        let (mut s, m) = model();
        let more = to("package_import");
        let token = preview(&mut s, &m.dependency, more.clone())["token"].clone();
        change(&mut s, &m);
        let (key, reason, _) = apply_refused(&mut s, &m.dependency, more, token);
        assert_eq!((key.as_deref(), reason), (Some("token"), Some(Reason::ReviewRequired)), "change {n}");
    }
    let (mut s, m) = model();
    let more = json!({ "target_kind": "package_import", "visibility": "public", "final_visibility": "private" });
    let token = preview(&mut s, &m.dependency, more.clone())["token"].clone();
    remove(&mut s, &[&m.import]);
    let (key, reason, _) = apply_refused(&mut s, &m.dependency, more.clone(), token);
    assert_eq!((key.as_deref(), reason), (Some("token"), Some(Reason::ReviewRequired)), "a final visibility left without its survivor");
    let (key, reason, _) = refused(&mut s, &m.dependency, more);
    assert_eq!((key.as_deref(), reason), (Some("final_visibility"), None), "the preview read again");
    let (mut s, m) = model();
    let more = json!({ "target_kind": "package_import", "visibility": "public", "survivor": m.import });
    let token = preview(&mut s, &m.dependency, more.clone())["token"].clone();
    remove(&mut s, &[&m.import]);
    let (key, reason, _) = apply_refused(&mut s, &m.dependency, more, token);
    assert_eq!((key.as_deref(), reason), (Some("survivor"), Some(Reason::StaleChoice { candidates: Box::new([]) })));
}

#[test]
fn a_token_spent_reusing_a_survivor_is_refused_on_replay() {
    let (mut s, m) = model();
    let more = to("package_import");
    let token = preview(&mut s, &m.dependency, more.clone())["token"].clone();
    let p = json!({ "relationship": m.dependency, "target_kind": "package_import", "visibility": "public", "token": token });
    s.execute("uml.relationship.convert.apply", &p).unwrap();
    let spent = Reason::PreviewSpent { old: m.dependency.as_str().into(), new: m.import.as_str().into() };
    let (key, reason, _) = apply_refused(&mut s, &m.dependency, more.clone(), token.clone());
    assert_eq!((key.as_deref(), reason), (Some("token"), Some(spent.clone())));
    step(&mut s, "edit.undo");
    let (key, reason, _) = apply_refused(&mut s, &m.dependency, more, token);
    assert_eq!((key.as_deref(), reason), (Some("token"), Some(spent)), "after Undo too");
}

fn replayed(s: &mut S, relationship: &str, token: &Json) -> (Option<String>, Option<Reason>) {
    let (key, reason, _) = apply_refused(s, relationship, to("package_merge"), token.clone());
    (key, reason)
}

#[test]
fn a_retry_after_success_is_refused_with_the_earlier_result() {
    let (s, m) = lone(|m| &m.dependency);
    let mut s = over(read_back(&s));
    let token = preview(&mut s, &m.dependency, to("package_merge"))["token"].clone();
    let p = json!({ "relationship": m.dependency, "target_kind": "package_merge", "token": token });
    let first = s.execute("uml.relationship.convert.apply", &p).unwrap().value;
    let new = first["mapping"]["new"].as_str().unwrap();
    let (key, reason, message) = apply_refused(&mut s, &m.dependency, to("package_merge"), token.clone());
    let spent = Reason::PreviewSpent { old: m.dependency.as_str().into(), new: new.into() };
    assert_eq!((key.as_deref(), reason), (Some("token"), Some(spent.clone())), "the earlier identity");
    assert!(message.contains(&format!("{} becoming {new}", m.dependency)), "{message}");
    step(&mut s, "edit.undo");
    assert!(!s.can_undo(), "the apply's one step only");
    assert_eq!(replayed(&mut s, &m.dependency, &token), (Some("token".into()), Some(spent)), "after Undo too");
    let again = apply(&mut s, &m.dependency, to("package_merge"));
    assert_ne!(again["id"], first["id"], "a new preview applies");
}

#[test]
fn the_65th_token_applied_forgets_the_first() {
    let (mut s, m) = lone(|m| &m.dependency);
    let mut current = m.dependency.clone();
    let mut tokens = Vec::new();
    for i in 0..65 {
        let more = to(if i % 2 == 0 { "package_merge" } else { "dependency" });
        let token = preview(&mut s, &current, more.clone())["token"].clone();
        let mut p = json!({ "relationship": current, "token": token });
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let out = s.execute("uml.relationship.convert.apply", &p).unwrap().value;
        tokens.push((current, token));
        current = out["id"].as_str().unwrap().to_string();
        if i == 63 {
            assert_eq!(replayed(&mut s, &tokens[0].0, &tokens[0].1).1.map(|r| matches!(r, Reason::PreviewSpent { .. })), Some(true), "64 kept");
        }
    }
    let (second, first) = (replayed(&mut s, &tokens[1].0, &tokens[1].1), replayed(&mut s, &tokens[0].0, &tokens[0].1));
    assert!(matches!(second.1, Some(Reason::PreviewSpent { .. })), "{second:?}");
    assert_eq!(first, (Some("token".into()), Some(Reason::PreviewUnverifiable)), "the first forgotten");
}

#[test]
fn a_project_opened_again_knows_no_token_spent() {
    let (mut s, m) = lone(|m| &m.dependency);
    let token = apply_token(&mut s, &m.dependency);
    step(&mut s, "edit.undo");
    assert!(matches!(replayed(&mut s, &m.dependency, &token).1, Some(Reason::PreviewSpent { .. })));
    let mut s = over(read_back(&s));
    assert_eq!(replayed(&mut s, &m.dependency, &token), (Some("token".into()), Some(Reason::ReviewRequired)), "unknown");
}

fn apply_token(s: &mut S, relationship: &str) -> Json {
    let token = preview(s, relationship, to("package_merge"))["token"].clone();
    let p = json!({ "relationship": relationship, "target_kind": "package_merge", "token": token });
    s.execute("uml.relationship.convert.apply", &p).unwrap();
    token
}

#[test]
fn a_token_without_a_preview_s_parts_is_refused_typed() {
    let (mut s, m) = lone(|m| &m.dependency);
    let token = preview(&mut s, &m.dependency, to("package_merge"))["token"].clone();
    for part in ["history", "preview", "digest"] {
        let mut lacking = token.clone();
        lacking.as_object_mut().unwrap().remove(part);
        assert_eq!(replayed(&mut s, &m.dependency, &lacking), (Some("token".into()), Some(Reason::PreviewTokenMissing)), "{part}");
    }
    assert_eq!(replayed(&mut s, &m.dependency, &json!({})), (Some("token".into()), Some(Reason::PreviewTokenMissing)));
    for p in [
        json!({ "relationship": m.dependency, "target_kind": "package_merge" }),
        json!({ "relationship": m.dependency, "target_kind": "package_merge", "token": null }),
    ] {
        let got = s.execute("uml.relationship.convert.apply", &p);
        assert!(matches!(&got, Err(EngineError::MissingKey { key }) if key == "token"), "{got:?}");
    }
}

fn unverifiable() -> (Option<String>, Option<Reason>) {
    (Some("token".into()), Some(Reason::PreviewUnverifiable))
}

#[test]
fn a_preview_number_not_given_for_that_preview_is_refused() {
    let (mut s, m) = lone(|m| &m.dependency);
    let token = apply_token(&mut s, &m.dependency);
    step(&mut s, "edit.undo");
    let mut edited = token.clone();
    edited["preview"] = json!(token["preview"].as_u64().unwrap() + 1000);
    assert_eq!(replayed(&mut s, &m.dependency, &edited), unverifiable(), "a number never given");
    let mut swapped = token.clone();
    swapped["preview"] = preview(&mut s, &m.dependency, to("package_import"))["token"]["preview"].clone();
    assert_eq!(replayed(&mut s, &m.dependency, &swapped), unverifiable(), "a number given for another preview");
}

#[test]
fn a_token_older_than_the_last_64_previews_is_refused() {
    let (mut s, m) = lone(|m| &m.dependency);
    let first = preview(&mut s, &m.dependency, to("package_merge"))["token"].clone();
    let second = preview(&mut s, &m.dependency, to("package_merge"))["token"].clone();
    for _ in 0..63 {
        preview(&mut s, &m.dependency, to("package_merge"));
    }
    assert_eq!(replayed(&mut s, &m.dependency, &first), unverifiable(), "64 later previews");
    let p = json!({ "relationship": m.dependency, "target_kind": "package_merge", "token": second });
    assert!(s.execute("uml.relationship.convert.apply", &p).is_ok(), "63 later previews");
}

#[test]
fn a_retry_after_its_token_is_forgotten_is_refused_not_applied() {
    let (mut s, m) = lone(|m| &m.dependency);
    let target = run(&mut s, "uml.package.add", json!({ "name": "Target" }));
    let mut others = Vec::new();
    for i in 0..64 {
        let client = run(&mut s, "uml.package.add", json!({ "name": format!("P{i}") }));
        others.push(run(&mut s, "uml.dependency.add", json!({ "client": client, "supplier": target })));
    }
    let earlier: Vec<Json> = others[..63].iter().map(|d| preview(&mut s, d, to("package_import"))["token"].clone()).collect();
    let token = apply_token(&mut s, &m.dependency);
    step(&mut s, "edit.undo");
    for (d, t) in others.iter().zip(&earlier) {
        let p = json!({ "relationship": d, "target_kind": "package_import", "visibility": "public", "token": t });
        s.execute("uml.relationship.convert.apply", &p).unwrap_or_else(|e| panic!("{p}: {e}"));
    }
    apply(&mut s, &others[63], to("package_import"));
    let now = preview(&mut s, &m.dependency, to("package_merge"))["token"].clone();
    assert_eq!(now["digest"], token["digest"], "its preview says the same");
    assert_eq!(replayed(&mut s, &m.dependency, &token), unverifiable());
}

#[test]
fn a_spent_number_with_another_digest_is_not_answered_with_its_ids() {
    let (mut s, m) = lone(|m| &m.dependency);
    let token = apply_token(&mut s, &m.dependency);
    step(&mut s, "edit.undo");
    let mut other = preview(&mut s, &m.dependency, to("package_import"))["token"].clone();
    other["preview"] = token["preview"].clone();
    let (key, reason, _) = apply_refused(&mut s, &m.dependency, to("package_import"), other);
    assert_eq!((key, reason), unverifiable());
}

fn joining(st: &Store, class: ClassId, from: &str, to: &str) -> Vec<String> {
    let ends = Some((obj(st, from), obj(st, to)));
    let of = |o: &Obj| st.class_of(*o).ok() == Some(class) && archforge_uml::figures::ends(st, *o) == ends;
    let mut ids: Vec<String> = st.alive().filter(of).map(|o| st.uuid(o).unwrap().to_string()).collect();
    ids.sort();
    ids
}

fn beside(st: &mut Store, class: ClassId, m: &Model) -> String {
    let (sales, shared) = (obj(st, &m.sales), obj(st, &m.shared));
    let r = st.create(class).unwrap();
    if class == DEPENDENCY {
        st.push(sales, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(r)).unwrap();
        st.push(r, dependency::CLIENT, Value::Ref(sales)).unwrap();
        st.push(r, dependency::SUPPLIER, Value::Ref(shared)).unwrap();
    } else if class == PACKAGE_IMPORT {
        st.set(r, package_import::IMPORTED_PACKAGE, Value::Ref(shared)).unwrap();
        st.set(r, package_import::VISIBILITY, Value::Enum(archforge_uml::VisibilityKind::Public.index())).unwrap();
        st.push(sales, archforge_uml::namespace::PACKAGE_IMPORT, Value::Ref(r)).unwrap();
    } else {
        st.set(r, archforge_uml::package_merge::MERGED_PACKAGE, Value::Ref(shared)).unwrap();
        st.push(sales, archforge_uml::package::PACKAGE_MERGE, Value::Ref(r)).unwrap();
    }
    st.uuid(r).unwrap().to_string()
}

#[test]
fn each_direction_with_no_one_or_several_matches_is_undone_and_redone_exactly() {
    let import = |v: &str| json!({ "target_kind": "package_import", "visibility": v });
    let cases: [(fn(&Model) -> &String, fn(&Model) -> &String, Json, ClassId); 6] = [
        (|m| &m.dependency, |m| &m.import, import("private"), PACKAGE_IMPORT),
        (|m| &m.dependency, |m| &m.merge, to("package_merge"), PACKAGE_MERGE),
        (|m| &m.import, |m| &m.dependency, to("dependency"), DEPENDENCY),
        (|m| &m.import, |m| &m.merge, to("package_merge"), PACKAGE_MERGE),
        (|m| &m.merge, |m| &m.dependency, to("dependency"), DEPENDENCY),
        (|m| &m.merge, |m| &m.import, import("public"), PACKAGE_IMPORT),
    ];
    for (original, existing, more, class) in cases {
        for matches in 0..3 {
            let case = format!("{more} with {matches} matches");
            let (mut s, m) = if matches == 0 { lone(original) } else { model() };
            let (mut more, mut chosen) = (more.clone(), existing(&m).clone());
            if matches == 2 {
                let mut st = read_back(&s);
                chosen = beside(&mut st, class, &m);
                s = over(st);
                more["survivor"] = json!(chosen);
            }
            let there = joining(s.doc(), class, &m.sales, &m.shared);
            assert_eq!(there.len(), matches, "{case}");
            let before = state(&s);
            let out = apply(&mut s, original(&m), more);
            let new = out["id"].as_str().unwrap().to_string();
            let want = if matches == 0 { vec![new.clone()] } else { there };
            assert_eq!(joining(s.doc(), class, &m.sales, &m.shared), want, "{case}: nothing made beside");
            if matches > 0 {
                assert_eq!(new, chosen, "{case}: the survivor reused");
            }
            assert!(s.doc().by_uuid(Uuid::parse(original(&m)).unwrap()).is_none(), "{case}: the original retired");
            let after = state(&s);
            step(&mut s, "edit.undo");
            assert_eq!(state(&s), before, "{case}: undone exactly");
            step(&mut s, "edit.redo");
            assert_eq!(state(&s), after, "{case}: redone by the same ids");
        }
    }
}

#[test]
fn a_cancelled_review_leaves_the_history_and_the_saved_state_as_they_were() {
    let (mut s, m) = lone(|m| &m.dependency);
    run(&mut s, "uml.relationship.rename", json!({ "relationship": m.dependency, "name": "Rates" }));
    s.mark_saved().unwrap();
    step(&mut s, "edit.undo");
    let dirty = s.is_dirty();
    for more in [to("package_merge"), to("package_import"), json!({ "target_kind": "package_import", "visibility": "private" })] {
        preview(&mut s, &m.dependency, more);
    }
    assert_eq!((s.is_dirty(), s.can_undo(), s.can_redo()), (dirty, true, true), "saved state and history kept");
    step(&mut s, "edit.redo");
    assert_eq!(s.doc().get(obj(s.doc(), &m.dependency), named_element::NAME).unwrap(), Value::str("Rates"));
    assert!(!s.is_dirty(), "back at the saved state");
    apply(&mut s, &m.dependency, to("package_merge"));
}

#[test]
fn a_token_read_before_the_layout_changed_is_refused_as_review_required() {
    let changes: [fn(&mut S, &Drawn); 4] = [
        |s, d| drop(run(s, "diagram.route", json!({ "edge": d.line, "points": [{ "x": 250, "y": 100 }] }))),
        |s, d| drop(run(s, "diagram.style", json!({ "ids": [d.line], "stroke": "#0000cc" }))),
        |s, d| drop(run(s, "diagram.unlabel", json!({ "label": d.label }))),
        |s, d| drop(run(s, "diagram.disconnect", json!({ "edge": d.line }))),
    ];
    for (n, change) in changes.into_iter().enumerate() {
        let (mut s, m) = model();
        let d = drawn(&mut s, &m);
        remove(&mut s, &[&m.import, &m.merge]);
        let token = preview(&mut s, &m.dependency, to("package_merge"))["token"].clone();
        change(&mut s, &d);
        let (key, reason, _) = apply_refused(&mut s, &m.dependency, to("package_merge"), token);
        assert_eq!((key.as_deref(), reason), (Some("token"), Some(Reason::ReviewRequired)), "layout change {n}");
    }
}

fn damage(ctx: &mut archforge_engine::Ctx<'_, Store, ProjectView>, p: &archforge_engine::Params) -> Result<Json, archforge_engine::CommandError> {
    let st = &mut *ctx.doc;
    let at = |st: &Store, key: &str| p.get(key).and_then(Json::as_str).filter(|id| !id.is_empty()).map(|id| obj(st, id));
    if let Some(line) = at(st, "line") {
        let l = st.create(LABEL).unwrap();
        st.set(l, label::KIND, Value::str("colour")).unwrap();
        st.push(line, edge::LABEL, Value::Ref(l)).unwrap();
    }
    if let Some(r) = at(st, "relationship") {
        let owner = st.container(r).unwrap().unwrap().0;
        let trail = st.create(DEPENDENCY).unwrap();
        st.set(trail, named_element::NAME, Value::str("Audit trail")).unwrap();
        st.push(owner, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(trail)).unwrap();
        st.push(trail, dependency::CLIENT, Value::Ref(owner)).unwrap();
        st.push(trail, dependency::SUPPLIER, Value::Ref(r)).unwrap();
    }
    Ok(json!({}))
}

#[test]
fn a_label_or_reference_error_after_the_review_refuses_the_apply_as_the_preview_does() {
    let (mut s, m) = model();
    let d = drawn(&mut s, &m);
    remove(&mut s, &[&m.import, &m.merge]);
    let mut specs = archforge_engine::cmd::edit::specs();
    specs.extend(archforge_uml::relations::specs());
    let params = "line: string = \"\"; a line\nrelationship: string = \"\"; a relationship";
    specs.push(archforge_engine::cmd!("test.damage", "Damage", &[], None, params, archforge_engine::cmd::always, damage));
    let label = Reason::InvalidLabelSlot { slot: "colour".into(), diagram: "Billing view".into() };
    let reference = Reason::UnsupportedReferenceMapping { referrer: "Audit trail".into(), field: "supplier".into() };
    for (damaged, want) in
        [(json!({ "line": d.line }), ("relationship", label)), (json!({ "relationship": m.dependency }), ("target_kind", reference))]
    {
        let mut s = Session::with_view(
            archforge_engine::Registry::new(specs.clone()).unwrap(),
            read_back(&s),
            1,
            Options::default(),
            ProjectView::new(ALONE),
        );
        let token = preview(&mut s, &m.dependency, to("package_import"))["token"].clone();
        run(&mut s, "test.damage", damaged);
        let (key, reason, _) = apply_refused(&mut s, &m.dependency, to("package_import"), token);
        assert_eq!((key.as_deref(), reason), (Some(want.0), Some(want.1)));
    }
}

static ARMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn refuses_when_armed(st: &Store, delta: &archforge_mof::Delta) -> Result<(), archforge_engine::CommandError> {
    if ARMED.load(std::sync::atomic::Ordering::SeqCst) { keeps_nothing(st, delta) } else { Ok(()) }
}

#[test]
fn a_survivor_s_reuse_the_commit_check_refuses_leaves_the_project_and_the_token_as_they_were() {
    let (mut s, m) = model();
    drawn(&mut s, &m);
    run(&mut s, "element.describe", json!({ "element": m.dependency, "text": "Looked up nightly" }));
    run(&mut s, "uml.constraint.add", json!({ "context": m.sales, "expression": "prices current", "constrained": [m.dependency] }));
    let mut specs = archforge_engine::cmd::edit::specs();
    specs.extend(archforge_uml::relations::specs());
    let checked = archforge_engine::Registry::with_commit_check(specs, refuses_when_armed).unwrap();
    let mut s = Session::with_view(checked, read_back(&s), 1, Options::default(), ProjectView::new(ALONE));
    run(&mut s, "uml.relationship.rename", json!({ "relationship": m.dependency, "name": "Rates" }));
    step(&mut s, "edit.undo");
    let token = preview(&mut s, &m.dependency, to("package_import"))["token"].clone();
    let (selected, dirty) = (s.view().selection.clone(), s.is_dirty());
    ARMED.store(true, std::sync::atomic::Ordering::SeqCst);
    let refused = apply_refused(&mut s, &m.dependency, to("package_import"), token.clone());
    ARMED.store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(refused, (None, None, "nothing is kept".to_string()));
    assert_eq!((s.view().selection.clone(), s.is_dirty(), s.can_redo()), (selected, dirty, true), "the selection, saved state and redo kept");
    let p = json!({ "relationship": m.dependency, "target_kind": "package_import", "visibility": "public", "token": token });
    let out = s.execute("uml.relationship.convert.apply", &p).unwrap().value;
    assert_eq!(out["mapping"], json!({ "old": m.dependency, "new": m.import }), "the token was not spent");
}

#[test]
fn a_merge_with_findings_never_blocks_a_conversion_made_or_reusing_it() {
    let (mut s, [sales, shared, dependency]) = orders(json!({ "type": "" }));
    let p = json!({ "importing_package": sales, "imported_package": shared, "visibility": "public", "expected_revision": token(&s) });
    let import = run(&mut s, "uml.package-import.add", p);
    remove(&mut s, &[&dependency]);
    let previewed = preview(&mut s, &import, to("package_merge"))["validation"].clone();
    assert_eq!(previewed["status"], "notFullyVerified", "{previewed}");
    let applied = apply(&mut s, &import, to("package_merge"));
    let new = applied["id"].as_str().unwrap();
    assert_eq!(applied["validation"].to_string(), previewed.to_string().replace(UNMADE, new), "applied as previewed");

    let (mut s, [sales, shared, dependency]) = orders(json!({ "static": true }));
    let p = json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": token(&s) });
    let stored = run(&mut s, "uml.package-merge.add", p);
    let before = state(&s);
    let previewed = preview(&mut s, &dependency, to("package_merge"))["validation"].clone();
    let applied = apply(&mut s, &dependency, to("package_merge"));
    assert_eq!(applied["mapping"], json!({ "old": dependency, "new": stored }), "the stored merge reused");
    assert_eq!((&applied["validation"], &applied["validation"]["status"]), (&previewed, &json!("violations")), "as previewed");
    assert_eq!(applied["validation"]["findings"][0]["subjects"], json!([stored]), "the stored merge by its id");
    let after = state(&s);
    step(&mut s, "edit.undo");
    assert_eq!(state(&s), before, "undone exactly");
    step(&mut s, "edit.redo");
    assert_eq!(state(&s), after, "redone exactly");
}
