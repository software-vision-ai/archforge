//! Generated models (AR-874): many small models, each made from a seed, so a run is the same every
//! time, of packages, classes, attributes typed by classes (or by a class that is gone), package and
//! element imports (aliases among them), merges (chains and diamonds among them) and associations.
//! Every package of each is resolved, and every result it gives must keep these invariants:
//!
//! 1. equal keys are one allocation, wherever the result holds them;
//! 2. no record mixes the types of two merge contexts: when the package's merges alone and each of
//!    its imports alone give one record two different types of merge results, each where the record
//!    enters the whole result as it entered that variant, the record is unresolved, never the type
//!    of whichever came first;
//! 3. the budget spent covers the store reads made: resolved through a [`Reader`] that counts them,
//!    the units the reads spent are at most those the request spent, and a budget of exactly that
//!    much resolves the package again while one unit less stops it at the work limit.
//!
//! A model that breaks one is shrunk, an item at a time, to a smallest model that still breaks it,
//! and the failure prints that model. The gate runs 4000 seeds in about two seconds; `SEEDS=n`
//! runs n, and `long_run_generated_models_keep_the_invariants` a million others. Before each record
//! knew its merge contexts, seed 2160 broke invariant 2:
//! `an_alias_of_another_merges_result_beside_its_own_copy_is_unresolved` in `effective_merge.rs` is
//! its shrunk model.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, LazyLock};

use archforge_mof::{ClassId, CompositeSlabs, Delta, Obj, Op, PropId, Store, Universe, Uuid, Value};
use archforge_uml::effective::{EffectiveResult, End, Inspected, LocalKey, Reader, ResolveError, ResultContext, resolve, resolve_over};
use archforge_uml::limits::{Budget, Limits, Resource, Stopped};
use archforge_uml::merge::transformations::Target;
use archforge_uml::merge::types::ResultType;
use archforge_uml::{
    ASSOCIATION, CLASS, ELEMENT_IMPORT, PACKAGE, PACKAGE_IMPORT, PACKAGE_MERGE, PROPERTY, VisibilityKind, association, class, element_import,
    named_element, namespace, package, package_import, package_merge, packageable_element, typed_element,
};

/// The names classes are given, few so that packages share them and merges match them.
const CLASSES: [&str; 3] = ["A", "B", "Owner"];
/// The names attributes are given.
const ATTRIBUTES: [&str; 2] = ["value", "next"];
/// The aliases element imports may give.
const ALIASES: [&str; 3] = ["Other", "A", "Alias"];

/// What an attribute is typed by: nothing, a class of the model, or a class that is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ty {
    Untyped,
    Class(usize),
    Gone,
}

/// An import held by the package `from`: of a package, public or private, or of a class, under an
/// alias or its own name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Import {
    Package { from: usize, to: usize, public: bool },
    Element { from: usize, class: usize, alias: Option<usize> },
}

impl Import {
    fn from(self) -> usize {
        match self {
            Import::Package { from, .. } | Import::Element { from, .. } => from,
        }
    }
}

/// A model: its packages by number, its classes (package, name), attributes (class, name, type),
/// merges (receiving, merged), imports and associations (package, end types).
#[derive(Debug, Clone, Default)]
struct Spec {
    packages: usize,
    classes: Vec<(usize, usize)>,
    attributes: Vec<(usize, usize, Ty)>,
    merges: Vec<(usize, usize)>,
    imports: Vec<Import>,
    associations: Vec<(usize, usize, usize)>,
}

/// A small generator of numbers, SplitMix64, so each seed gives the same model on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number below `n`, which is not 0.
    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n).unwrap()).unwrap()
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

/// The model of `seed`: two to five packages, each merge from a package to one before it, so merges
/// never cycle, but chain and meet in diamonds.
fn generate(seed: u64) -> Spec {
    let mut rng = Rng(seed);
    let packages = 2 + rng.below(4);
    let mut spec = Spec { packages, ..Spec::default() };
    for _ in 0..1 + rng.below(7) {
        spec.classes.push((rng.below(packages), rng.below(CLASSES.len())));
    }
    for _ in 0..rng.below(6) {
        let ty = match rng.below(10) {
            0 => Ty::Untyped,
            1 => Ty::Gone,
            _ => Ty::Class(rng.below(spec.classes.len())),
        };
        spec.attributes.push((rng.below(spec.classes.len()), rng.below(ATTRIBUTES.len()), ty));
    }
    for _ in 0..rng.below(5) {
        let receiving = 1 + rng.below(packages - 1);
        let merge = (receiving, rng.below(receiving));
        if !spec.merges.contains(&merge) {
            spec.merges.push(merge);
        }
    }
    for _ in 0..rng.below(6) {
        let from = rng.below(packages);
        let import = if rng.chance(50) {
            let to = (from + 1 + rng.below(packages - 1)) % packages;
            Import::Package { from, to, public: rng.chance(85) }
        } else {
            let alias = rng.chance(60).then(|| rng.below(ALIASES.len()));
            Import::Element { from, class: rng.below(spec.classes.len()), alias }
        };
        spec.imports.push(import);
    }
    for _ in 0..rng.below(2) {
        spec.associations.push((rng.below(packages), rng.below(spec.classes.len()), rng.below(spec.classes.len())));
    }
    spec
}

/// A relationship of a package that a variant of the model may leave out.
#[derive(Debug, Clone, Copy)]
enum Rel {
    Merge(usize),
    Import(usize),
}

/// A UUID whose bytes are all `n`.
fn id(n: usize) -> Uuid {
    Uuid([u8::try_from(n).unwrap(); 16])
}

/// The UUIDs of the model's items, by their place: packages from 1, classes from 10, attributes from
/// 60, merges from 120, imports from 140, associations from 170 (with their two ends after each),
/// and the class that is gone 250. They never depend on what a variant leaves out.
fn package_id(p: usize) -> Uuid {
    id(1 + p)
}

fn class_id(c: usize) -> Uuid {
    id(10 + c)
}

/// The universe of the core, the diagrams and UML, made once for every model.
static UNIVERSE: LazyLock<Arc<Universe>> =
    LazyLock::new(|| archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap());

/// An empty store of the core, the diagrams and UML.
fn store() -> Store {
    let universe = Arc::clone(&UNIVERSE);
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), Box::new(|| Uuid([0; 16])))
}

/// A public element `uuid` of `kind` named `name`, held by `owner` under `prop` when given.
fn element(st: &mut Store, kind: ClassId, uuid: Uuid, name: &str, owner: Option<(Obj, PropId)>) -> Obj {
    let e = st.create_with_uuid(kind, uuid).unwrap();
    st.set(e, named_element::NAME, Value::str(name)).unwrap();
    if let Some((owner, prop)) = owner {
        st.push(owner, prop, Value::Ref(e)).unwrap();
    }
    if kind != PROPERTY {
        st.set(e, packageable_element::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    }
    e
}

/// The store of `spec`, with only the merges and imports `keep` keeps.
fn build(spec: &Spec, keep: &dyn Fn(Rel) -> bool) -> Store {
    let mut st = store();
    let packages: Vec<Obj> = (0..spec.packages).map(|p| element(&mut st, PACKAGE, package_id(p), &format!("P{p}"), None)).collect();
    let classes: Vec<Obj> = spec
        .classes
        .iter()
        .enumerate()
        .map(|(c, &(p, name))| element(&mut st, CLASS, class_id(c), CLASSES[name], Some((packages[p], package::PACKAGED_ELEMENT))))
        .collect();
    let gone = st.create_with_uuid(CLASS, id(250)).unwrap();
    let type_of = |ty: Ty| match ty {
        Ty::Untyped => None,
        Ty::Class(c) => Some(classes[c]),
        Ty::Gone => Some(gone),
    };
    for (a, &(c, name, ty)) in spec.attributes.iter().enumerate() {
        let attribute = element(&mut st, PROPERTY, id(60 + a), ATTRIBUTES[name], Some((classes[c], class::OWNED_ATTRIBUTE)));
        if let Some(ty) = type_of(ty) {
            st.set(attribute, typed_element::TYPE, Value::Ref(ty)).unwrap();
        }
    }
    for (m, &(receiving, merged)) in spec.merges.iter().enumerate().filter(|&(m, _)| keep(Rel::Merge(m))) {
        let merge = st.create_with_uuid(PACKAGE_MERGE, id(120 + m)).unwrap();
        st.set(merge, package_merge::MERGED_PACKAGE, Value::Ref(packages[merged])).unwrap();
        st.push(packages[receiving], package::PACKAGE_MERGE, Value::Ref(merge)).unwrap();
    }
    for (i, &import) in spec.imports.iter().enumerate().filter(|&(i, _)| keep(Rel::Import(i))) {
        let public = Value::Enum(VisibilityKind::Public.index());
        match import {
            Import::Package { from, to, public: shown } => {
                let made = st.create_with_uuid(PACKAGE_IMPORT, id(140 + i)).unwrap();
                st.set(made, package_import::IMPORTED_PACKAGE, Value::Ref(packages[to])).unwrap();
                let private = Value::Enum(VisibilityKind::Private.index());
                st.set(made, package_import::VISIBILITY, if shown { public } else { private }).unwrap();
                st.push(packages[from], namespace::PACKAGE_IMPORT, Value::Ref(made)).unwrap();
            }
            Import::Element { from, class, alias } => {
                let made = st.create_with_uuid(ELEMENT_IMPORT, id(140 + i)).unwrap();
                st.set(made, element_import::IMPORTED_ELEMENT, Value::Ref(classes[class])).unwrap();
                st.set(made, element_import::VISIBILITY, public).unwrap();
                if let Some(alias) = alias {
                    st.set(made, element_import::ALIAS, Value::str(ALIASES[alias])).unwrap();
                }
                st.push(packages[from], namespace::ELEMENT_IMPORT, Value::Ref(made)).unwrap();
            }
        }
    }
    for (k, &(p, a, b)) in spec.associations.iter().enumerate() {
        let link = element(&mut st, ASSOCIATION, id(170 + 3 * k), "link", Some((packages[p], package::PACKAGED_ELEMENT)));
        for (end, ty) in [(171 + 3 * k, a), (172 + 3 * k, b)] {
            let end = element(&mut st, PROPERTY, id(end), "", Some((link, association::OWNED_END)));
            st.set(end, typed_element::TYPE, Value::Ref(classes[ty])).unwrap();
        }
    }
    st.apply_delta(&Delta(vec![Op::Destroy { obj: gone, class: CLASS, uuid: id(250) }])).unwrap();
    st
}

/// The context of the package `p`.
fn context(p: usize) -> ResultContext {
    ResultContext { project: id(1), inspected: Inspected::Working { history: 1, revision: 1 }, package: package_id(p) }
}

/// The result of the package `p` of `st`, when it resolves.
fn resolved(st: &Store, p: usize) -> Option<EffectiveResult> {
    resolve(st, &context(p), &Limits::DESIGN, &mut Budget::new()).ok()
}

/// The result of the package `p` of `st`, when it resolves, read through a [`Reader`], with the
/// units its reads spent and the units the request spent.
fn metered(st: &Store, p: usize) -> Option<(EffectiveResult, u64, u64)> {
    let mut budget = Budget::new();
    let mut read = Reader::new(st, &mut budget);
    let result = resolve_over(&mut read, &context(p), &Limits::DESIGN).ok()?;
    let reads = read.reads();
    Some((result, reads, budget.spent()))
}

/// Invariant 3 for the package `p` of `st`, whose reads spent `reads` of the `spent` units its
/// request spent: no more than that, and a budget of exactly `spent` resolves it while one unit
/// less stops at the work limit.
fn within_its_spend(st: &Store, p: usize, (reads, spent): (u64, u64)) -> Option<String> {
    if reads > spent {
        return Some(format!("its reads spent {reads} units, the request {spent}"));
    }
    let idle = AtomicBool::new(false);
    let exact = Limits { work: spent, ..Limits::DESIGN };
    if let Err(error) = resolve(st, &context(p), &exact, &mut Budget::cancellable(&exact, &idle)) {
        return Some(format!("a budget of the {spent} units it spent fails: {error:?}"));
    }
    let short = Limits { work: spent.saturating_sub(1), ..Limits::DESIGN };
    match resolve(st, &context(p), &short, &mut Budget::cancellable(&short, &idle)) {
        Err(ResolveError::Stopped(Stopped::Limit(limit))) if limit.resource == Resource::Work => None,
        other => Some(format!("a budget one unit short of {spent} gives {other:?}")),
    }
}

/// A broken invariant: its number and what breaks it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Broken {
    invariant: u8,
    package: usize,
    what: String,
}

/// Invariant 1 over `result`: every key it holds, a parent of one included, is the one allocation of
/// the keys equal to it.
fn one_allocation_each(result: &EffectiveResult) -> Option<String> {
    let ends = result.relationships.iter().flat_map(|r| &r.ends).filter_map(|end| match end {
        End::Result(key) => Some(key),
        End::Outside(_) => None,
    });
    let types = result.elements.iter().chain(&result.members).filter_map(|r| match &r.ty {
        Some(ResultType::Resolved(Target::Result(key))) => Some(key),
        _ => None,
    });
    let contributions = result.provenance.contributions.iter().map(|c| &c.result);
    let carriers = result.provenance.carriers.iter().map(|c| &c.result);
    let mut seen: HashMap<&LocalKey, *const LocalKey> = HashMap::new();
    for key in result.keys().chain(ends).chain(contributions).chain(carriers).chain(types) {
        let mut at = Some(key);
        while let Some(key) = at {
            let first = *seen.entry(&**key).or_insert(Arc::as_ptr(key));
            if first != Arc::as_ptr(key) {
                return Some(format!("two allocations of {key:?}"));
            }
            at = key.parent();
        }
    }
    None
}

/// Invariant 2 over the result `full` of the package `p` of `spec`: a record to which two variants
/// of `p`, its merges alone and each import alone, give two types of merge results is unresolved.
fn no_mixed_types(spec: &Spec, p: usize, full: &EffectiveResult) -> Option<String> {
    let alone = |only: Option<usize>| {
        move |rel: Rel| match rel {
            Rel::Merge(m) => only.is_none() || spec.merges[m].0 != p,
            Rel::Import(i) => spec.imports[i].from() != p || only == Some(i),
        }
    };
    let mine: Vec<usize> = (0..spec.imports.len()).filter(|&i| spec.imports[i].from() == p).collect();
    if mine.is_empty() {
        return None;
    }
    // A variant's record counts where it enters the full result as it entered the variant: by that
    // import, or by none or one of the package's merges for the merges alone.
    let merges: BTreeSet<Uuid> = (0..spec.merges.len()).filter(|&m| spec.merges[m].0 == p).map(|m| id(120 + m)).collect();
    let enters = |key: &Arc<LocalKey>, only: Option<usize>| {
        full.provenance.contributions.iter().filter(|c| c.result == *key).any(|c| match (only, c.source.route) {
            (Some(i), route) => route == Some(id(140 + i)),
            (None, route) => route.is_none_or(|route| merges.contains(&route)),
        })
    };
    let mut given: BTreeMap<Arc<LocalKey>, BTreeSet<Arc<LocalKey>>> = BTreeMap::new();
    for only in std::iter::once(None).chain(mine.into_iter().map(Some)) {
        let Some(variant) = resolved(&build(spec, &alone(only)), p) else { continue };
        for record in variant.elements.iter().chain(&variant.members).filter(|r| enters(&r.key, only)) {
            if let Some(ResultType::Resolved(Target::Result(ty))) = &record.ty {
                given.entry(Arc::clone(&record.key)).or_default().insert(Arc::clone(ty));
            }
        }
    }
    for record in full.elements.iter().chain(&full.members) {
        let Some(types) = given.get(&record.key).filter(|types| types.len() > 1) else { continue };
        if !matches!(record.ty, Some(ResultType::Unresolved(_))) {
            return Some(format!("{:?} has {:?}, its contexts give {types:?}", record.key, record.ty));
        }
    }
    None
}

/// The first invariant a result of `spec` breaks, if any.
fn broken(spec: &Spec) -> Option<Broken> {
    let st = build(spec, &|_| true);
    for p in 0..spec.packages {
        let Some((full, reads, spent)) = metered(&st, p) else { continue };
        if let Some(what) = one_allocation_each(&full) {
            return Some(Broken { invariant: 1, package: p, what });
        }
        if let Some(what) = no_mixed_types(spec, p, &full) {
            return Some(Broken { invariant: 2, package: p, what });
        }
        if let Some(what) = within_its_spend(&st, p, (reads, spent)) {
            return Some(Broken { invariant: 3, package: p, what });
        }
    }
    None
}

/// `spec` without its class `c`: the attributes it holds, the imports and associations of it go,
/// and an attribute it types is untyped.
fn without_class(spec: &Spec, c: usize) -> Spec {
    let at = |i: usize| if i > c { i - 1 } else { i };
    let mut out = spec.clone();
    out.classes.remove(c);
    out.attributes = spec
        .attributes
        .iter()
        .filter(|&&(holder, ..)| holder != c)
        .map(|&(holder, name, ty)| {
            let ty = match ty {
                Ty::Class(t) if t == c => Ty::Untyped,
                Ty::Class(t) => Ty::Class(at(t)),
                other => other,
            };
            (at(holder), name, ty)
        })
        .collect();
    out.imports = spec
        .imports
        .iter()
        .filter(|import| !matches!(import, Import::Element { class, .. } if *class == c))
        .map(|&import| match import {
            Import::Element { from, class, alias } => Import::Element { from, class: at(class), alias },
            other => other,
        })
        .collect();
    out.associations = spec.associations.iter().filter(|&&(_, a, b)| a != c && b != c).map(|&(p, a, b)| (p, at(a), at(b))).collect();
    out
}

/// Every model one item smaller than `spec`.
fn smaller(spec: &Spec) -> Vec<Spec> {
    let mut out = Vec::new();
    for i in 0..spec.associations.len() {
        let mut s = spec.clone();
        s.associations.remove(i);
        out.push(s);
    }
    for i in 0..spec.imports.len() {
        let mut s = spec.clone();
        s.imports.remove(i);
        out.push(s);
        if let Import::Element { from, class, alias: Some(_) } = spec.imports[i] {
            let mut s = spec.clone();
            s.imports[i] = Import::Element { from, class, alias: None };
            out.push(s);
        }
    }
    for i in 0..spec.merges.len() {
        let mut s = spec.clone();
        s.merges.remove(i);
        out.push(s);
    }
    for i in 0..spec.attributes.len() {
        let mut s = spec.clone();
        s.attributes.remove(i);
        out.push(s);
    }
    out.extend((0..spec.classes.len()).map(|c| without_class(spec, c)));
    out
}

/// A smallest model, one item at a time, that breaks the invariant `spec` breaks.
fn shrink(spec: Spec, broke: &Broken) -> (Spec, Broken) {
    let (mut spec, mut broke) = (spec, broke.clone());
    while let Some((s, b)) = smaller(&spec).into_iter().find_map(|s| broken(&s).filter(|b| b.invariant == broke.invariant).map(|b| (s, b))) {
        (spec, broke) = (s, b);
    }
    (spec, broke)
}

/// What the model of `seed` breaks, with a smallest model that breaks it too, if it breaks any invariant.
fn fault(seed: u64) -> Option<(Spec, Broken)> {
    let spec = generate(seed);
    let broke = broken(&spec)?;
    Some(shrink(spec, &broke))
}

/// The number the environment gives as `name`.
fn given(name: &str) -> Option<u64> {
    std::env::var(name).ok().map(|n| n.parse().unwrap())
}

/// The models of the seeds the gate runs, each resolved at every package, keep every invariant.
#[test]
fn generated_models_keep_the_invariants() {
    for seed in 0..given("SEEDS").unwrap_or(4000) {
        if let Some((spec, broke)) = fault(seed) {
            panic!("seed {seed} breaks invariant {}: {broke:?}\nshrunk model: {spec:?}", broke.invariant);
        }
    }
}

/// The same with many more models, others each time. It goes on after one that breaks an invariant, so
/// a fault that is known hides no other.
#[test]
#[ignore = "a long run"]
fn long_run_generated_models_keep_the_invariants() {
    let (first, rounds) = (given("LONG_SEED").unwrap_or(1028), given("LONG_ROUNDS").unwrap_or(1_000_000));
    let mut faults = 0;
    for seed in first..first + rounds {
        if let Some((spec, broke)) = fault(seed) {
            println!("FAULT seed {seed} breaks invariant {}: {broke:?}, shrunk model: {spec:?}", broke.invariant);
            faults += 1;
        }
    }
    assert!(faults == 0, "FAULTS {faults} of {rounds} models break an invariant");
}
