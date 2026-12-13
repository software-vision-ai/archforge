//! A UML structure diagram's type, class, package or object, kept in core tags (AR-956): what
//! `diagram.add`, `diagram.set-type`, `diagram.list` and `diagram.get` say and store, what undo and
//! a removal leave, and how a comparison reads a type change. The tags themselves are the diagram
//! crate's (`archforge_diagram::types`), the types UML's; both meet only in a project of the
//! notations, so the tests are here.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::types::{TAG_PREFIX, tag_key};
use archforge_engine::{EngineError, NotOneOf, Reason, WordPlace};
use archforge_mof::rows::{self, Cell, Rows};
use archforge_mof::{Store, Uuid};
use archforge_notations::differences::{ChangeKind, Retyped, classified};
use archforge_notations::{NOTATIONS, Session};
use archforge_uml::{CLASS_DIAGRAM_TYPE, OBJECT_DIAGRAM_TYPE, PACKAGE_DIAGRAM_TYPE, STRUCTURE_DIAGRAM, STRUCTURE_TYPES};
use serde_json::{Value as Json, json};

fn ids(start: u64) -> Box<dyn FnMut() -> Uuid + Send> {
    let mut n = start;
    Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    })
}

fn run(s: &mut Session, command: &str, params: Json) -> Json {
    s.execute(command, &params).unwrap_or_else(|e| panic!("{command} {params}: {e}")).value
}

fn id(s: &mut Session, command: &str, params: Json) -> String {
    run(s, command, params)["id"].as_str().unwrap_or_default().to_string()
}

fn state(st: &Store) -> Rows {
    let (tables, junctions) = NOTATIONS.storage();
    rows::snapshot(st, &tables, &junctions).unwrap()
}

/// A project with the package Shop, and the session.
fn shop() -> (Session, String) {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let pkg = id(&mut s, "uml.package.add", json!({ "name": "Shop" }));
    (s, pkg)
}

/// A UML structure diagram of `pkg` named `name`, of the type `ty` when one is given.
fn diagram(s: &mut Session, pkg: &str, name: &str, ty: Option<&str>) -> String {
    let mut p = json!({ "kind": STRUCTURE_DIAGRAM, "element": pkg, "name": name });
    if let Some(ty) = ty {
        p["type"] = json!(ty);
    }
    id(s, "diagram.add", p)
}

/// The type tags of the store, each by its key with the names of the diagrams it lists, sorted.
fn tags(st: &Store) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = st
        .alive()
        .filter_map(|t| {
            let key = tag_key(st, t)?;
            let mut listed: Vec<String> = st
                .list(t, archforge_core::tag::ELEMENT)
                .unwrap()
                .iter()
                .filter_map(archforge_mof::Value::as_ref)
                .map(|d| archforge_core::name_of(st, d))
                .collect();
            listed.sort();
            Some((key, listed))
        })
        .collect();
    out.sort();
    out
}

/// The tags whose names start as a type tag's do, whatever holds them.
fn tagged_like_a_type(st: &Store) -> usize {
    st.alive()
        .filter(|t| st.class_of(*t).ok() == Some(archforge_core::TAG))
        .filter(|t| st.get(*t, archforge_core::tag::NAME).ok().and_then(|v| v.as_str().map(|n| n.starts_with(TAG_PREFIX))).unwrap_or(false))
        .count()
}

/// The type `diagram.get` reports for the diagram `d`.
fn type_of(s: &mut Session, d: &str) -> Json {
    run(s, "diagram.get", json!({ "diagram": d }))["type"].clone()
}

/// The refusal of `command` with `params`, which must change nothing and make no undo step.
fn refused(s: &mut Session, command: &str, params: Json) -> archforge_engine::CommandError {
    let before = (state(s.doc()), s.undo_label().map(String::from), s.revision());
    let Err(EngineError::Failed { error, .. }) = s.execute(command, &params) else { panic!("{command} {params} is refused") };
    assert_eq!((state(s.doc()), s.undo_label().map(String::from), s.revision()), before, "{command} {params} changed nothing");
    error
}

/// A structure diagram made without a type is a class diagram, and no tag says so; `diagram.list`
/// and `diagram.get` report the type of every diagram, the default included, and null for an ER
/// diagram, whose kind has no types. The diagram's kind stays `uml.structure` whatever its type.
#[test]
fn an_untyped_structure_diagram_is_a_class_diagram_and_er_has_no_type() {
    let (mut s, pkg) = shop();
    let plain = diagram(&mut s, &pkg, "Shop classes", None);
    let packages = diagram(&mut s, &pkg, "Shop packages", Some(PACKAGE_DIAGRAM_TYPE));
    let schema = id(&mut s, "er.schema.add", json!({ "name": "shop" }));
    let er = id(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "Tables" }));
    assert_eq!(type_of(&mut s, &plain), json!(CLASS_DIAGRAM_TYPE));
    assert_eq!(type_of(&mut s, &packages), json!(PACKAGE_DIAGRAM_TYPE));
    assert_eq!(type_of(&mut s, &er), Json::Null, "an ER diagram has no type");
    let list = run(&mut s, "diagram.list", json!({}));
    let mut listed: Vec<(String, String, Json)> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|d| (d["name"].as_str().unwrap().to_string(), d["kind"].as_str().unwrap().to_string(), d["type"].clone()))
        .collect();
    listed.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        listed,
        [
            ("Shop classes".to_string(), STRUCTURE_DIAGRAM.to_string(), json!("class")),
            ("Shop packages".to_string(), STRUCTURE_DIAGRAM.to_string(), json!("package")),
            ("Tables".to_string(), archforge_er::DIAGRAM_KIND.to_string(), Json::Null),
        ]
    );
    assert_eq!(tags(s.doc()), [("package".to_string(), vec!["Shop packages".to_string()])], "only the package diagram is tagged");
    let (tables, _) = NOTATIONS.storage();
    let at = tables.iter().position(|t| t.name == "diagram_diagram").unwrap();
    let kind = tables[at].columns.iter().position(|c| c.name == "kind").unwrap();
    let rows = state(s.doc());
    let stored = |d: &str| rows.tables[at].iter().find(|r| r[0] == Cell::Id(Uuid::parse(d).unwrap())).unwrap()[kind].clone();
    assert_eq!(stored(&packages), Cell::Text(STRUCTURE_DIAGRAM.into()), "the kind string is the one it was");
    assert_eq!(stored(&plain), stored(&packages));
}

/// A diagram is listed by one type tag at most: set twice, changed, and set back to the default,
/// which no tag lists, a tag left listing nothing going. Setting the type it has changes nothing
/// and makes no undo step; each change is one undo step.
#[test]
fn a_diagram_is_in_one_type_tag_at_most_and_the_default_in_none() {
    let (mut s, pkg) = shop();
    let a = diagram(&mut s, &pkg, "A", Some(PACKAGE_DIAGRAM_TYPE));
    let b = diagram(&mut s, &pkg, "B", Some(PACKAGE_DIAGRAM_TYPE));
    assert_eq!(tags(s.doc()), [("package".to_string(), vec!["A".to_string(), "B".to_string()])], "one tag lists both");
    let set = |s: &mut Session, d: &str, ty: &str| run(s, "diagram.set-type", json!({ "diagram": d, "type": ty }));
    assert_eq!(set(&mut s, &a, OBJECT_DIAGRAM_TYPE), json!({ "id": a, "type": "object" }));
    assert_eq!(tags(s.doc()), [("object".to_string(), vec!["A".to_string()]), ("package".to_string(), vec!["B".to_string()])]);
    // The type it has already: nothing changes, and no undo step is made.
    let (before, steps) = (state(s.doc()), s.revision());
    set(&mut s, &a, OBJECT_DIAGRAM_TYPE);
    assert_eq!((state(s.doc()), s.revision()), (before, steps), "setting the type it has changes nothing");
    set(&mut s, &b, OBJECT_DIAGRAM_TYPE);
    assert_eq!(tags(s.doc()), [("object".to_string(), vec!["A".to_string(), "B".to_string()])], "the package tag, empty, went");
    set(&mut s, &a, CLASS_DIAGRAM_TYPE);
    set(&mut s, &b, CLASS_DIAGRAM_TYPE);
    assert_eq!(tags(s.doc()), [], "a class diagram is in no tag, and the empty object tag went");
    assert_eq!(tagged_like_a_type(s.doc()), 0);
    assert_eq!((type_of(&mut s, &a), type_of(&mut s, &b)), (json!("class"), json!("class")));
    // One undo step takes B back to an object diagram, with its tag.
    assert_eq!(s.undo_label(), Some("Set diagram type"));
    s.undo().unwrap();
    assert_eq!(tags(s.doc()), [("object".to_string(), vec!["B".to_string()])]);
    s.redo().unwrap();
    assert_eq!(tags(s.doc()), []);
}

/// Undo of `diagram.add` with a type takes the diagram and its tag's entry in one step: the tag
/// too when it was made for it, the entry alone when it lists another diagram. Redo brings both.
#[test]
fn undo_of_a_typed_diagram_add_takes_the_diagram_and_its_tag_entry() {
    let (mut s, pkg) = shop();
    let empty = state(s.doc());
    let first = diagram(&mut s, &pkg, "First", Some(PACKAGE_DIAGRAM_TYPE));
    let one = state(s.doc());
    s.undo().unwrap();
    assert_eq!(state(s.doc()), empty, "the diagram and the tag made for it are gone");
    assert_eq!(tagged_like_a_type(s.doc()), 0);
    s.redo().unwrap();
    assert_eq!(state(s.doc()), one);
    assert_eq!(type_of(&mut s, &first), json!("package"));
    diagram(&mut s, &pkg, "Second", Some(PACKAGE_DIAGRAM_TYPE));
    s.undo().unwrap();
    assert_eq!(state(s.doc()), one, "the second's entry is gone and the tag lists the first");
    assert_eq!(tags(s.doc()), [("package".to_string(), vec!["First".to_string()])]);
}

/// A type the kind does not have is refused naming the types it has, and any type on a kind with
/// none is refused naming none, each typed under `type`, by `diagram.add` and `diagram.set-type`
/// alike, changing nothing. A word that is no plain identifier is refused as a kind's is.
#[test]
fn a_type_the_kind_does_not_have_is_refused_naming_those_it_has() {
    let (mut s, pkg) = shop();
    let d = diagram(&mut s, &pkg, "Shop", None);
    let known: Vec<String> = STRUCTURE_TYPES.iter().map(|t| t.to_string()).collect();
    let unknown = |word: &str, known: &[String]| {
        Some(Reason::NotOneOf(Box::new(NotOneOf { what: WordPlace::DiagramType, word: word.into(), known: known.to_vec() })))
    };
    let e = refused(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": pkg, "type": "sequence" }));
    assert_eq!((e.key.as_deref(), e.reason), (Some("type"), unknown("sequence", &known)));
    assert!(e.message.contains("\"sequence\" is not one of class, package, object"), "{}", e.message);
    let e = refused(&mut s, "diagram.set-type", json!({ "diagram": d, "type": "sequence" }));
    assert_eq!((e.key.as_deref(), e.reason), (Some("type"), unknown("sequence", &known)));
    let schema = id(&mut s, "er.schema.add", json!({ "name": "shop" }));
    let e = refused(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "type": "class" }));
    assert_eq!((e.key.as_deref(), e.reason), (Some("type"), unknown("class", &[])));
    assert!(e.message.contains("has no types"), "{}", e.message);
    let er = id(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema }));
    let e = refused(&mut s, "diagram.set-type", json!({ "diagram": er, "type": "class" }));
    assert_eq!((e.key.as_deref(), e.reason), (Some("type"), unknown("class", &[])));
    let e = refused(&mut s, "diagram.set-type", json!({ "diagram": d, "type": "Package" }));
    assert_eq!((e.key.as_deref(), e.reason), (Some("type"), Some(Reason::NotAPlainWord)));
}

/// Removing a diagram takes it off its type tag, and the tag goes when it lists nothing more: by
/// `diagram.remove`, plain or with a new empty diagram in a default's place, which is a class
/// diagram, and by the removal of the profile the diagram is of; undo brings both back. A package
/// removed hands its diagram up to its owner, and the diagram keeps its type.
#[test]
fn a_removed_diagram_leaves_its_type_tag() {
    let (mut s, pkg) = shop();
    let a = diagram(&mut s, &pkg, "A", Some(OBJECT_DIAGRAM_TYPE));
    let b = diagram(&mut s, &pkg, "B", Some(OBJECT_DIAGRAM_TYPE));
    run(&mut s, "diagram.remove", json!({ "diagram": b }));
    assert_eq!(tags(s.doc()), [("object".to_string(), vec!["A".to_string()])]);
    // A profile's diagram goes with the profile.
    let profile = id(&mut s, "uml.profile.add", json!({ "name": "Persistence" }));
    let shown = id(&mut s, "uml.profile.diagram", json!({ "profile": profile }));
    run(&mut s, "diagram.set-type", json!({ "diagram": shown, "type": "package" }));
    let before = state(s.doc());
    run(&mut s, "element.remove", json!({ "ids": [profile] }));
    assert_eq!(tags(s.doc()), [("object".to_string(), vec!["A".to_string()])], "the package tag went with the profile's diagram");
    s.undo().unwrap();
    assert_eq!(state(s.doc()), before);
    run(&mut s, "element.remove", json!({ "ids": [profile] }));
    // A package's diagram moves up to its owner as the package goes, keeping its type.
    let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales", "parent": pkg }));
    let moved = diagram(&mut s, &sales, "Sales", Some(PACKAGE_DIAGRAM_TYPE));
    run(&mut s, "element.remove", json!({ "ids": [sales] }));
    assert_eq!(type_of(&mut s, &moved), json!("package"), "moved up, it keeps its type");
    run(&mut s, "diagram.remove", json!({ "diagram": moved }));
    // A, the package's first diagram, is its default: it goes with a new empty one in its place,
    // which is a class diagram.
    let at = s.token();
    let read = json!({ "history": at.history, "revision": at.revision });
    let out = run(&mut s, "diagram.remove", json!({ "diagram": a, "create_replacement": { "name": "Again" }, "expected_revision": read }));
    assert_eq!(tags(s.doc()), [], "the last object diagram went, and its tag");
    assert_eq!(type_of(&mut s, out["replacement"].as_str().unwrap()), json!("class"));
}

/// A comparison reads a diagram's type change as the diagram's, `Changed` with the type it had and
/// has, and never lists a type tag: neither as a type is first set, nor as one tag gives way to
/// another, nor as a typed diagram is added, which is listed as the diagram alone.
#[test]
fn a_comparison_reads_a_type_change_as_the_diagrams_never_a_tags() {
    let (mut s, pkg) = shop();
    let d = diagram(&mut s, &pkg, "Shop packages", None);
    let changes = |s: &mut Session, before: &Rows| {
        let found = classified(&NOTATIONS, before, &state(s.doc()), |_| {}).unwrap();
        assert!(found.iter().all(|f| f.class != archforge_core::TAG), "no tag is listed: {found:?}");
        found.into_iter().map(|f| (f.id.to_string(), f.kind, f.name, f.retyped)).collect::<Vec<_>>()
    };
    let retyped = |from, to| Some(Retyped { from, to });
    let before = state(s.doc());
    run(&mut s, "diagram.set-type", json!({ "diagram": d, "type": "package" }));
    assert_eq!(changes(&mut s, &before), [(d.clone(), ChangeKind::Changed, Some("Shop packages".into()), retyped("class", "package"))]);
    let before = state(s.doc());
    run(&mut s, "diagram.set-type", json!({ "diagram": d, "type": "object" }));
    assert_eq!(changes(&mut s, &before), [(d.clone(), ChangeKind::Changed, Some("Shop packages".into()), retyped("package", "object"))]);
    let before = state(s.doc());
    run(&mut s, "diagram.set-type", json!({ "diagram": d, "type": "class" }));
    assert_eq!(changes(&mut s, &before), [(d.clone(), ChangeKind::Changed, Some("Shop packages".into()), retyped("object", "class"))]);
    let before = state(s.doc());
    let added = diagram(&mut s, &pkg, "Shop objects", Some(OBJECT_DIAGRAM_TYPE));
    let found = changes(&mut s, &before);
    assert!(found.contains(&(added, ChangeKind::Added, Some("Shop objects".into()), None)), "{found:?}");
    assert!(found.iter().all(|f| f.3.is_none()), "an added diagram has no type change: {found:?}");
}
