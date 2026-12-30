use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;

use archforge_mof::Uuid;
use archforge_uml::effective::{
    Completeness, Contribution, EffectiveResult, End, Header, Inspected, Keys, LocalKey, Origins, Path, Provenance, Record, Relationship,
    ResultContext, ResultKey, Role, RouteEdge, RouteKind, SourceRef, Status, counterpart,
};
use archforge_uml::findings::{Finding, FindingStatus, Site};
use archforge_uml::{CLASS, OPERATION, PROPERTY};

macro_rules! implements {
    ($kind:ty: $($wanted:tt)+) => {{
        #[allow(dead_code)]
        struct Asked<T>(std::marker::PhantomData<T>);
        #[allow(dead_code)]
        trait Otherwise {
            fn answer() -> bool {
                false
            }
        }
        impl<T> Otherwise for Asked<T> {}
        #[allow(dead_code)]
        impl<T: $($wanted)+> Asked<T> {
            fn answer() -> bool {
                true
            }
        }
        Asked::<$kind>::answer()
    }};
}

fn at(shown: &str) -> Path {
    shown.split("::").collect()
}

fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

fn class(sources: &[u8]) -> Arc<LocalKey> {
    Arc::new(LocalKey::new(Role::Element, CLASS, None, sources.iter().map(|n| id(*n))))
}

#[derive(Default)]
struct Collide;

impl Hasher for Collide {
    fn finish(&self) -> u64 {
        7
    }
    fn write(&mut self, _: &[u8]) {}
}

fn working(history: u64, revision: u64) -> ResultContext {
    ResultContext { project: id(1), inspected: Inspected::Working { history, revision }, package: id(2) }
}

fn result(elements: &[(&Arc<LocalKey>, &str)]) -> EffectiveResult {
    let origins = Origins { local: true, ..Origins::default() };
    let element =
        |(key, path): &(&Arc<LocalKey>, &str)| Record { key: Arc::clone(key), names: ["Order".into()].into(), path: at(path), origins, ty: None };
    EffectiveResult {
        header: Header { context: working(1, 1), completeness: Completeness::Whole, status: Status::NotChecked, path: at("Sales") },
        elements: elements.iter().map(element).collect(),
        members: Vec::new(),
        relationships: Vec::new(),
        provenance: Provenance::default(),
        findings: Vec::new(),
        unresolved_paths: Vec::new(),
    }
}

#[test]
fn the_whole_tuple_decides_even_when_every_hash_collides() {
    let member = |role, metatype, parent: Option<&Arc<LocalKey>>, sources: &[u8]| {
        LocalKey::new(role, metatype, parent.cloned(), sources.iter().map(|n| id(*n)))
    };
    let (order, invoice) = (class(&[10]), class(&[11]));
    let keys = [
        member(Role::Member, PROPERTY, Some(&order), &[20]),
        member(Role::End, PROPERTY, Some(&order), &[20]),
        member(Role::Member, OPERATION, Some(&order), &[20]),
        member(Role::Member, PROPERTY, Some(&invoice), &[20]),
        member(Role::Member, PROPERTY, None, &[20]),
        member(Role::Member, PROPERTY, Some(&order), &[21]),
        member(Role::Member, PROPERTY, Some(&order), &[20, 21]),
    ];
    let mut table: HashMap<LocalKey, usize, BuildHasherDefault<Collide>> = HashMap::default();
    for (at, key) in keys.iter().enumerate() {
        assert_eq!(table.insert(key.clone(), at), None, "key {at} was taken for another");
    }
    assert!(keys.iter().enumerate().all(|(at, key)| table.get(key) == Some(&at)));
    assert_eq!(table.get(&member(Role::Member, PROPERTY, Some(&class(&[10])), &[20])), Some(&0), "an equal key built again");
    let shuffled = member(Role::Member, PROPERTY, Some(&order), &[21, 20, 21, 20]);
    assert_eq!((&shuffled, shuffled.sources()), (&keys[6], &[id(20), id(21)][..]), "source order and repeats leave the key alone");
}

#[test]
fn the_context_is_part_of_a_result_key() {
    let key = |context| ResultKey { context, local: class(&[10]) };
    assert_eq!(key(working(1, 5)), key(working(1, 5)));
    assert_ne!(key(working(1, 5)), key(working(2, 5)), "a revision number from another history is another revision");
    assert_ne!(key(working(1, 5)), key(working(1, 6)));
    assert_ne!(key(working(1, 5)), key(ResultContext { package: id(3), ..working(1, 5) }));
    let version = |commit: &str| ResultContext { inspected: Inspected::Version { commit: commit.into() }, ..working(1, 5) };
    assert_ne!(key(version("abc")), key(version("abd")));
}

#[test]
fn a_counterpart_is_the_one_match_or_none() {
    let (order, invoice) = (class(&[10]), class(&[11]));
    let moved = result(&[(&invoice, "Sales"), (&class(&[10]), "Commerce::Sales")]);
    assert_eq!(counterpart(&order, &moved), Some(&moved.elements[1].key), "display paths take no part in the key");
    assert_eq!(counterpart(&order, &result(&[(&invoice, "Sales")])), None, "no result has its sources");
    assert_eq!(counterpart(&order, &result(&[(&class(&[10, 12]), "Sales")])), None, "a grown source set is another result");
    assert_eq!(counterpart(&order, &result(&[(&order, "Sales"), (&class(&[10]), "Shared")])), None, "two matches");
    let (mut held, line) = (result(&[(&invoice, "Sales")]), class(&[13]));
    held.members.push(Record { key: Arc::clone(&order), ..held.elements[0].clone() });
    held.relationships.push(Relationship { key: Arc::clone(&line), ends: Box::new([]), origins: Origins::default() });
    assert_eq!((counterpart(&order, &held), counterpart(&line, &held)), (Some(&order), Some(&line)), "members and relationships");
}

#[test]
fn accounted_bytes_count_every_string_and_each_key_once() {
    let base = result(&[(&class(&[10]), "Sales")]);
    let mut longer = base.clone();
    longer.elements[0].path = at("Commerce::Sales");
    longer.header.path = at("Commerce::Sales");
    longer.elements[0].names = ["Order line".into(), "Line".into()].into();
    longer.elements[0].key = class(&[10, 11, 12]);
    longer.members.push(base.elements[0].clone());
    let commit = || Inspected::Version { commit: "abcd".into() };
    longer.header.context.inspected = commit();
    let source = SourceRef { source: id(10), package: id(2), inspected: commit(), route: None, path: at("Sales::Order") };
    let under = |parent, n| Arc::new(LocalKey::new(Role::Member, PROPERTY, Some(parent), [id(n)]));
    longer.provenance.contributions.push(Contribution { result: under(under(class(&[15]), 16), 17), source });
    let ends = Box::new([End::Result(Arc::clone(&base.elements[0].key)), End::Result(class(&[18])), End::Outside(id(19))]);
    longer.relationships.push(Relationship { key: class(&[13]), ends, origins: Origins::default() });
    longer.provenance.routes.push(RouteEdge { relationship: id(14), kind: RouteKind::Import, from: id(2), to: id(3) });
    let paths: Box<[Site]> = Box::new([at("Sales").into(), at("Shared::Order").into()]);
    longer.findings.push(Finding {
        rule: "ns.shadowing",
        status: FindingStatus::Diagnostic,
        subjects: Box::new([id(10), id(19)]),
        paths,
        inspected: commit(),
    });
    let name = size_of::<Box<str>>();
    let paths = 2 * (name + 8) + (2 * name + 10);
    let found = 5 + 6 + 5 + 3 * name;
    let (strings, sources, one) = (paths + 5 + 4 + 4 + found + 4, 4 * size_of::<Uuid>(), class(&[10]).accounted_bytes());
    let records = size_of::<Record>() + 5 + (name + 5) + size_of::<Contribution>() + size_of::<RouteEdge>() + size_of::<Relationship>();
    let records = records + size_of::<Finding>() + 2 * size_of::<Site>();
    let records = records + 4 + 2 * size_of::<Box<str>>();
    assert_eq!(longer.accounted_bytes(), base.accounted_bytes() + strings + sources + records + 6 * one + 3 * size_of::<End>());
}

#[test]
fn a_key_table_makes_each_key_once() {
    let mut keys = Keys::default();
    let order = keys.key(Role::Element, CLASS, None, [id(2), id(1)]);
    let again = keys.key(Role::Element, CLASS, None, [id(1), id(2), id(1)]);
    assert!(Arc::ptr_eq(&order, &again));
    let line = keys.key(Role::Member, PROPERTY, Some(&order), [id(3)]);
    assert!(Arc::ptr_eq(&line, &keys.key(Role::Member, PROPERTY, Some(&again), [id(3)])));
    let other = keys.key(Role::Element, CLASS, None, [id(1)]);
    let elsewhere = keys.key(Role::Member, PROPERTY, Some(&other), [id(3)]);
    assert!(!Arc::ptr_eq(&line, &elsewhere));
    assert_ne!(*line, *elsewhere);
    assert!(!Arc::ptr_eq(&order, &keys.key(Role::Relationship, CLASS, None, [id(1), id(2)])));
    assert_eq!(*line, LocalKey::new(Role::Member, PROPERTY, Some(class(&[1, 2])), [id(3)]));
}

#[test]
fn a_result_key_gives_its_local_key() {
    let key = ResultKey { context: working(1, 5), local: class(&[10]) };
    let local: Arc<LocalKey> = key.local;
    assert_eq!(local, class(&[10]));
}

#[test]
fn a_result_key_does_not_become_an_id() {
    assert!(implements!(ResultKey: Into<ResultKey>));
    assert!(!implements!(ResultKey: Into<Uuid>));
}

#[test]
fn a_result_key_does_not_become_an_object() {
    assert!(implements!(ResultKey: Into<ResultKey>));
    assert!(!implements!(ResultKey: Into<archforge_mof::Obj>));
}
