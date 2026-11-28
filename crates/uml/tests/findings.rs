//! UML's one findings source (AR-599): a finding's key is its rule and its sources' UUIDs, whatever
//! their order, repeats or display paths; findings come ordered by owning path, then sources, then
//! rule; two contributors compose, each key once; a source collects once per history and revision.
#![allow(clippy::unwrap_used, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use archforge_engine::Revision;
use archforge_mof::{CompositeSlabs, Store, Uuid};
use archforge_uml::findings::{Contributor, Finding, FindingStatus, Source, collect};
use archforge_uml::{CLASS, PACKAGE};

/// A UUID whose bytes are all `n`.
fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

/// A finding of `rule` about the sources `subjects`, at the display path `path`.
fn finding(rule: &'static str, status: FindingStatus, subjects: &[u8], path: &str) -> Finding {
    let subjects = subjects.iter().map(|n| id(*n)).collect();
    Finding { rule, status, subjects, paths: Box::new([path.into()]) }
}

/// An empty store of the core, the diagrams and UML.
fn bare() -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), Box::new(|| Uuid([0; 16])))
}

/// A store holding a package under `[n; 16]` for each of `packages` and a class for each of `classes`.
fn store(packages: &[u8], classes: &[u8]) -> Store {
    let mut st = bare();
    for (class, n) in packages.iter().map(|n| (PACKAGE, n)).chain(classes.iter().map(|n| (CLASS, n))) {
        st.create_with_uuid(class, id(*n)).unwrap();
    }
    st
}

/// One finding of `rule` for each live object of `class`, at the path "P<first byte>", last id first.
fn each(store: &Store, class: archforge_mof::ClassId, rule: &'static str, status: FindingStatus) -> Vec<Finding> {
    let found = store.alive().filter(|o| store.class_of(*o).ok() == Some(class)).map(|o| store.uuid(o).unwrap());
    let mut out: Vec<Finding> = found.map(|u| finding(rule, status, &[u.0[0]], &format!("P{}", u.0[0]))).collect();
    out.sort_by_key(|f| std::cmp::Reverse(f.subjects[0]));
    out
}

/// A violation for each package.
fn packages(store: &Store) -> Vec<Finding> {
    each(store, PACKAGE, "test.package", FindingStatus::Violation)
}

/// An unresolved finding for each class.
fn classes(store: &Store) -> Vec<Finding> {
    each(store, CLASS, "test.class", FindingStatus::Unresolved)
}

/// The packages' findings again, as diagnostics under another path: the same keys.
fn packages_again(store: &Store) -> Vec<Finding> {
    let again = |f: Finding| Finding { status: FindingStatus::Diagnostic, paths: Box::new(["Elsewhere".into()]), ..f };
    packages(store).into_iter().map(again).collect()
}

/// The order and the keys: owning path first, then the sources as named, then the rule; a key
/// takes the rule and the sorted, unique sources, never the paths or the order they were named in.
#[test]
fn findings_come_in_a_stable_order_keyed_by_rule_and_sources() {
    fn shuffled(_: &Store) -> Vec<Finding> {
        vec![
            finding("b.rule", FindingStatus::Violation, &[2], "Sales"),
            finding("a.rule", FindingStatus::Diagnostic, &[3], "Commerce::Sales"),
            finding("a.rule", FindingStatus::Unresolved, &[2], "Sales"),
            finding("a.rule", FindingStatus::Violation, &[1, 4], "Sales"),
        ]
    }
    let order = |found: Vec<Finding>| found.iter().map(|f| (f.paths[0].to_string(), f.subjects[0].0[0], f.rule)).collect::<Vec<_>>();
    let expected =
        [("Commerce::Sales".into(), 3, "a.rule"), ("Sales".into(), 1, "a.rule"), ("Sales".into(), 2, "a.rule"), ("Sales".into(), 2, "b.rule")];
    assert_eq!(order(collect(&bare(), &[shuffled])), expected);
    let key = finding("a.rule", FindingStatus::Violation, &[5, 4, 5], "Sales").key();
    assert_eq!(key, ("a.rule", vec![id(4), id(5)]), "sources sorted, each once");
    assert_eq!(finding("a.rule", FindingStatus::Unresolved, &[4, 5], "Commerce::Sales").key(), key, "status and paths take no part");
    assert_ne!(finding("b.rule", FindingStatus::Violation, &[4, 5], "Sales").key(), key, "the rule does");
}

/// Two contributors' findings come together in the one order, whichever is asked first, and a key
/// two contributors give is kept once, the earlier contributor's.
#[test]
fn two_contributors_compose() {
    let st = store(&[1, 3], &[2]);
    let both = collect(&st, &[packages, classes]);
    let rules = both.iter().map(|f| (f.paths[0].to_string(), f.rule)).collect::<Vec<_>>();
    assert_eq!(rules, [("P1".into(), "test.package"), ("P2".into(), "test.class"), ("P3".into(), "test.package")]);
    assert_eq!(collect(&st, &[classes, packages]), both, "the order does not depend on which contributor is asked first");
    assert_eq!(collect(&st, &[packages, classes, packages_again]), both, "a key given again is kept once");
    let first = collect(&st, &[packages_again, packages]);
    assert!(first.len() == 2 && first.iter().all(|f| f.status == FindingStatus::Diagnostic), "the earlier contributor's");
}

/// How many times [`counted`] was asked.
static ASKED: AtomicUsize = AtomicUsize::new(0);

/// The packages' findings, counting each time it is asked.
fn counted(store: &Store) -> Vec<Finding> {
    ASKED.fetch_add(1, Ordering::SeqCst);
    packages(store)
}

/// A source asked again at the same history and revision hands back what it collected without
/// asking its contributors; another revision, or the same number in another history, collects anew.
#[test]
fn a_source_collects_once_per_history_and_revision() {
    const COUNTED: &[Contributor] = &[counted];
    let (mut source, mut st) = (Source::with(COUNTED), store(&[1], &[]));
    let at = |history, revision| Revision { history, revision };
    let first = source.at(&st, at(1, 1));
    assert!(Arc::ptr_eq(&first, &source.at(&st, at(1, 1))), "the same findings handed back");
    assert_eq!((first.len(), ASKED.load(Ordering::SeqCst)), (1, 1), "collected once");
    st.create_with_uuid(PACKAGE, id(2)).unwrap();
    assert_eq!((source.at(&st, at(1, 2)).len(), ASKED.load(Ordering::SeqCst)), (2, 2), "a change collects anew");
    source.at(&st, at(2, 2));
    assert_eq!(ASKED.load(Ordering::SeqCst), 3, "the same revision number in another history is another revision");
}
