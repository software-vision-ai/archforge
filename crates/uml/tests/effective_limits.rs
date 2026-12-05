//! Result caps (398-H): an effective result's records, edges and accounted bytes, and the request's
//! units of work, are counted over the whole result once it is resolved. Each at one below its cap
//! fails with the resource, the exact count and the cap, and gives no result; at the cap and one
//! above it the result is whole. The counts are those of a small package: its own classes, a typed
//! attribute and a generalization, and the same reached by an import, whose route and carriers are
//! provenance edges too. A longer package name adds its length to every path the result holds.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::effective::{EffectiveResult, Inspected, ResolveError, ResultContext, resolve};
use archforge_uml::limits::{Budget, LimitReached, Limits, Resource, Stopped};
use archforge_uml::{
    CLASS, GENERALIZATION, PACKAGE, PACKAGE_IMPORT, PROPERTY, VisibilityKind, class, classifier, generalization, named_element, namespace, package,
    package_import, packageable_element, typed_element,
};

/// A UUID whose bytes are all `n`.
fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

/// An empty store of the core, the diagrams and UML.
fn store() -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), Box::new(|| Uuid([0; 16])))
}

/// A public element `[n; 16]` of `kind` named `name`, held by `owner` under `prop`.
fn element(st: &mut Store, kind: ClassId, n: u8, name: &str, (owner, prop): (Obj, archforge_mof::PropId)) -> Obj {
    let e = st.create_with_uuid(kind, id(n)).unwrap();
    st.set(e, named_element::NAME, Value::str(name)).unwrap();
    st.push(owner, prop, Value::Ref(e)).unwrap();
    if kind != PROPERTY {
        st.set(e, packageable_element::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    }
    e
}

/// The package `[1; 16]` named `name` holding A `[2; 16]` and B `[3; 16]`, A's attribute a `[4; 16]`
/// typed by B and A's generalization `[5; 16]` to B; and Q `[10; 16]`, which imports it publicly by
/// `[11; 16]`.
fn model(name: &str) -> Store {
    let mut st = store();
    let p = st.create_with_uuid(PACKAGE, id(1)).unwrap();
    st.set(p, named_element::NAME, Value::str(name)).unwrap();
    let a = element(&mut st, CLASS, 2, "A", (p, package::PACKAGED_ELEMENT));
    let b = element(&mut st, CLASS, 3, "B", (p, package::PACKAGED_ELEMENT));
    let attribute = element(&mut st, PROPERTY, 4, "a", (a, class::OWNED_ATTRIBUTE));
    st.set(attribute, typed_element::TYPE, Value::Ref(b)).unwrap();
    let g = st.create_with_uuid(GENERALIZATION, id(5)).unwrap();
    st.set(g, generalization::GENERAL, Value::Ref(b)).unwrap();
    st.push(a, classifier::GENERALIZATION, Value::Ref(g)).unwrap();
    let q = st.create_with_uuid(PACKAGE, id(10)).unwrap();
    st.set(q, named_element::NAME, Value::str("Q")).unwrap();
    let import = st.create_with_uuid(PACKAGE_IMPORT, id(11)).unwrap();
    st.set(import, package_import::IMPORTED_PACKAGE, Value::Ref(p)).unwrap();
    st.set(import, package_import::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    st.push(q, namespace::PACKAGE_IMPORT, Value::Ref(import)).unwrap();
    st
}

/// The context of the package `[n; 16]` at one working revision.
fn at(n: u8) -> ResultContext {
    ResultContext { project: id(99), inspected: Inspected::Working { history: 1, revision: 1 }, package: id(n) }
}

/// The package `[n; 16]` of `st` resolved under `limits`, out of their work.
fn under(st: &Store, n: u8, limits: &Limits) -> Result<EffectiveResult, ResolveError> {
    let flag = std::sync::atomic::AtomicBool::new(false);
    resolve(st, &at(n), limits, &mut Budget::cancellable(limits, &flag))
}

/// The design's limits with `resource` capped at `cap`.
fn capped(resource: Resource, cap: u64) -> Limits {
    let mut limits = Limits::DESIGN;
    match resource {
        Resource::ResultRecords => limits.result_records = cap,
        Resource::ResultEdges => limits.result_edges = cap,
        Resource::ResultBytes => limits.result_bytes = cap,
        Resource::Work => limits.work = cap,
        other => panic!("no result cap: {other:?}"),
    }
    limits
}

/// `count` of `resource` in the package `[n; 16]`: one below the cap fails with the count and the
/// cap and no result, every time; at the cap and one above, the whole result.
fn boundaries(st: &Store, n: u8, resource: Resource, count: u64) {
    let whole = under(st, n, &Limits::DESIGN).unwrap();
    let below = capped(resource, count - 1);
    let refused = Err(ResolveError::Stopped(Stopped::Limit(LimitReached { resource, attempted: count, cap: count - 1 })));
    assert_eq!(under(st, n, &below), refused, "{resource:?} one below the cap");
    assert_eq!(under(st, n, &below), refused, "{resource:?} fails the same way again");
    for cap in [count, count + 1] {
        assert_eq!(under(st, n, &capped(resource, cap)).as_ref(), Ok(&whole), "{resource:?} capped at {cap} of {count}");
    }
}

/// The package's own result holds four records, A, B, a and the generalization, and seven edges:
/// the generalization's two ends, a's type and one contribution for each record.
#[test]
fn the_own_records_and_edges_at_their_caps() {
    let st = model("P");
    boundaries(&st, 1, Resource::ResultRecords, 4);
    boundaries(&st, 1, Resource::ResultEdges, 7);
}

/// Q's result holds the same four records by its import, and ten edges: the seven above, the import's
/// route edge, and the import as the carrier of each of the root records A and B.
#[test]
fn an_imports_route_and_carriers_are_edges() {
    let st = model("P");
    boundaries(&st, 10, Resource::ResultRecords, 4);
    boundaries(&st, 10, Resource::ResultEdges, 10);
}

/// The accounted bytes and the units of work, at the counts the resolved result and its budget give.
#[test]
fn the_bytes_and_the_work_at_their_caps() {
    let st = model("P");
    for n in [1, 10] {
        let bytes = under(&st, n, &Limits::DESIGN).unwrap().accounted_bytes();
        boundaries(&st, n, Resource::ResultBytes, u64::try_from(bytes).unwrap());
        let mut budget = Budget::new();
        resolve(&st, &at(n), &Limits::DESIGN, &mut budget).unwrap();
        boundaries(&st, n, Resource::Work, budget.spent());
    }
}

/// Paths are accounted bytes: the package named PP instead of P lengthens eight paths by one byte,
/// the result's own, the records' three (A's, B's and a's holder's) and the four contributions', so
/// the cap of P's result refuses PP's with exactly eight bytes more.
#[test]
fn a_longer_path_passes_the_byte_cap() {
    let bytes = under(&model("P"), 1, &Limits::DESIGN).unwrap().accounted_bytes();
    let cap = u64::try_from(bytes).unwrap();
    let refused = under(&model("PP"), 1, &capped(Resource::ResultBytes, cap));
    let limit = LimitReached { resource: Resource::ResultBytes, attempted: cap + 8, cap };
    assert_eq!(refused, Err(ResolveError::Stopped(Stopped::Limit(limit))));
}
