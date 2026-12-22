//! A relationship's conversion previewed through the engine (AR-708): each of the six directions
//! among a dependency, a package import and a package merge, with the ends' roles kept in their
//! direction, the final fields, the fields removed with their values and the losses in fixed
//! sentences; a classifier end refused for an import and a merge, an import's visibility needed and
//! never assumed, the same kind refused, the merge rules about the two packages refused;
//! a damaged document's relationship on one package refused; the token's parts; and nothing
//! changed by any preview, refused or not, with no undo step. And the lines (AR-709): the
//! original's kept with its route and style, a label the new kind has kept and one it has not
//! removed with its offset and text, an unknown one refused; a survivor's line beside it removed,
//! its note links moved or, for a note linked to both, removed, and a diagram of the survivor alone
//! left as it is; a relationship shown twice in a diagram refused, naming the lines; the digest
//! following the lines. And the model's references (AR-710): the comments kept by their identity,
//! a survivor's first; annotations and a constraint's constrained element redirected, and a
//! dependency's supplier refused for an import, naming the referrer and the field; a stereotype
//! kept where it extends the new kind, refused where it does not or where a survivor carries it
//! with other values; the digest following the references. And the survivor (AR-711): none, one
//! offered and several refused until one is chosen, each by its candidates; an existing private
//! import kept private against a public one requested, an explicit final public listed as a
//! change and private again restoring the preview; the survivor reaching the lines, the comments
//! and a merge's validation; the digest following the survivor chosen. And the conversion applied
//! (AR-712): each of the six directions made anew with a fresh id; Undo giving back the original
//! by its identity with its comments, references, stereotype, lines, label and route, and Redo the
//! same new relationship; the commit check's refusal leaving nothing; a stale token refused as
//! ReviewRequired. And a survivor reused (AR-714): its own values kept, or a final visibility
//! written to it and nothing else; the original's line taking the survivor's place only where both
//! are drawn, a diagram of the survivor alone unchanged; comments, references and stereotypes
//! joined as previewed; a survivor removed, reconnected or changed during review refused, never
//! another reused; exact Undo and Redo; and its token spent. And a token applied once
//! (AR-713): a retry refused as PreviewSpent with the earlier ids, no undo step added, also after
//! Undo, a new preview applying again; the 65th token applied forgetting the first; a project
//! opened again knowing none; a token without a preview's parts refused as PreviewTokenMissing; and
//! a preview number never given, given for another preview, older than the last 64 previews or
//! forgotten as applied, refused as PreviewUnverifiable and never applied, as is a spent number
//! with another digest, never answered with that number's ids. And a merge's other rules (AR-871):
//! a conversion into a merge previewed and applied with violations, not fully verified or none, as
//! adding the merge answers, the merge it makes named by the nil id until applied; a merge stored
//! in violation beside it stopping nothing; a check that reaches a limit refused. And conversions
//! end to end (AR-723): each direction with no, one and several matches undone and redone exactly;
//! a cancelled review leaving the history and the saved state; a token read before the layout
//! changed, or before a label or reference error came about, refused; a survivor's reuse the commit
//! check refuses leaving the project and the token as they were; and a merge with findings never
//! blocking a conversion that makes or reuses it.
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
    read_back_at(s, 5000)
}

/// [`read_back`] into a store whose new ids count up from `start`, for a model read back once already.
fn read_back_at(s: &S, start: u64) -> Store {
    let (tables, junctions) = tables();
    let rows = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(start);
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

/// The preview `out` without its token's number, which each preview has its own of, to compare
/// what two previews say.
fn unnumbered(mut out: Json) -> Json {
    out["token"].as_object_mut().unwrap().remove("preview");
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
    billing: String,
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
    (s, Model { sales, shared, billing, dependency, import, private, merge })
}

/// Removes the elements `ids` from the model.
fn remove(s: &mut S, ids: &[&String]) {
    run(s, "element.remove", json!({ "ids": ids }));
}

/// [`model`] with `keep` the only relationship from Sales to Shared, so that converting it finds no
/// existing one of the new kind to reuse.
fn lone(keep: fn(&Model) -> &String) -> (S, Model) {
    let (mut s, m) = model();
    let gone: Vec<&String> = [&m.dependency, &m.import, &m.merge].into_iter().filter(|r| *r != keep(&m)).collect();
    remove(&mut s, &gone);
    (s, m)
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

/// Each of the six directions, with no relationship of the new kind to reuse, keeps the direction,
/// the end drawn from owning the result, with its final fields, the fields removed with their values and the losses in fixed sentences: a
/// dependency's name and its own visibility, public as every new one is, are removed; an import's visibility, and with
/// it the availability of its members and, for a public one only, their passing on; a merge's
/// contribution, with no member deleted. A dependency and an import meet every rule checked, and
/// a merge of two empty packages breaks none and leaves none unresolved. Nothing changes.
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

    // A private import passes nothing on, so it loses no passing on.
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

/// The id a preview names the merge a conversion makes by, which has none until it is applied.
const UNMADE: &str = "00000000-0000-0000-0000-000000000000";

/// The validation in a merge's answer `out`: its status, total and first page of findings.
fn validation_of(out: &Json) -> Json {
    json!({ "status": out["status"], "total": out["total"], "findings": out["findings"] })
}

/// A session with the packages Sales and Shared, each holding a class Order with the attribute id
/// typed Integer, Shared's with the further fields `shared`, and the dependency Sales → Shared;
/// their ids. Its ids are the same in every session made so.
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

/// What `uml.package-merge.add` answers for Sales merging Shared in [`orders`] made with `shared`,
/// without the dependency: the validation, the merge named by `id`.
fn as_added(shared: Json, id: &str) -> String {
    let (mut s, [sales, shared, dependency]) = orders(shared);
    remove(&mut s, &[&dependency]);
    let p = json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": token(&s) });
    let out = s.execute("uml.package-merge.add", &p).unwrap().value;
    validation_of(&out).to_string().replace(out["id"].as_str().unwrap(), id)
}

/// A conversion into a merge that breaks a merge rule is never refused (owner, 2026-12-03, AR-871):
/// Shared's Order's id static and Sales's not break the property C1, so the preview answers
/// `violations` with C5 and C1, naming the merge it makes by the nil id; applied, it answers the
/// same with the merge's id, as `uml.package-merge.add` answers for the same merge, in one undo step
/// that, undone, gives the model back exactly. Without the difference both answer no violations;
/// with Shared's id untyped, C6 and C5 are unresolved and both answer not fully verified.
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

/// A merge stored in violation does not stop a conversion of its receiving package (owner,
/// 2026-12-03, AR-871): with Sales merging Shared stored, breaking the property C1, a dependency
/// Sales → Billing converted to a merge is previewed and applied answering `violations` with the
/// stored merge's finding, C5 naming both merges. The dependency Sales → Shared, converted, reuses
/// the stored merge, named in the findings by its own id.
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

/// A conversion into a merge whose check reaches a limit is refused, typed as the limit, under
/// `target_kind`, as adding the merge is (AR-871): a receiving package nested 258 deep passes the
/// 256 levels a check enters. Nothing changes and no undo step is kept.
#[test]
fn a_conversion_whose_merge_check_reaches_a_limit_is_refused() {
    let mut s = session();
    let [shared, deep, top] = ["Shared", "Deep", "L0"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let dependency = run(&mut s, "uml.dependency.add", json!({ "client": deep, "supplier": shared }));
    // The levels below L0 built in the store, as no command nests packages so deep, Deep the last.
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

/// The token is the history and the revision the preview read, the preview's own number and a
/// digest of what it says: the same preview has the same digest and another number, another
/// visibility or a renamed dependency another digest, the latter on a later revision.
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

/// Three diagrams, each by its id, and the lines in them: "Billing view", of Billing, shows the
/// dependency and the public import; "Sales overview", of Sales, the dependency alone; "Shared
/// overview", of Shared, the import alone. The dependency's line in Billing view runs over two
/// waypoints with a red stroke and its name label below its middle.
struct Drawn {
    both: String,
    original_only: String,
    survivor_only: String,
    line: String,
    beside: String,
    alone: String,
    label: String,
}

/// [`Drawn`] drawn over [`Model`].
fn drawn(s: &mut S, m: &Model) -> Drawn {
    let billing = obj(s.doc(), &m.private);
    let billing = s.doc().container(billing).unwrap().unwrap().0;
    let billing = s.doc().uuid(billing).unwrap().to_string();
    let add = |s: &mut S, of: &str, name: &str| run(s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": of, "name": name }));
    // Made in the reverse of their owning paths' order, which a preview lists them in.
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

/// A preview's lines per diagram: its name, the kept line's id, the survivor's line, the lines
/// removed, and the count before and after.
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

/// With no survivor, the other relationships from Sales to Shared removed, the original's line is
/// kept in every diagram that shows it, with its
/// waypoints, its style and its owning path, and retargeted; a dependency's name label, a slot an
/// import has not, is removed with its place, offset and the name it shows; an import's line
/// converted to a dependency loses nothing; a relationship with no line changes no diagram.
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

/// A label of a slot the new kind has stays on the kept line where it is, as an import's line a
/// document holds with a name label converted to a dependency keeps it; a label of a slot neither
/// kind has is refused under `relationship`, naming the slot and the diagram, and nothing changes.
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

/// A relationship a damaged document shows as two lines in one diagram is refused under
/// `relationship`, naming the diagram and both lines by their ids, never picking one; a kept line
/// on a diagram of a kind no notation knows, which cannot show the new kind, is refused as not
/// shown. Nothing changes.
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

/// With a survivor (chosen in 402-K3, given here to the module directly) the diagrams of either are
/// changed, ordered by owning path: where both show, the original's line is kept and the
/// survivor's removed, two lines before and one after; where the original alone shows, its line is
/// kept; where the survivor alone shows, its line is left as it is. Of the note links on the
/// survivor's removed line, one from a note linked to the kept line too is removed, the other moved
/// onto the kept line, as is one a document holds running from the line to its note; a link on the
/// kept line stays.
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

/// The digest covers the lines: moving the kept line's waypoints gives another digest for the
/// same conversion, as applying it (402-L1a) would otherwise move a line the review did not show.
#[test]
fn the_digest_changes_when_a_line_changes() {
    let (mut s, m) = model();
    let d = drawn(&mut s, &m);
    let to_merge = |s: &mut S| preview(s, &m.dependency, json!({ "target_kind": "package_merge" }))["token"]["digest"].clone();
    let first = to_merge(&mut s);
    run(&mut s, "diagram.route", json!({ "edge": d.line, "points": [{ "x": 210, "y": 150 }] }));
    assert_ne!(to_merge(&mut s), first, "another route");
}

/// A comment `owner` owns in `st` that says `body` and annotates `annotated`, by its id.
fn comment_on(st: &mut Store, owner: Obj, annotated: &[Obj], body: &str) -> String {
    let c = st.create(COMMENT).unwrap();
    st.set(c, comment::BODY, Value::str(body)).unwrap();
    st.push(owner, element::OWNED_COMMENT, Value::Ref(c)).unwrap();
    for a in annotated {
        st.push(c, comment::ANNOTATED_ELEMENT, Value::Ref(*a)).unwrap();
    }
    st.uuid(c).unwrap().to_string()
}

/// The references a preview redirects: each referrer's id, the field and whether it joins the
/// survivor, in the preview's order.
fn redirected(refs: &Json) -> Vec<(String, String, bool)> {
    let one = |r: &Json| (r["referrer"].as_str().unwrap().into(), r["field"].as_str().unwrap().into(), r["joins_survivor"].as_bool().unwrap());
    refs.as_array().unwrap().iter().map(one).collect()
}

/// The dependency's description keeps its identity and passes to the new relationship; its
/// annotation of the dependency, another comment's and a constraint's constrained element are
/// redirected, ordered by the referrer; adding the constraint gives another digest. Nothing
/// changes, and a relationship nothing refers to has none.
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

/// A dependency whose supplier is the dependency to convert takes no import and no merge, neither
/// being a named element: refused under `target_kind`, naming the referrer and the field, and
/// nothing changes.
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

/// The profile Audit, applied to Sales, with Tracked (its property level, a String) applied to the
/// class Order with level high and to the class Customer with level `customer`, and Legacy
/// applied to the interface Port; read back with Tracked's metaclass renamed
/// `DirectedRelationship` and Legacy's `Dependency`, as a document may hold them, and Order's
/// application moved onto the dependency: the store, and the applications' ids (Order's,
/// Customer's, Port's).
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

/// Moves the application `application` in `st` onto the element `onto`, by its core link.
fn move_application(st: &mut Store, application: &str, onto: &str) {
    let link = st.referrers(obj(st, application)).into_iter().find(|(_, p)| *p == archforge_core::link::SOURCE).unwrap().0;
    st.set(link, archforge_core::link::TARGET, Value::Ref(obj(st, onto))).unwrap();
}

/// A stereotype that extends a metaclass the new kind is, DirectedRelationship, is kept with its
/// values; one extending Dependency alone is refused for an import, naming the stereotype and the
/// new kind, and nothing changes.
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

/// With a survivor (402-K3 chooses it; given here to the module directly) its comments come
/// first, then the original's, each kept; a comment annotating both joins the survivor, its
/// reference to the original going; a stereotype both carry with the same values joins the
/// survivor's application, and one they carry with other values is refused, naming the property.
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

/// With no relationship of the new kind between the two ends the conversion makes a new one, with
/// no candidate, no survivor and the values asked for; with one it is offered as the survivor, its
/// own values final, chosen or not, and "Reuse existing and remove original" said; a new one's
/// values only requested. Nothing changes.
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

/// Several dependencies from Sales to Shared, as a document from before reuse may hold: converting
/// the import to a dependency without a survivor is refused under `survivor`, naming them all; each
/// chosen gives its own values and another digest; one that is no candidate is refused naming those
/// that are, and none when none is. Nothing changes.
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

/// A dependency from Billing to Shared converted to a public import reuses Billing's private one:
/// Private stays final, Public only requested, with no change; an explicit final Public is listed
/// as a change to the import, with another digest; Private again restores the preview, digest and
/// all. A final visibility is refused without a survivor and for a merge reused. Nothing changes.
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

/// The survivor offered through the query reaches the lines (its line beside the kept one removed,
/// a diagram of it alone left as it is), the comments (its own first) and a merge's validation (its
/// receiving package's merges checked, as adding the merge again answers).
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

/// Applies the conversion of `relationship` with the parameters `more` on the token a preview of it
/// gives now, which must succeed: the answer.
fn apply(s: &mut S, relationship: &str, more: Json) -> Json {
    let token = preview(s, relationship, more.clone())["token"].clone();
    let mut p = json!({ "relationship": relationship, "token": token });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    s.execute("uml.relationship.convert.apply", &p).unwrap_or_else(|e| panic!("{p}: {e}")).value
}

/// The apply of `relationship` with `more` and `token`, which must be refused with nothing changed
/// and no undo step: its parameter, its reason and its message.
fn apply_refused(s: &mut S, relationship: &str, more: Json, token: Json) -> (Option<String>, Option<Reason>, String) {
    let before = state(s);
    let mut p = json!({ "relationship": relationship, "token": token });
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let Err(EngineError::Failed { error, .. }) = s.execute("uml.relationship.convert.apply", &p) else { panic!("{p} is refused") };
    assert_eq!(state(s), before, "{p}: nothing changed, no undo step");
    (error.key, error.reason, error.message)
}

/// Undoes or redoes the last step.
fn step(s: &mut S, cmd: &str) {
    s.execute(cmd, &json!({})).unwrap_or_else(|e| panic!("{cmd}: {e}"));
}

/// Each of the six directions, with no relationship of the new kind to reuse, makes the new
/// relationship with a fresh id, joining the same two packages in the same direction, held by the
/// end drawn from, with the final values the preview listed (an import's visibility as given, a
/// dependency unnamed); the original is gone, the new one selected, the answer maps the old id to
/// the new, and one undo step, undone, gives the model back as it was.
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

/// The dependency "Pricing lookup", drawn in Billing view (its route, red stroke and name label)
/// and in Sales overview, described, constrained, traced to from Sales, linked to a note on its
/// line and carrying Tracked, converted to a public import: the lines are kept with their route
/// and style and show the import, the name label removed; the description is the same comment,
/// now the import's; the constraint, the trace and the stereotype refer to the import; the note's
/// link stays. Undo gives back the original by its identity with all of it exactly, and Redo the
/// same import by the same id.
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

/// A commit check for the test alone: it keeps no change.
fn keeps_nothing(_: &Store, _: &archforge_mof::Delta) -> Result<(), archforge_engine::CommandError> {
    Err(archforge_engine::CommandError::new("nothing is kept"))
}

/// A conversion the commit check refuses leaves nothing: the model, its history and the selection
/// as they were.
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

/// A token whose preview is no longer what the conversion does is refused under `token` as
/// ReviewRequired, nothing changed and nothing recomputed in its place: after a rename the
/// preview lists, and for a token of another history. An edit the preview does not list leaves
/// the token good.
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

/// A dependency from Billing to Shared converted to a public import reuses Billing's private import:
/// left as the review offers it, the import stays private, keeps its id, ends and owner, and is
/// selected, the answer mapping the dependency to it; with an explicit final public, the import
/// becomes public and nothing else of it changes. No import is made beside it, and one Undo gives
/// back both as they were.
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

/// The dependency converted to a public import reuses the public import: in Billing view, where
/// both are drawn, the dependency's line takes the import's place with its route and red stroke,
/// its name label gone, and the import's line goes, its note links moved onto the kept line (one a
/// document holds running from the line to its note too) and the one from a note linked to both
/// removed; in Sales overview the dependency's line shows the
/// import; Shared overview, of the import alone, is unchanged. Undo gives back every line, label,
/// link and route exactly, and Redo the same result.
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

/// With the public import reused: the dependency's comment moves after the import's own; a
/// comment annotating both keeps the import alone, and a constraint's reference is redirected; the
/// stereotype Tracked, carried by both with the same values, keeps the import's application, the
/// dependency's going with it. Undo gives back both exactly, and Redo the same result.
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

/// The public import offered as the survivor and then, during review, removed, reconnected to
/// Billing or made private: the token is refused under `token` as ReviewRequired, nothing changed
/// and no other relationship reused, also when a final visibility was chosen for it (402-L2), which
/// the preview, read again, refuses under `final_visibility` instead; a survivor chosen by its id
/// and removed is refused under `survivor` as StaleChoice, as the preview refuses it.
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

/// A token a survivor's reuse spent is refused on replay as PreviewSpent with the original's id and
/// the survivor's, also after Undo, and nothing is applied again.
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

/// The apply of `relationship` to a merge with `token`, refused: its parameter and its reason.
fn replayed(s: &mut S, relationship: &str, token: &Json) -> (Option<String>, Option<Reason>) {
    let (key, reason, _) = apply_refused(s, relationship, to("package_merge"), token.clone());
    (key, reason)
}

/// An agent's retry of an apply that succeeded is refused under `token` as PreviewSpent, with the
/// ids the earlier answer mapped, and changes nothing: no second relationship and no undo step
/// beside the apply's one, also once Undo has brought the original back. A new preview of the
/// same conversion applies.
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

/// The 65th token applied forgets the first: the second is still refused as PreviewSpent, the first
/// as PreviewUnverifiable, as whether it was applied can no longer be told.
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

/// A project closed and opened again knows no token spent: the token of an apply undone, refused
/// as PreviewSpent before, is refused as ReviewRequired, the preview of another history, and not
/// applied.
#[test]
fn a_project_opened_again_knows_no_token_spent() {
    let (mut s, m) = lone(|m| &m.dependency);
    let token = apply_token(&mut s, &m.dependency);
    step(&mut s, "edit.undo");
    assert!(matches!(replayed(&mut s, &m.dependency, &token).1, Some(Reason::PreviewSpent { .. })));
    let mut s = over(read_back(&s));
    assert_eq!(replayed(&mut s, &m.dependency, &token), (Some("token".into()), Some(Reason::ReviewRequired)), "unknown");
}

/// Applies the conversion of `relationship` to a merge and gives the token it used.
fn apply_token(s: &mut S, relationship: &str) -> Json {
    let token = preview(s, relationship, to("package_merge"))["token"].clone();
    let p = json!({ "relationship": relationship, "target_kind": "package_merge", "token": token });
    s.execute("uml.relationship.convert.apply", &p).unwrap();
    token
}

/// A token without the history, the preview's number or the digest a preview gives is refused
/// under `token` as PreviewTokenMissing, nothing changed; one left out or null is refused by the
/// engine as a missing key.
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

/// What a token this project cannot vouch for is refused with.
fn unverifiable() -> (Option<String>, Option<Reason>) {
    (Some("token".into()), Some(Reason::PreviewUnverifiable))
}

/// A token whose preview number this project never gave, or gave for another preview, is refused
/// under `token` as PreviewUnverifiable and not applied, though its preview says what converting
/// does now: a token applied, undone and its number changed by hand; and the token of one preview
/// with the number of another.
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

/// A preview's token is refused as PreviewUnverifiable once 64 later previews have been given, and
/// not applied; one with 63 later applies.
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

/// A token applied, undone and then forgotten as applied by 64 later applies is refused under
/// `token` as PreviewUnverifiable and not applied, though its number is among the last 64 previews
/// given and its preview says what converting does now.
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

/// A token with the number of a token applied and another preview's digest is refused as
/// PreviewUnverifiable, never as PreviewSpent with the ids of the conversion that number applied,
/// and not applied.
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

/// The relationships of `class` from `from` to `to` in `st`, by their ids, sorted.
fn joining(st: &Store, class: ClassId, from: &str, to: &str) -> Vec<String> {
    let ends = Some((obj(st, from), obj(st, to)));
    let of = |o: &Obj| st.class_of(*o).ok() == Some(class) && archforge_uml::figures::ends(st, *o) == ends;
    let mut ids: Vec<String> = st.alive().filter(of).map(|o| st.uuid(o).unwrap().to_string()).collect();
    ids.sort();
    ids
}

/// A further relationship of `class` from Sales to Shared, made in `st` as a document from before
/// reuse may hold one beside the first: its id.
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

/// Each of the six directions applied with no, one and several relationships of the new kind from
/// Sales to Shared: with none the one made is the only one (its values proven by
/// `each_of_the_six_directions_is_applied_as_a_new_relationship_with_a_fresh_id`); with one it is
/// reused, and with several the one chosen, the others left; the original is retired and nothing
/// made beside them. One Undo gives back the model, its revision and its history exactly, and Redo
/// the same result by the same ids.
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

/// A review cancelled, its previews read and none applied, leaves the project as it was: the
/// model, its revision, its undo and redo steps and whether it is saved; the step undone before it
/// is redone after, and the conversion reviewed again then applies.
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

/// A token read before the lines the preview lists changed is refused under `token` as
/// ReviewRequired, nothing changed: the kept line rerouted, restyled, its name label removed, or
/// the line removed from its diagram.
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

/// A command for the tests alone that damages the model as a document opened may hold it: a label
/// of the unknown slot "colour" on the line `line`, or the dependency Audit trail with the
/// relationship `relationship` as its supplier, a reference an import cannot fill.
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

/// What the review refuses is refused by the apply too, typed as the preview refuses it, where it
/// came about after the review, nothing changed: a label of a slot neither kind has on the kept
/// line, and a reference the new kind cannot fill.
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

/// Whether the commit check below refuses: set only by
/// `a_survivor_s_reuse_the_commit_check_refuses_leaves_the_project_and_the_token_as_they_were`.
static ARMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A commit check for the test alone: while [`ARMED`], it keeps no change.
fn refuses_when_armed(st: &Store, delta: &archforge_mof::Delta) -> Result<(), archforge_engine::CommandError> {
    if ARMED.load(std::sync::atomic::Ordering::SeqCst) { keeps_nothing(st, delta) } else { Ok(()) }
}

/// A conversion reusing a survivor (402-L2) that the commit check refuses after every change is
/// made leaves the project as it was: the model with its lines, comments and references, its
/// revision, its undo and redo steps, whether it is saved and the selection; and the token
/// unspent, so the same token applies once the check lets it.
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

/// A merge rule never blocks a conversion into a merge, from either kind, making the merge or
/// reusing one (owner, 2026-12-03): Sales's import of Shared, Shared's Order's id untyped, converts
/// to a merge answering not fully verified, applied as previewed; the dependency, beside a merge
/// stored in violation, reuses it, the answer naming it by its id in its findings as the preview
/// did, in one undo step undone and redone exactly.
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
