//! A comparison of two states tells an object from a stereotype application, the two
//! InstanceSpecifications a model holds besides literals (AR-950). The model's own reads of the
//! two are tested beside it, in `crates/uml/tests/object_leaks.rs`.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_mof::rows::{self, Rows};
use archforge_mof::{Store, Uuid, Value};
use archforge_notations::differences::{ChangeKind, classified};
use archforge_notations::{NOTATIONS, Session};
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

fn run(s: &mut Session, command: &str, params: Json) -> String {
    let value = s.execute(command, &params).unwrap_or_else(|e| panic!("{command} {params}: {e}")).value;
    value["id"].as_str().unwrap_or_default().to_string()
}

fn state(st: &Store) -> Rows {
    let (tables, junctions) = NOTATIONS.storage();
    rows::snapshot(st, &tables, &junctions).unwrap()
}

/// Applying «Entity» to Person and adding the object alice : Person are told apart in the list of
/// changes. Alice goes by her header, `alice : Person`. The application is named by its
/// stereotype and its element, `«Entity» on Person` (UML §12.3.4), and is never one more unnamed
/// InstanceSpecification beside alice, which a view words by its class alone and so would read as
/// an object.
#[test]
fn a_comparison_tells_a_stereotype_application_from_an_object() {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let commerce = run(&mut s, "uml.package.add", json!({ "name": "Commerce" }));
    let person = run(&mut s, "uml.class.add", json!({ "package": commerce, "name": "Person" }));
    let persistence = run(&mut s, "uml.profile.add", json!({ "name": "Persistence" }));
    let entity = run(&mut s, "uml.stereotype.add", json!({ "profile": persistence, "name": "Entity", "extends": ["Class"] }));
    run(&mut s, "uml.profile.apply", json!({ "package": commerce, "profile": persistence }));
    let before = state(s.doc());
    let application = run(&mut s, "uml.stereotype.apply", json!({ "element": person, "stereotype": entity }));
    let (tables, junctions) = NOTATIONS.storage();
    let mut st = NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut st, &state(s.doc()), &tables, &junctions).unwrap();
    let alice = st.create(archforge_uml::INSTANCE_SPECIFICATION).unwrap();
    st.set(alice, archforge_uml::named_element::NAME, Value::str("alice")).unwrap();
    let p = st.by_uuid(Uuid::parse(&person).unwrap()).unwrap();
    st.push(alice, archforge_uml::instance_specification::CLASSIFIER, Value::Ref(p)).unwrap();
    let pkg = st.by_uuid(Uuid::parse(&commerce).unwrap()).unwrap();
    st.push(pkg, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(alice)).unwrap();
    let alice = st.uuid(alice).unwrap().to_string();
    let found = classified(&NOTATIONS, &before, &state(&st), |_| {}).unwrap();
    let about = |id: &str| found.iter().find(|d| d.id.to_string() == id).cloned();
    let object = about(&alice).expect("alice is listed");
    assert_eq!(
        (object.class, object.kind, object.name.as_deref()),
        (archforge_uml::INSTANCE_SPECIFICATION, ChangeKind::Added, Some("alice : Person"))
    );
    let applied = about(&application).expect("the application is listed");
    assert_eq!((applied.kind, applied.name.as_deref()), (ChangeKind::Added, Some("«Entity» on Person")), "{applied:?}");
}
