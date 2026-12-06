//! Effective resolution end to end (AR-678), over one model that joins an import cycle and a merge
//! diamond: Sales and Billing import each other, Sales merges Base and Extra, and both merge Core.
//! Built in several insertion orders, every package's result is the same, keys and provenance
//! included. Built through commands with a diagram, resolving every package leaves the objects, their
//! ids, the layout, the revision, the undo history and the stored rows as they were, and the project
//! saved to rows and reopened gives the same results.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::ProjectView;
use archforge_engine::{Options, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::effective::{EffectiveResult, Inspected, Origins, ResultContext, pages, resolve};
use archforge_uml::limits::{Budget, Limits};
use archforge_uml::{
    ALONE, CLASS, PACKAGE, PACKAGE_IMPORT, PACKAGE_MERGE, PROPERTY, STRUCTURE_DIAGRAM, VisibilityKind, class, named_element, namespace, package,
    package_import, package_merge, packageable_element, registry,
};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

/// A UUID whose bytes are all `n`.
fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

/// An empty store of the core, the diagrams and UML, its new ids counted on from `n`.
fn store(mut n: u64) -> Store {
    let ids = Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    });
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), ids)
}

/// An object `[n; 16]` of `kind`, named `name` when given, held by `owner` under `prop` when given.
fn object(st: &mut Store, kind: archforge_mof::ClassId, n: u8, name: Option<&str>, owner: Option<(u8, archforge_mof::PropId)>) -> Obj {
    let o = st.create_with_uuid(kind, id(n)).unwrap();
    if let Some(name) = name {
        st.set(o, named_element::NAME, Value::str(name)).unwrap();
    }
    let visibility = if kind == PACKAGE_IMPORT { package_import::VISIBILITY } else { packageable_element::VISIBILITY };
    if kind != PROPERTY {
        st.set(o, visibility, Value::Enum(VisibilityKind::Public.index())).unwrap();
    }
    if let Some((owner, prop)) = owner {
        let owner = st.by_uuid(id(owner)).unwrap();
        st.push(owner, prop, Value::Ref(o)).unwrap();
    }
    o
}

/// One step of building the model: a class with one attribute, or an import or a merge between
/// two packages, by their numbers.
#[derive(Clone, Copy)]
enum Step {
    Class { n: u8, name: &'static str, owner: u8, attribute: &'static str },
    Import { n: u8, from: u8, to: u8 },
    Merge { n: u8, receiving: u8, merged: u8 },
}

/// The packages: Sales 1, Billing 2, Base 3, Extra 4 and Core 5.
const PACKAGES: [(u8, &str); 5] = [(1, "Sales"), (2, "Billing"), (3, "Base"), (4, "Extra"), (5, "Core")];

/// Sales, Base, Extra and Core each own an Order with an attribute of its own and Billing an
/// Invoice; Sales imports Billing (60), which imports Sales (61); Sales merges Base (70) and Extra
/// (71), which both merge Core (72, 73).
const STEPS: [Step; 11] = [
    Step::Class { n: 10, name: "Order", owner: 1, attribute: "id" },
    Step::Class { n: 20, name: "Order", owner: 3, attribute: "base" },
    Step::Class { n: 30, name: "Order", owner: 4, attribute: "extra" },
    Step::Class { n: 40, name: "Order", owner: 5, attribute: "core" },
    Step::Class { n: 50, name: "Invoice", owner: 2, attribute: "total" },
    Step::Import { n: 60, from: 1, to: 2 },
    Step::Import { n: 61, from: 2, to: 1 },
    Step::Merge { n: 70, receiving: 1, merged: 3 },
    Step::Merge { n: 71, receiving: 1, merged: 4 },
    Step::Merge { n: 72, receiving: 3, merged: 5 },
    Step::Merge { n: 73, receiving: 4, merged: 5 },
];

/// The model built with the packages and then the steps taken in the order `order` gives.
fn built(packages: &[usize], order: &[usize]) -> Store {
    let mut st = store(0);
    for &i in packages {
        let (n, name) = PACKAGES[i];
        object(&mut st, PACKAGE, n, Some(name), None);
    }
    for &i in order {
        match STEPS[i] {
            Step::Class { n, name, owner, attribute } => {
                object(&mut st, CLASS, n, Some(name), Some((owner, package::PACKAGED_ELEMENT)));
                object(&mut st, PROPERTY, n + 1, Some(attribute), Some((n, class::OWNED_ATTRIBUTE)));
            }
            Step::Import { n, from, to } => {
                let i = object(&mut st, PACKAGE_IMPORT, n, None, Some((from, namespace::PACKAGE_IMPORT)));
                st.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(st.by_uuid(id(to)).unwrap())).unwrap();
            }
            Step::Merge { n, receiving, merged } => {
                let m = st.create_with_uuid(PACKAGE_MERGE, id(n)).unwrap();
                st.set(m, package_merge::MERGED_PACKAGE, Value::Ref(st.by_uuid(id(merged)).unwrap())).unwrap();
                st.push(st.by_uuid(id(receiving)).unwrap(), package::PACKAGE_MERGE, Value::Ref(m)).unwrap();
            }
        }
    }
    st
}

/// The context of the package `package` in project 1 at revision 1 of history 1.
fn at(package: Uuid) -> ResultContext {
    ResultContext { project: id(1), inspected: Inspected::Working { history: 1, revision: 1 }, package }
}

/// The result of `package` in `st` with an unlimited budget.
fn of(st: &Store, package: Uuid) -> EffectiveResult {
    resolve(st, &at(package), &Limits::DESIGN, &mut Budget::new()).unwrap()
}

/// The routes the sources of `result`'s member named `name` page.
fn routes(result: &EffectiveResult, name: &str) -> Vec<Vec<Uuid>> {
    let record = result.members.iter().chain(&result.elements).find(|r| r.names[0].as_ref() == name).unwrap();
    let paged = pages::sources(result, 7, &record.key, None, 100, &mut Budget::new()).unwrap();
    paged.entries.iter().map(|r| r.route.clone()).collect()
}

/// Sales's Order is one record of its own Order and the three merged ones, Core's `core` once with
/// a route through each side of the diamond; Invoice comes by the import, and no route returns to
/// Sales through the cycle. Billing sees Sales's merged Order by its import. Built with the packages,
/// the classes, the imports and the merges in other orders, every package's result is the same.
#[test]
fn a_cycle_of_imports_over_a_merge_diamond_resolves_the_same_in_every_insertion_order() {
    let all: Vec<usize> = (0..STEPS.len()).collect();
    let first = built(&[0, 1, 2, 3, 4], &all);
    let sales = of(&first, id(1));
    let elements: Vec<_> = sales.elements.iter().map(|r| (r.names[0].to_string(), r.origins, r.key.sources().to_vec())).collect();
    let (merged, imported) = (Origins { local: true, merged: true, ..Origins::default() }, Origins { imported: true, ..Origins::default() });
    assert_eq!(elements, [("Order".into(), merged, vec![id(10), id(20), id(30), id(40)]), ("Invoice".into(), imported, vec![id(50)])]);
    assert_eq!(routes(&sales, "core"), [vec![id(70), id(72)], vec![id(71), id(73)]], "once, by each side of the diamond");
    assert_eq!(routes(&sales, "Invoice"), [vec![id(60)]]);
    assert!(sales.provenance.routes.iter().all(|edge| edge.to != id(1)), "no route back to Sales: {:?}", sales.provenance.routes);
    let billing = of(&first, id(2));
    assert_eq!(routes(&billing, "core"), [vec![id(61), id(70), id(72)], vec![id(61), id(71), id(73)]]);
    let mut reversed = all.clone();
    reversed.reverse();
    let interleaved: Vec<usize> = all.iter().copied().filter(|i| i % 2 == 1).chain(all.iter().copied().filter(|i| i % 2 == 0)).collect();
    for (packages, order) in [([4, 3, 2, 1, 0], &reversed), ([2, 0, 4, 1, 3], &interleaved), ([4, 3, 2, 1, 0], &all)] {
        let other = built(&packages, order);
        for (n, name) in PACKAGES {
            assert_eq!(of(&other, id(n)), of(&first, id(n)), "{name}, packages {packages:?}, steps {order:?}");
        }
    }
}

/// Runs `cmd` and gives the id it answers with.
fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

/// The tables and junctions of the core, the diagrams and UML.
fn tables() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect(),
    )
}

/// `st` as the rows a save stores.
fn rows(st: &Store) -> archforge_mof::rows::Rows {
    archforge_mof::rows::snapshot(st, &tables().0, &tables().1).unwrap()
}

/// The same model built through commands, with Sales's Order placed on Sales's diagram; gives the
/// session and the packages' ids.
fn commanded() -> (S, Vec<Uuid>) {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    let mut s = Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE));
    let packages: Vec<String> = PACKAGES.iter().map(|(_, name)| run(&mut s, "uml.package.add", json!({ "name": name }))).collect();
    let mut classes = std::collections::HashMap::new();
    let token = |s: &S| json!({ "history": s.token().history, "revision": s.token().revision });
    for step in STEPS {
        let package = |n: u8| packages[usize::from(n) - 1].clone();
        match step {
            Step::Class { n, name, owner, attribute } => {
                let c = run(&mut s, "uml.class.add", json!({ "package": package(owner), "name": name }));
                run(&mut s, "uml.attribute.add", json!({ "class": c, "name": attribute }));
                classes.insert(n, c);
            }
            Step::Import { from, to, .. } => {
                let p = json!({ "importing_package": package(from), "imported_package": package(to), "visibility": "public", "expected_revision": token(&s) });
                run(&mut s, "uml.package-import.add", p);
            }
            Step::Merge { receiving, merged, .. } => {
                let p = json!({ "receiving_package": package(receiving), "merged_package": package(merged), "expected_revision": token(&s) });
                run(&mut s, "uml.package-merge.add", p);
            }
        }
    }
    let diagram = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": packages[0], "name": "Sales overview" }));
    run(&mut s, "diagram.place", json!({ "diagram": diagram, "element": classes[&10], "x": 40, "y": 60 }));
    (s, packages.iter().map(|p| Uuid::parse(p).unwrap()).collect())
}

/// Resolving every package reads only: the object count, the stored rows, which hold every id and
/// the diagram's layout, the revision and the undo history are as they were. Saved to rows and
/// reopened, the project gives every package the same result, its keys included.
#[test]
fn resolving_changes_nothing_authored_and_a_reopened_project_gives_the_same_results() {
    let (s, packages) = commanded();
    let state = |s: &S| (s.doc().len(), rows(s.doc()), s.token(), s.undo_label().map(str::to_string), s.journal().count());
    let before = state(&s);
    let results: Vec<EffectiveResult> = packages.iter().map(|&p| of(s.doc(), p)).collect();
    assert_eq!(state(&s), before, "nothing authored changed");
    assert_eq!(results[0].elements.len(), 2, "Sales holds its merged Order and the imported Invoice: {:?}", results[0].elements);
    let mut reopened = store(1 << 40);
    archforge_mof::rows::restore(&mut reopened, &before.1, &tables().0, &tables().1).unwrap();
    assert_eq!(rows(&reopened), before.1, "the rows reopen as saved");
    for (&p, result) in packages.iter().zip(&results) {
        assert_eq!(&of(&reopened, p), result, "{p}: the same keys, records and provenance");
    }
}
