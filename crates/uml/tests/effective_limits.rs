#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::effective::{EffectiveResult, Inspected, ResolveError, ResultContext, resolve};
use archforge_uml::limits::{Budget, LimitReached, Limits, Resource, Stopped};
use archforge_uml::{
    CLASS, GENERALIZATION, PACKAGE, PACKAGE_IMPORT, PROPERTY, VisibilityKind, class, classifier, generalization, named_element, namespace, package,
    package_import, packageable_element, typed_element,
};

fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

fn store() -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), Box::new(|| Uuid([0; 16])))
}

fn element(st: &mut Store, kind: ClassId, n: u8, name: &str, (owner, prop): (Obj, archforge_mof::PropId)) -> Obj {
    let e = st.create_with_uuid(kind, id(n)).unwrap();
    st.set(e, named_element::NAME, Value::str(name)).unwrap();
    st.push(owner, prop, Value::Ref(e)).unwrap();
    if kind != PROPERTY {
        st.set(e, packageable_element::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    }
    e
}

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

fn at(n: u8) -> ResultContext {
    ResultContext { project: id(99), inspected: Inspected::Working { history: 1, revision: 1 }, package: id(n) }
}

fn under(st: &Store, n: u8, limits: &Limits) -> Result<EffectiveResult, ResolveError> {
    let flag = std::sync::atomic::AtomicBool::new(false);
    resolve(st, &at(n), limits, &mut Budget::cancellable(limits, &flag))
}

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

#[test]
fn the_own_records_and_edges_at_their_caps() {
    let st = model("P");
    boundaries(&st, 1, Resource::ResultRecords, 4);
    boundaries(&st, 1, Resource::ResultEdges, 7);
}

#[test]
fn an_imports_route_and_carriers_are_edges() {
    let st = model("P");
    boundaries(&st, 10, Resource::ResultRecords, 4);
    boundaries(&st, 10, Resource::ResultEdges, 10);
}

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

#[test]
fn a_longer_path_passes_the_byte_cap() {
    let bytes = under(&model("P"), 1, &Limits::DESIGN).unwrap().accounted_bytes();
    let cap = u64::try_from(bytes).unwrap();
    let refused = under(&model("PP"), 1, &capped(Resource::ResultBytes, cap));
    let limit = LimitReached { resource: Resource::ResultBytes, attempted: cap + 8, cap };
    assert_eq!(refused, Err(ResolveError::Stopped(Stopped::Limit(limit))));
}
