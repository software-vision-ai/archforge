//! A UML structure diagram's type, class, package or object, kept in core tags (AR-956): what
//! `diagram.add`, `diagram.set-type`, `diagram.list` and `diagram.get` say and store, what undo and
//! a removal leave, the tags' fixed ids, a diagram two tags list reported as a project opens, and
//! how a comparison reads a type change. The tags themselves are the diagram crate's
//! (`archforge_diagram::types`), the types UML's; both meet only in a project of the notations, so
//! the tests are here. A merge through a real Dolt is in the app's `saved_model.rs`.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::OpenProblem;
use archforge_diagram::types::{TAG_PREFIX, tag_key};
use archforge_engine::{EngineError, NotOneOf, Reason, WordPlace};
use archforge_mof::rows::{self, Cell, Rows};
use archforge_mof::{Store, Uuid, Value};
use archforge_notations::differences::{Area, ChangeKind, Placed, Placing, Retyped, ValueTypes, classified, diagram_sides};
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

/// A type tag's key with the names of the diagrams it lists, as [`tags`] gives them.
fn listed(key: &str, names: &[&str]) -> (String, Vec<String>) {
    (key.to_string(), names.iter().map(|n| n.to_string()).collect())
}

/// The id of the type tag of `key` in `st`, when it has one.
fn tag_id(st: &Store, key: &str) -> Option<Uuid> {
    st.alive().find(|t| tag_key(st, *t).as_deref() == Some(key)).map(|t| st.uuid(t).unwrap())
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

/// Setting a type lists the diagram in that type's tag alone, the default's included, so a change
/// from one listed type to another is the diagram leaving one tag and joining another (AR-956): set
/// twice, changed, and set to the default. A type tag stays once made, listing nothing. Setting the
/// type it is listed under changes nothing and makes no undo step; each change is one undo step.
#[test]
fn a_type_set_lists_the_diagram_in_its_tag_alone_the_default_included() {
    let (mut s, pkg) = shop();
    let a = diagram(&mut s, &pkg, "A", Some(PACKAGE_DIAGRAM_TYPE));
    let b = diagram(&mut s, &pkg, "B", Some(PACKAGE_DIAGRAM_TYPE));
    assert_eq!(tags(s.doc()), [listed("package", &["A", "B"])], "one tag lists both");
    let set = |s: &mut Session, d: &str, ty: &str| run(s, "diagram.set-type", json!({ "diagram": d, "type": ty }));
    assert_eq!(set(&mut s, &a, OBJECT_DIAGRAM_TYPE), json!({ "id": a, "type": "object" }));
    assert_eq!(tags(s.doc()), [listed("object", &["A"]), listed("package", &["B"])]);
    // The type it is listed under already: nothing changes, and no undo step is made.
    let (before, steps) = (state(s.doc()), s.revision());
    set(&mut s, &a, OBJECT_DIAGRAM_TYPE);
    assert_eq!((state(s.doc()), s.revision()), (before, steps), "setting the type it has changes nothing");
    set(&mut s, &b, OBJECT_DIAGRAM_TYPE);
    assert_eq!(tags(s.doc()), [listed("object", &["A", "B"]), listed("package", &[])], "the package tag stays, listing nothing");
    set(&mut s, &a, CLASS_DIAGRAM_TYPE);
    set(&mut s, &b, CLASS_DIAGRAM_TYPE);
    assert_eq!(tags(s.doc()), [listed("class", &["A", "B"]), listed("object", &[]), listed("package", &[])], "the class tag lists both");
    assert_eq!((type_of(&mut s, &a), type_of(&mut s, &b)), (json!("class"), json!("class")));
    // One undo step takes B back to an object diagram.
    assert_eq!(s.undo_label(), Some("Set diagram type"));
    s.undo().unwrap();
    assert_eq!(tags(s.doc()), [listed("class", &["A"]), listed("object", &["B"]), listed("package", &[])]);
    s.redo().unwrap();
    assert_eq!(tags(s.doc()), [listed("class", &["A", "B"]), listed("object", &[]), listed("package", &[])]);
}

/// A diagram no type tag lists, as `diagram.add` without a type and an earlier release make it, is a
/// class diagram. Given the class type, by `diagram.set-type` or by `diagram.add`, the class tag
/// lists it (AR-956), so a later change of its type on another branch is a change of that tag: one
/// undo step, and a comparison lists no change, as it was a class diagram before too.
#[test]
fn the_class_type_set_lists_the_diagram_in_the_class_tag_and_is_no_type_change() {
    let (mut s, pkg) = shop();
    let plain = diagram(&mut s, &pkg, "Plain", None);
    assert_eq!(tags(s.doc()), [], "no tag lists a diagram made without a type");
    let before = state(s.doc());
    run(&mut s, "diagram.set-type", json!({ "diagram": plain, "type": "class" }));
    assert_eq!(tags(s.doc()), [listed("class", &["Plain"])]);
    assert_eq!(s.undo_label(), Some("Set diagram type"));
    assert_eq!(classified(&NOTATIONS, &before, &state(s.doc()), |_| {}).unwrap(), [], "no type change, and no tag listed");
    let explicit = diagram(&mut s, &pkg, "Explicit", Some(CLASS_DIAGRAM_TYPE));
    assert_eq!(tags(s.doc()), [listed("class", &["Explicit", "Plain"])], "diagram.add with the class type lists it too");
    assert_eq!((type_of(&mut s, &plain), type_of(&mut s, &explicit)), (json!("class"), json!("class")));
}

/// A type tag's id is fixed by its type (AR-956): the same in two projects whose ids come from
/// different sources, so the tag two branches each make is one row once they are merged; another
/// type's tag has another id, and the tag made again after its making was undone takes its id again.
#[test]
fn a_type_tag_has_one_id_in_every_project() {
    let made = |from: u64, ty: &str| {
        let mut s = NOTATIONS.new_project_session("Shop", ids(from)).unwrap();
        let pkg = id(&mut s, "uml.package.add", json!({ "name": "Shop" }));
        diagram(&mut s, &pkg, "Shop", Some(ty));
        (s, pkg)
    };
    let (mut here, pkg) = made(0, OBJECT_DIAGRAM_TYPE);
    let object = tag_id(here.doc(), "object").unwrap();
    assert_eq!(tag_id(made(1 << 40, OBJECT_DIAGRAM_TYPE).0.doc(), "object"), Some(object), "one id in both projects");
    let package = tag_id(made(1 << 40, PACKAGE_DIAGRAM_TYPE).0.doc(), "package").unwrap();
    assert_ne!(package, object, "each type's tag has an id of its own");
    here.undo().unwrap();
    assert_eq!(tag_id(here.doc(), "object"), None, "undone with the diagram it was made for");
    diagram(&mut here, &pkg, "Again", Some(OBJECT_DIAGRAM_TYPE));
    assert_eq!(tag_id(here.doc(), "object"), Some(object), "made again under the same id");
}

/// A diagram two type tags list, as rows edited in the database may leave it, is reported as the
/// project opens, as its kind's notation's problem (AR-956): the diagram, the tags in the order of
/// its kind's types, and its words. Until its type is set it reads as the first of those types;
/// setting its type lists it by one tag and mends it.
#[test]
fn a_diagram_two_type_tags_list_is_reported_as_the_project_opens() {
    let (mut s, pkg) = shop();
    let orders = diagram(&mut s, &pkg, "Orders", Some(OBJECT_DIAGRAM_TYPE));
    diagram(&mut s, &pkg, "Layers", Some(PACKAGE_DIAGRAM_TYPE));
    let (tables, junctions) = NOTATIONS.storage();
    let mut st = NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut st, &state(s.doc()), &tables, &junctions).unwrap();
    // As no command leaves it: the package tag lists Orders too.
    let tag = |st: &Store, key: &str| st.by_uuid(tag_id(st, key).unwrap()).unwrap();
    let (d, package, object) = (st.by_uuid(Uuid::parse(&orders).unwrap()).unwrap(), tag(&st, "package"), tag(&st, "object"));
    st.push(package, archforge_core::tag::ELEMENT, archforge_mof::Value::Ref(d)).unwrap();
    let mut opened = NOTATIONS.session_from_rows_diagnosed(&state(&st), ids(1 << 41), |_| {}).unwrap();
    let message = "the diagram has more than one type: package, object".to_string();
    let reported = OpenProblem { notation: "UML", owner: Some(d), code: "diagram_type_conflict", objects: vec![package, object], message };
    assert_eq!(opened.problems, [reported]);
    assert_eq!(type_of(&mut opened.session, &orders), json!("package"), "the first of its kind's types listed");
    run(&mut opened.session, "diagram.set-type", json!({ "diagram": orders, "type": "object" }));
    assert_eq!(NOTATIONS.open_problems(opened.session.doc()), [], "its type set, it is listed by one tag");
    assert_eq!(type_of(&mut opened.session, &orders), json!("object"));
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

/// Removing a diagram takes it off its type tag, which stays, listing nothing, so a branch that still
/// lists a diagram there is never left listing it in a tag gone (AR-956): by `diagram.remove`, plain
/// or with a new empty diagram in a default's place, which is a class diagram no tag lists, and by
/// the removal of the profile the diagram is of; undo brings it back. A package removed hands its
/// diagram up to its owner, and the diagram keeps its type. A project with tags listing nothing opens.
#[test]
fn a_removed_diagram_leaves_its_type_tag() {
    let (mut s, pkg) = shop();
    let a = diagram(&mut s, &pkg, "A", Some(OBJECT_DIAGRAM_TYPE));
    let b = diagram(&mut s, &pkg, "B", Some(OBJECT_DIAGRAM_TYPE));
    run(&mut s, "diagram.remove", json!({ "diagram": b }));
    assert_eq!(tags(s.doc()), [listed("object", &["A"])]);
    // A profile's diagram goes with the profile.
    let profile = id(&mut s, "uml.profile.add", json!({ "name": "Persistence" }));
    let shown = id(&mut s, "uml.profile.diagram", json!({ "profile": profile }));
    run(&mut s, "diagram.set-type", json!({ "diagram": shown, "type": "package" }));
    let before = state(s.doc());
    run(&mut s, "element.remove", json!({ "ids": [profile] }));
    assert_eq!(tags(s.doc()), [listed("object", &["A"]), listed("package", &[])], "the profile's diagram left the package tag");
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
    assert_eq!(tags(s.doc()), [listed("object", &[]), listed("package", &[])], "the last object diagram went, and its tag stays");
    assert_eq!(type_of(&mut s, out["replacement"].as_str().unwrap()), json!("class"));
    let opened = NOTATIONS.session_from_rows(&state(s.doc()), ids(1 << 40)).unwrap();
    assert_eq!(tags(opened.doc()), [listed("object", &[]), listed("package", &[])], "a project with tags listing nothing opens");
}

/// A comparison reads a diagram's type change as the diagram's, `Changed` with the type it had and
/// has, and never lists a type tag: neither as a type is first set, nor as the diagram leaves one
/// tag for another and leaves it listing nothing, nor as a typed diagram is added or removed, each
/// listed as the diagram alone.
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
    assert_eq!(tags(s.doc()), [listed("class", &["Shop packages"]), listed("object", &[]), listed("package", &[])], "the empty tags stay");
    let before = state(s.doc());
    let added = diagram(&mut s, &pkg, "Shop objects", Some(OBJECT_DIAGRAM_TYPE));
    let found = changes(&mut s, &before);
    assert!(found.contains(&(added.clone(), ChangeKind::Added, Some("Shop objects".into()), None)), "{found:?}");
    assert!(found.iter().all(|f| f.3.is_none()), "an added diagram has no type change: {found:?}");
    // Removed, the last object diagram leaves its tag listing nothing, which is listed no more.
    let before = state(s.doc());
    run(&mut s, "diagram.remove", json!({ "diagram": added }));
    let found = changes(&mut s, &before);
    assert!(found.contains(&(added, ChangeKind::Removed, Some("Shop objects".into()), None)), "{found:?}");
    assert!(found.iter().all(|f| f.3.is_none()), "a removed diagram has no type change: {found:?}");
}

/// A slot drawn as a path, or listed on its card again, reads in a comparison as the diagram's change
/// alone, the path a line of its layout named by its slot, `size = medium`, and nothing of the model
/// (AR-951).
#[test]
fn a_comparison_reads_a_slot_drawn_as_a_path_as_the_diagrams_alone() {
    let (mut s, pkg) = shop();
    let window = id(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Window" }));
    let area = id(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Area" }));
    run(&mut s, "uml.attribute.add", json!({ "class": window, "name": "size", "type": area }));
    let d = diagram(&mut s, &pkg, "Figure 9.32", Some(OBJECT_DIAGRAM_TYPE));
    let a_window = id(&mut s, "uml.object.add", json!({ "package": pkg, "classifiers": [window] }));
    let medium = id(&mut s, "uml.object.add", json!({ "package": pkg, "name": "medium", "classifiers": [area] }));
    run(&mut s, "uml.slot.set", json!({ "object": a_window, "feature": "size", "values": [medium] }));
    for (o, x) in [(&a_window, 0), (&medium, 400)] {
        run(&mut s, "diagram.place", json!({ "diagram": d, "element": o, "x": x, "y": 0 }));
    }
    let show = |s: &mut Session, on: bool| run(s, "uml.slot.show-path", json!({ "diagram": d, "object": a_window, "feature": "size", "show": on }));
    let changes = |s: &mut Session, before: &Rows| {
        let found = classified(&NOTATIONS, before, &state(s.doc()), |_| {}).unwrap();
        found.into_iter().map(|f| (f.area, f.kind, f.name.unwrap_or_default())).collect::<Vec<_>>()
    };
    let text = state(s.doc());
    let path = show(&mut s, true)["paths"][0].as_str().unwrap().to_string();
    let drawn = state(s.doc());
    assert_eq!(changes(&mut s, &text), [(Area::Diagram, ChangeKind::Added, "size = medium".to_string())], "the diagram's change alone");
    let sides = diagram_sides(&NOTATIONS, &text, &drawn, Uuid::parse(&d).unwrap(), |_| {}).unwrap().unwrap();
    let layout = [Placed { id: Uuid::parse(&path).unwrap(), kind: Placing::Placed, name: Some("size = medium".into()), line: true }];
    assert_eq!((sides.apart.model, sides.apart.layout, sides.apart.itself), (vec![], layout.to_vec(), false));
    show(&mut s, false);
    assert_eq!(changes(&mut s, &drawn), [(Area::Diagram, ChangeKind::Removed, "size = medium".to_string())]);
    assert_eq!(changes(&mut s, &text), [], "drawn and listed again is no change");
}

/// The path of one of a slot's several values reads in a comparison by that value alone, `panes =
/// small`, never by the slot's every value: taking off the path to small reads apart from taking off
/// the one to medium (AR-951).
#[test]
fn a_comparison_names_a_path_by_its_own_value() {
    let (mut s, pkg) = shop();
    let window = id(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Window" }));
    let area = id(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Area" }));
    run(&mut s, "uml.attribute.add", json!({ "class": window, "name": "panes", "type": area, "multiplicity": "*" }));
    let d = diagram(&mut s, &pkg, "Panes", Some(OBJECT_DIAGRAM_TYPE));
    let a_window = id(&mut s, "uml.object.add", json!({ "package": pkg, "classifiers": [window] }));
    let object = |s: &mut Session, name: &str| id(s, "uml.object.add", json!({ "package": pkg, "name": name, "classifiers": [area] }));
    let (medium, small) = (object(&mut s, "medium"), object(&mut s, "small"));
    run(&mut s, "uml.slot.set", json!({ "object": a_window, "feature": "panes", "values": [medium, small] }));
    for (o, x) in [(&a_window, 0), (&medium, 400), (&small, 800)] {
        run(&mut s, "diagram.place", json!({ "diagram": d, "element": o, "x": x, "y": 0 }));
    }
    run(&mut s, "uml.slot.show-path", json!({ "diagram": d, "object": a_window, "feature": "panes", "show": true }));
    let drawn = state(s.doc());
    let to = |s: &Session, named: &str| {
        let st = s.doc();
        let edges = paths_drawn(st, &d);
        edges.into_iter().find(|(_, target)| *target == named).map(|(edge, _)| edge).unwrap()
    };
    for (named, said) in [(&small, "panes = small"), (&medium, "panes = medium")] {
        let edge = to(&s, named);
        run(&mut s, "diagram.disconnect", json!({ "edge": edge }));
        let found = classified(&NOTATIONS, &drawn, &state(s.doc()), |_| {}).unwrap();
        let found: Vec<_> = found.into_iter().map(|f| (f.area, f.kind, f.name.unwrap_or_default())).collect();
        assert_eq!(found, [(Area::Diagram, ChangeKind::Removed, said.to_string())], "the path to {said}");
        s.undo().unwrap();
    }
}

/// Each path `d` draws for a value, by its edge's id and the id of the object at its target.
fn paths_drawn(st: &Store, d: &str) -> Vec<(String, String)> {
    let d = st.by_uuid(Uuid::parse(d).unwrap()).unwrap();
    let element = |o, prop| st.get(o, prop).ok()?.as_ref();
    st.list(d, archforge_diagram::diagram::EDGE)
        .unwrap()
        .iter()
        .filter_map(Value::as_ref)
        .filter(|e| element(*e, archforge_diagram::edge::ELEMENT).is_some_and(|v| st.class_of(v).ok() == Some(archforge_uml::INSTANCE_VALUE)))
        .filter_map(|e| {
            let card = element(e, archforge_diagram::edge::TARGET)?;
            let named = element(card, archforge_diagram::node::ELEMENT)?;
            Some((st.uuid(e).ok()?.to_string(), st.uuid(named).ok()?.to_string()))
        })
        .collect()
}

/// A diagram that shows a value's type, or no longer, reads in a comparison as that diagram's change
/// alone, with the values by their object and attribute, never as a tag's nor the model's (AR-953):
/// as the tag is first made, as it lists another and as it lists none. Opened, the change marks the
/// object's box as changed in the layout, and says that nothing changed in the model. A value set
/// and its type shown are two changes, one of each; one cleared is the model's alone.
#[test]
fn a_comparison_reads_a_values_shown_type_as_the_diagrams_never_a_tags() {
    let (mut s, pkg) = shop();
    let person = id(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Person" }));
    for name in ["age", "height"] {
        run(&mut s, "uml.attribute.add", json!({ "class": person, "name": name, "type": "Integer" }));
    }
    let d = diagram(&mut s, &pkg, "Family", Some(OBJECT_DIAGRAM_TYPE));
    let object = |s: &mut Session, name: &str, x: i32| {
        let o = id(s, "uml.object.add", json!({ "package": pkg, "name": name, "classifiers": [person] }));
        run(s, "uml.slot.set", json!({ "object": o, "feature": "age", "values": ["42"] }));
        let node = id(s, "diagram.place", json!({ "diagram": d, "element": o, "x": x, "y": 0 }));
        (o, node)
    };
    let ((don, box_of_don), (anonymous, _)) = (object(&mut s, "don", 0), object(&mut s, "", 400));
    let show = |s: &mut Session, object: &str, on: bool| {
        run(s, "uml.slot.show-type", json!({ "diagram": d, "object": object, "feature": "age", "show": on }));
    };
    let changes = |s: &mut Session, before: &Rows| {
        let found = classified(&NOTATIONS, before, &state(s.doc()), |_| {}).unwrap();
        assert!(found.iter().all(|f| f.class != archforge_core::TAG), "no tag is listed: {found:?}");
        found.into_iter().map(|f| (f.area, f.kind, f.name.unwrap_or_default(), f.value_types)).collect::<Vec<_>>()
    };
    let only = |shown: &[&str], hidden: &[&str]| {
        let names = |values: &[&str]| values.iter().map(|v| v.to_string()).collect();
        [(Area::Diagram, ChangeKind::Changed, "Family".to_string(), Some(ValueTypes { shown: names(shown), hidden: names(hidden) }))]
    };
    let plain = state(s.doc());
    show(&mut s, &don, true);
    assert_eq!(changes(&mut s, &plain), only(&["don.age"], &[]), "the tag made");
    let typed = state(s.doc());
    show(&mut s, &anonymous, true);
    show(&mut s, &don, false);
    assert_eq!(changes(&mut s, &typed), only(&[": Person.age"], &["don.age"]));
    show(&mut s, &anonymous, false);
    assert_eq!(changes(&mut s, &typed), only(&[], &["don.age"]), "the tag lists nothing");
    assert_eq!(changes(&mut s, &plain), [], "shown and hidden again is no change");

    let uuid = Uuid::parse(&d).unwrap();
    let sides = diagram_sides(&NOTATIONS, &plain, &typed, uuid, |_| {}).unwrap().unwrap();
    let node = Uuid::parse(&box_of_don).unwrap();
    assert_eq!(sides.marks, [(node, ChangeKind::Changed)].into());
    let layout = [Placed { id: node, kind: Placing::Changed, name: Some("don : Person".into()), line: false }];
    assert_eq!((sides.apart.model, sides.apart.layout, sides.apart.itself), (vec![], layout.to_vec(), false));

    let before = state(s.doc());
    run(&mut s, "uml.slot.set", json!({ "object": don, "feature": "height", "values": ["180"] }));
    run(&mut s, "uml.slot.show-type", json!({ "diagram": d, "object": don, "feature": "height", "show": true }));
    let found = changes(&mut s, &before);
    assert!(found.contains(&only(&["don.height"], &[])[0]), "{found:?}");
    assert!(found.iter().any(|f| (f.0, f.1, f.2.as_str()) == (Area::Model, ChangeKind::Added, "height = 180")), "{found:?}");
    let before = state(s.doc());
    run(&mut s, "uml.slot.clear", json!({ "object": don, "feature": "height" }));
    let found = changes(&mut s, &before);
    assert!(found.iter().all(|f| f.3.is_none()), "a value gone is no type hidden: {found:?}");
}

/// An object of three classes that each have an attribute `age` names each with its class, the two of
/// one name in two packages with its package too, and an attribute alone of its name without (AR-953).
#[test]
fn a_comparison_tells_two_attributes_of_one_name_apart() {
    let (mut s, pkg) = shop();
    let d = diagram(&mut s, &pkg, "Family", Some(OBJECT_DIAGRAM_TYPE));
    let mut ages = Vec::new();
    let other = id(&mut s, "uml.package.add", json!({ "parent": pkg, "name": "Other" }));
    let classes = [(&pkg, "Person"), (&other, "Person"), (&pkg, "Wine")].map(|(package, name)| {
        let class = id(&mut s, "uml.class.add", json!({ "package": package, "name": name }));
        ages.push(id(&mut s, "uml.attribute.add", json!({ "class": class, "name": "age", "type": "Integer" })));
        class
    });
    ages.push(id(&mut s, "uml.attribute.add", json!({ "class": classes[0], "name": "height", "type": "Integer" })));
    let don = id(&mut s, "uml.object.add", json!({ "package": pkg, "name": "don", "classifiers": classes }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": don }));
    for feature in &ages {
        run(&mut s, "uml.slot.set", json!({ "object": don, "feature": feature, "values": ["1"] }));
    }
    let before = state(s.doc());
    for feature in &ages {
        run(&mut s, "uml.slot.show-type", json!({ "diagram": d, "object": don, "feature": feature, "show": true }));
    }
    let found = classified(&NOTATIONS, &before, &state(s.doc()), |_| {}).unwrap();
    let shown: Vec<_> = found.iter().filter_map(|f| f.value_types.as_ref()).map(|v| v.shown.clone()).collect();
    let paths = ["don.Other::Person::age", "don.Shop::Person::age", "don.Wine::age", "don.height"];
    assert_eq!(shown, [paths.map(String::from).to_vec()]);
}

/// Two objects without a name read alike, so the type shown for one and no more for the other names
/// each slot by its id (AR-953).
#[test]
fn a_comparison_tells_the_values_of_two_nameless_objects_apart() {
    let (mut s, pkg) = shop();
    let person = id(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Person" }));
    run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "age", "type": "Integer" }));
    let d = diagram(&mut s, &pkg, "Family", Some(OBJECT_DIAGRAM_TYPE));
    let objects = [0, 400].map(|x| {
        let o = id(&mut s, "uml.object.add", json!({ "package": pkg, "name": "", "classifiers": [person] }));
        run(&mut s, "uml.slot.set", json!({ "object": o, "feature": "age", "values": ["1"] }));
        run(&mut s, "diagram.place", json!({ "diagram": d, "element": o, "x": x, "y": 0 }));
        o
    });
    let mut show = |object: &str, on: bool| {
        run(&mut s, "uml.slot.show-type", json!({ "diagram": d, "object": object, "feature": "age", "show": on }));
        state(s.doc())
    };
    let before = show(&objects[0], true);
    show(&objects[0], false);
    let after = show(&objects[1], true);
    let found = classified(&NOTATIONS, &before, &after, |_| {}).unwrap();
    let types = found.iter().find_map(|f| f.value_types.clone()).unwrap();
    let (shown, hidden) = (&types.shown[0], &types.hidden[0]);
    assert!(shown.starts_with(": Person.age ") && hidden.starts_with(": Person.age ") && shown != hidden, "{types:?}");
    // One of them alone changed reads by its id too, as the other is beside it.
    let found = classified(&NOTATIONS, &after, &show(&objects[0], true), |_| {}).unwrap();
    let types = found.iter().find_map(|f| f.value_types.clone()).unwrap();
    assert_eq!(types.shown, [hidden.as_str()]);
}

/// A project whose Model has two tags of one name does not open, so a shown type whose tag's name another
/// tag has is refused and the project opens as before (AR-953).
#[test]
fn a_shown_type_is_refused_where_another_tag_has_its_tags_name() {
    let (mut s, pkg) = shop();
    let person = id(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Person" }));
    run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "age", "type": "Integer" }));
    let d = diagram(&mut s, &pkg, "Family", Some(OBJECT_DIAGRAM_TYPE));
    let don = id(&mut s, "uml.object.add", json!({ "package": pkg, "name": "don", "classifiers": [person] }));
    run(&mut s, "uml.slot.set", json!({ "object": don, "feature": "age", "values": ["42"] }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": don }));
    let (tables, junctions) = NOTATIONS.storage();
    let filed = |tags: usize| {
        let mut st = NOTATIONS.store(ids(1 << 40)).unwrap();
        rows::restore(&mut st, &state(s.doc()), &tables, &junctions).unwrap();
        let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
        let slot = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::SLOT)).unwrap();
        let name = format!("{}.{d}.{}", archforge_uml::slot_types::TAG_MARK, st.uuid(slot).unwrap());
        for _ in 0..tags {
            let t = st.create(archforge_core::TAG).unwrap();
            st.set(t, archforge_core::tag::NAME, Value::str(&name)).unwrap();
            st.push(model, archforge_core::model::TAG, Value::Ref(t)).unwrap();
        }
        state(&st)
    };
    assert!(NOTATIONS.session_from_rows(&filed(2), ids(1 << 41)).is_err(), "two tags of one name");
    let one = filed(1);
    let mut s = NOTATIONS.session_from_rows(&one, ids(1 << 41)).unwrap();
    let refused = s.execute("uml.slot.show-type", &json!({ "diagram": d, "object": don, "feature": "age", "show": true })).unwrap_err();
    assert!(refused.to_string().contains("rename that tag"), "{refused}");
    assert_eq!(state(s.doc()), one);
}

/// A tag with the mark of the shown types that names no diagram and slot sets nothing, so a comparison
/// lists it as it does any tag (AR-953).
#[test]
fn a_comparison_lists_a_marked_tag_that_names_no_slot() {
    let (s, _) = shop();
    let before = state(s.doc());
    let (tables, junctions) = NOTATIONS.storage();
    let mut st = NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut st, &before, &tables, &junctions).unwrap();
    let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
    let t = st.create(archforge_core::TAG).unwrap();
    st.set(t, archforge_core::tag::NAME, Value::str("archforge.slot-types.review")).unwrap();
    st.set(t, archforge_core::tag::VALUE, Value::str(archforge_uml::slot_types::TAG_MARK)).unwrap();
    st.push(model, archforge_core::model::TAG, Value::Ref(t)).unwrap();
    let found = classified(&NOTATIONS, &before, &state(&st), |_| {}).unwrap();
    assert!(found.iter().any(|f| f.class == archforge_core::TAG && f.kind == ChangeKind::Added), "{found:?}");
}

/// A tag of a shown type that another tool renamed is an ordinary tag from then on, so a comparison
/// lists it as added, and as removed the other way round (AR-953).
#[test]
fn a_comparison_lists_a_shown_types_tag_made_an_ordinary_one() {
    let (mut s, pkg) = shop();
    let person = id(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Person" }));
    run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "age", "type": "Integer" }));
    let d = diagram(&mut s, &pkg, "Family", Some(OBJECT_DIAGRAM_TYPE));
    let don = id(&mut s, "uml.object.add", json!({ "package": pkg, "name": "don", "classifiers": [person] }));
    run(&mut s, "uml.slot.set", json!({ "object": don, "feature": "age", "values": ["42"] }));
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": don }));
    run(&mut s, "uml.slot.show-type", json!({ "diagram": d, "object": don, "feature": "age", "show": true }));
    let shown = state(s.doc());
    let (tables, junctions) = NOTATIONS.storage();
    let mut st = NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut st, &shown, &tables, &junctions).unwrap();
    let t = st.alive().find(|t| archforge_uml::slot_types::is_tag(&st, *t)).unwrap();
    st.set(t, archforge_core::tag::NAME, Value::str("mine")).unwrap();
    let renamed = state(&st);
    for (before, after, kind) in [(&shown, &renamed, ChangeKind::Added), (&renamed, &shown, ChangeKind::Removed)] {
        let found = classified(&NOTATIONS, before, after, |_| {}).unwrap();
        let tags: Vec<_> = found.iter().filter(|f| f.class == archforge_core::TAG).map(|f| f.kind).collect();
        assert_eq!(tags, [kind], "{found:?}");
    }
    // Its id taken by an element of another kind, the element is the one change.
    let id = st.uuid(t).unwrap();
    let mut other = NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut other, &shown, &tables, &junctions).unwrap();
    let t2 = other.by_uuid(id).unwrap();
    other.destroy(t2).unwrap();
    let package = other.by_uuid(Uuid::parse(&pkg).unwrap()).unwrap();
    let class = other.create_with_uuid(archforge_uml::CLASS, id).unwrap();
    other.set(class, archforge_uml::named_element::NAME, Value::str("Taker")).unwrap();
    other.push(package, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(class)).unwrap();
    let found = classified(&NOTATIONS, &shown, &state(&other), |_| {}).unwrap();
    let of_id: Vec<_> = found.iter().filter(|f| f.id == id).map(|f| (f.class, f.kind)).collect();
    assert_eq!(of_id, [(archforge_uml::CLASS, ChangeKind::Added)], "{found:?}");
    // Made a diagram type's tag, it is one that keeps a fact about a diagram on both sides.
    st.set(t, archforge_core::tag::NAME, Value::str("archforge.diagram-type.package")).unwrap();
    st.set(t, archforge_core::tag::VALUE, Value::str(archforge_diagram::types::TAG_MARK)).unwrap();
    let found = classified(&NOTATIONS, &shown, &state(&st), |_| {}).unwrap();
    assert!(found.iter().all(|f| f.class != archforge_core::TAG), "{found:?}");
}

/// An element a merge lost leaves the list of a tag that keeps a fact about a diagram, and the project
/// opens. A tag of any other value, or that names no diagram and slot, is not mended: the project is refused for the
/// lost reference (AR-953).
#[test]
fn only_the_tags_of_diagrams_are_mended() {
    let (mut s, pkg) = shop();
    diagram(&mut s, &pkg, "Family", Some(OBJECT_DIAGRAM_TYPE));
    let (tables, junctions) = NOTATIONS.storage();
    let mut filed = NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut filed, &state(s.doc()), &tables, &junctions).unwrap();
    let model = filed.alive().find(|o| filed.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
    let mut tag = |name: &str, value: &str| {
        let t = filed.create(archforge_core::TAG).unwrap();
        filed.set(t, archforge_core::tag::NAME, Value::str(name)).unwrap();
        filed.set(t, archforge_core::tag::VALUE, Value::str(value)).unwrap();
        filed.push(model, archforge_core::model::TAG, Value::Ref(t)).unwrap();
        t
    };
    let review = tag("archforge.review.queue", "archforge.review");
    let unkeyed = tag("archforge.slot-types.review", archforge_uml::slot_types::TAG_MARK);
    let sound = state(&filed);
    let at = junctions.iter().position(|j| j.prop == archforge_core::tag::ELEMENT).unwrap();
    let lost = Cell::Id(Uuid([7; 16]));
    let cases = [(tag_id(&filed, "object").unwrap(), 1, true), (filed.uuid(review).unwrap(), 0, false), (filed.uuid(unkeyed).unwrap(), 0, false)];
    for (tag, place, opens) in cases {
        let mut merged = sound.clone();
        merged.junctions[at].push((tag, place, lost.clone()));
        let opened = NOTATIONS.session_from_rows(&merged, ids(1 << 41));
        assert_eq!(opened.is_ok(), opens);
        if let Ok(opened) = opened {
            assert_eq!(state(opened.doc()), sound, "what was lost is gone, and nothing else");
        }
    }
}

/// A comparison lists a type only where a card shows it on one side: an object placed, given a shown
/// type and taken off again is no change, one placed with its type shown is the placement alone, and
/// an attribute without a type has none to show (AR-953).
#[test]
fn a_comparison_lists_no_shown_type_that_no_card_shows() {
    let (mut s, pkg) = shop();
    let person = id(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Person" }));
    run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "age", "type": "Integer" }));
    run(&mut s, "uml.attribute.add", json!({ "class": person, "name": "note" }));
    let d = diagram(&mut s, &pkg, "Family", Some(OBJECT_DIAGRAM_TYPE));
    let don = id(&mut s, "uml.object.add", json!({ "package": pkg, "name": "don", "classifiers": [person] }));
    for (feature, value) in [("age", "42"), ("note", "tall")] {
        run(&mut s, "uml.slot.set", json!({ "object": don, "feature": feature, "values": [value] }));
    }
    let show = |s: &mut Session, feature: &str| {
        run(s, "uml.slot.show-type", json!({ "diagram": d, "object": don, "feature": feature, "show": true }));
    };
    let changes = |s: &Session, before: &Rows| classified(&NOTATIONS, before, &state(s.doc()), |_| {}).unwrap();
    let bare = state(s.doc());
    let node = id(&mut s, "diagram.place", json!({ "diagram": d, "element": don }));
    let placed = state(s.doc());
    show(&mut s, "note");
    assert_eq!(changes(&s, &placed), [], "an attribute without a type");
    // The attribute given a type, as no command does while a value is set, and the choice taken
    // back: neither side showed a type.
    let chosen = state(s.doc());
    run(&mut s, "uml.slot.show-type", json!({ "diagram": d, "object": don, "feature": "note", "show": false }));
    let (tables, junctions) = NOTATIONS.storage();
    let mut typed = NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut typed, &state(s.doc()), &tables, &junctions).unwrap();
    let named = |st: &Store, name: &str| st.alive().find(|o| archforge_core::name_of(st, *o) == name).unwrap();
    let integer = typed.get(named(&typed, "age"), archforge_uml::typed_element::TYPE).unwrap();
    let note = named(&typed, "note");
    typed.set(note, archforge_uml::typed_element::TYPE, integer).unwrap();
    let found = classified(&NOTATIONS, &chosen, &state(&typed), |_| {}).unwrap();
    assert!(!found.is_empty() && found.iter().all(|f| f.value_types.is_none()), "the attribute's type alone: {found:?}");
    show(&mut s, "note");
    show(&mut s, "age");
    let found = changes(&s, &bare);
    assert!(!found.is_empty() && found.iter().all(|f| f.value_types.is_none()), "the placement alone: {found:?}");
    let carded = state(s.doc());
    run(&mut s, "diagram.unplace", json!({ "nodes": [node] }));
    assert_eq!(changes(&s, &bare), [], "on neither side");
    run(&mut s, "diagram.place", json!({ "diagram": d, "element": don }));
    run(&mut s, "uml.slot.show-type", json!({ "diagram": d, "object": don, "feature": "age", "show": false }));
    let found = changes(&s, &carded);
    assert!(!found.is_empty() && found.iter().all(|f| f.value_types.is_none()), "a card placed anew: {found:?}");
}

/// A diagram's type limits its toolbar, never what it holds (AR-961): `diagram.place`, which an
/// agent's `diagram_place` runs, places a package, a classifier of every kind and an object on a
/// class, a package and an object diagram alike.
#[test]
fn diagram_place_places_every_structure_element_on_every_type() {
    let (mut s, pkg) = shop();
    let elements = [
        id(&mut s, "uml.package.add", json!({ "name": "Billing", "parent": pkg })),
        id(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Order" })),
        id(&mut s, "uml.interface.add", json!({ "package": pkg, "name": "Payable" })),
        id(&mut s, "uml.enumeration.add", json!({ "package": pkg, "name": "Status" })),
        id(&mut s, "uml.data-type.add", json!({ "package": pkg, "name": "Money" })),
        id(&mut s, "uml.primitive-type.add", json!({ "package": pkg, "name": "Sku" })),
        id(&mut s, "uml.object.add", json!({ "package": pkg, "name": "don" })),
    ];
    for ty in STRUCTURE_TYPES {
        let d = diagram(&mut s, &pkg, ty, Some(ty));
        for (i, element) in elements.iter().enumerate() {
            let x = 120 + 260 * i;
            run(&mut s, "diagram.place", json!({ "diagram": d, "element": element, "x": x, "y": 120 }));
        }
        let shown = run(&mut s, "diagram.get", json!({ "diagram": d }));
        let placed: Vec<&str> = shown["nodes"].as_array().unwrap().iter().filter_map(|n| n["element"].as_str()).collect();
        assert_eq!(placed, elements.iter().map(String::as_str).collect::<Vec<_>>(), "{ty}: every element placed");
    }
}

#[test]
fn an_object_diagram_arranges_as_a_graph_and_a_class_diagram_in_layers() {
    let (mut s, pkg) = shop();
    let person = id(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Person" }));
    let next = id(&mut s, "uml.association.add", json!({ "from": person, "to": person, "name": "next" }));
    let objects: Vec<String> =
        (0..60).map(|i| id(&mut s, "uml.object.add", json!({ "package": pkg, "name": format!("p{i}"), "classifiers": [person] }))).collect();
    for pair in objects.windows(2) {
        id(&mut s, "uml.link.add", json!({ "association": next, "ends": [pair[0], pair[1]] }));
    }
    let class = diagram(&mut s, &pkg, "Chain in layers", None);
    let object = diagram(&mut s, &pkg, "Chain as a graph", Some(OBJECT_DIAGRAM_TYPE));
    let extent = |s: &mut Session, d: &str| {
        run(s, "diagram.arrange", json!({ "diagram": d }));
        let nodes = run(s, "diagram.get", json!({ "diagram": d }))["nodes"].as_array().unwrap().clone();
        let f = |n: &Json, k: &str| n[k].as_f64().unwrap();
        let (x0, y0) = nodes.iter().fold((f64::MAX, f64::MAX), |m, n| (m.0.min(f(n, "x")), m.1.min(f(n, "y"))));
        let (x1, y1) = nodes.iter().fold((f64::MIN, f64::MIN), |m, n| (m.0.max(f(n, "x") + f(n, "width")), m.1.max(f(n, "y") + f(n, "height"))));
        (nodes.len(), x1 - x0, y1 - y0)
    };
    for d in [&class, &object] {
        for (i, o) in objects.iter().enumerate() {
            run(&mut s, "diagram.place", json!({ "diagram": d, "element": o, "x": 300 * (i % 6), "y": 200 * (i / 6) }));
        }
        run(&mut s, "diagram.connect-all", json!({ "diagram": d }));
    }
    let (count, width, height) = extent(&mut s, &class);
    assert!(count == 60 && height > 20.0 * width, "the class diagram in one column: {width} wide, {height} tall");
    let (count, width, height) = extent(&mut s, &object);
    assert!(count == 60 && height <= 3.0 * width, "the object diagram in a grid: {width} wide, {height} tall");
    run(&mut s, "diagram.set-type", json!({ "diagram": class, "type": OBJECT_DIAGRAM_TYPE }));
    let (_, width, height) = extent(&mut s, &class);
    assert!(height <= 3.0 * width, "set to the object type, in a grid: {width} wide, {height} tall");
}
