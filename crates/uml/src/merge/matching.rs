//! Matching (UML 2.5.1 §12.2.3.4, package rules): which elements of a receiving package and of the
//! packages it merges become one element of the result. Elements match by name and metatype, the
//! exact metaclass (a profile with a profile, a package with a package): every element of the
//! receiving package and of its merged packages with one name and one metaclass is one [`Matched`],
//! and an unnamed element matches nothing. Matching nested packages are matched again inside, at
//! any depth (T1), so the whole receiving context is matched, not only its direct members; a nested
//! package of a merged package with no match is copied, its contents with it. A result that is a
//! kind of Class or DataType is matched again inside too, its members by name and metatype, a nested
//! classifier at any depth ([`classifiers`](super::classifiers), §12.2.3.5 T1–T2), all but its
//! operations, which the contribution graph matches by their signatures
//! ([`operations`](super::operations)).
//!
//! The receiving packages' ElementImports are kept (T2) and their targets are not merged: an
//! imported element is no receiving element, so nothing matches it, unless the receiving package
//! also merges the package that owns it, which then contributes it as its own.
//!
//! On the way, every classifier of the receiving packages (C2) and of the merged ones (C1) needs a
//! qualified name, its name and those of every namespace above it, and must be distinguishable in
//! its package: no other member shares its name with a metaclass conforming to its own, or its own
//! to the other's (UML's isDistinguishableFrom). An Association, usually unnamed, is no classifier
//! these rules check, as Archforge's rule (owner, 2026-12-03); an AssociationClass is, as a class. Two nested packages that cannot be told apart leave
//! the package they would match unsettled (T1): no order picks one. These are the package rules: a
//! classifier nested in a classifier is the class rules', not checked by them.
//!
//! The answer depends on the store's contents alone, never on the order its merges, members or
//! imports are stored or found in: each is read in the order of its UUID. Every read and every
//! comparison spends one unit of the evaluation's budget, each nesting level counts against its
//! depth cap, and reaching either fails the evaluation. Nothing in the store is changed.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use archforge_mof::{ClassId, Invalid, Obj, Store, Uuid, Value};

use super::classifiers::{self, conforms};
use super::{Evaluation, Failed, Rule};
use crate::effective::Path;
use crate::findings::FindingStatus;
use crate::imports::ImportRoute;
use crate::{ASSOCIATION, CLASS, CLASSIFIER, NAMESPACE, PACKAGE, VisibilityKind, element_import, named_element, namespace, package, package_merge};

/// One element of the merge's result and what it is made of: the index of the result that holds it
/// in the matching (none for the receiving package itself), its metaclass, its name (none for an
/// unnamed element, which matches nothing), the receiving elements and the merged elements it
/// matches, each sorted, and for a package the ElementImports its receiving packages own, sorted,
/// which the result keeps without merging their targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matched {
    pub parent: Option<usize>,
    pub metatype: ClassId,
    pub name: Option<Box<str>>,
    pub receiving: Box<[Uuid]>,
    pub merged: Box<[Uuid]>,
    pub imports: Box<[ImportRoute]>,
}

/// Why matching, or a rule over its results, stopped: the evaluation failed, the store could not be
/// read as its metamodel says, or a result names an element the store does not have, as one of
/// another snapshot would. Either way the evaluation gives no outcome.
#[derive(Debug, Clone, PartialEq)]
pub enum MatchingError {
    Failed(Failed),
    Store(Invalid),
    Unknown(Uuid),
}

impl From<Failed> for MatchingError {
    /// A failed evaluation.
    fn from(failed: Failed) -> Self {
        MatchingError::Failed(failed)
    }
}

impl From<Invalid> for MatchingError {
    /// A store that could not be read.
    fn from(invalid: Invalid) -> Self {
        MatchingError::Store(invalid)
    }
}

/// A package or classifier being matched: its UUID, its display path, whether it has a qualified
/// name, its own name and those of every namespace above it, on the merged side the merged package
/// at the top of the tree it was found in (none on the receiving side), and the package nearest it,
/// itself for a package, which holds what is found in it.
struct Place {
    uuid: Uuid,
    element: Obj,
    path: Path,
    named: bool,
    top: Option<Uuid>,
    within: Uuid,
}

/// A packaged element or a classifier's member as it is read, with its place and the UUID of the
/// package nearest it.
struct Member {
    class: ClassId,
    name: Option<Box<str>>,
    holder: Uuid,
    place: Place,
}

/// Where one source of a result was found: its UUID, the package holding it, its display path and,
/// for a merged element, the merged package at the top of the tree it was found in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Found {
    pub(super) source: Uuid,
    pub(super) package: Uuid,
    pub(super) path: Path,
    pub(super) top: Option<Uuid>,
}

/// The packages or classifiers of one result to match the contents of: the result's index, its
/// elements on the receiving and on the merged side, how deep below the receiving package it is,
/// and whether they are packages, whose classifiers the package rules check.
struct Level {
    at: usize,
    receiving: Vec<Place>,
    merged: Vec<Place>,
    depth: u64,
    packages: bool,
}

/// What a result is found by: its name and metaclass, and for an unnamed element its own UUID.
type Key = (Option<Box<str>>, ClassId, Option<Uuid>);

/// The matching of `receiving` with every package it merges: the receiving package first, then its
/// results level by level, each holder before what it holds and each level's results in the order
/// of their names and metaclasses. Findings of `merge.package.C1`, `C2` and `T1` go into
/// `evaluation`, which every step spends from.
pub fn matching(store: &Store, receiving: Obj, evaluation: &mut Evaluation<'_>) -> Result<Vec<Matched>, MatchingError> {
    let mut merged = BTreeMap::new();
    for (_, uuid, package) in merges(store, receiving, evaluation)? {
        merged.insert(uuid, package);
    }
    Ok(matched(store, receiving, merged, evaluation)?.into_iter().map(|(matched, _)| matched).collect())
}

/// The merges `package` owns, each with its own UUID, its merged package's UUID and the merged
/// package, one unit each. A stored merge without its merged package is invalid and merges
/// nothing; reporting it is the integrity check's work.
pub(super) fn merges(store: &Store, package: Obj, evaluation: &mut Evaluation<'_>) -> Result<Vec<(Uuid, Uuid, Obj)>, MatchingError> {
    let mut found = Vec::new();
    for merge in refs(store.list(package, package::PACKAGE_MERGE)?) {
        evaluation.spend(1)?;
        let Some(merged) = store.get(merge, package_merge::MERGED_PACKAGE)?.as_ref() else { continue };
        found.push((store.uuid(merge)?, store.uuid(merged)?, merged));
    }
    Ok(found)
}

/// The matching of `receiving` with the `merged` packages, by UUID, as [`matching`] gives it, each
/// result with where each of its sources was found: the receiving ones first, then the merged
/// ones, each side sorted.
pub(super) fn matched(
    store: &Store,
    receiving: Obj,
    merged: BTreeMap<Uuid, Obj>,
    evaluation: &mut Evaluation<'_>,
) -> Result<Vec<(Matched, Vec<Found>)>, MatchingError> {
    let mut out = vec![(
        Matched {
            parent: None,
            metatype: store.class_of(receiving)?,
            name: name(store, receiving)?,
            receiving: Box::new([store.uuid(receiving)?]),
            merged: merged.keys().copied().collect(),
            imports: kept(store, &[receiving], evaluation)?,
        },
        Vec::new(),
    )];
    let mut sides = (vec![place(store, receiving, evaluation)?], Vec::new());
    for (uuid, package) in merged {
        let mut top = place(store, package, evaluation)?;
        top.top = Some(uuid);
        sides.1.push(top);
    }
    let mut levels = VecDeque::from([Level { at: 0, receiving: sides.0, merged: sides.1, depth: 0, packages: true }]);
    // A package met twice, as a merged package that another one nests, is checked once.
    let mut checked = BTreeSet::new();
    while let Some(level) = levels.pop_front() {
        evaluation.enter(level.depth)?;
        let mut groups: BTreeMap<Key, (Vec<Member>, Vec<Member>)> = BTreeMap::new();
        for (rule, places, receiving) in [(Rule::PackageC2, &level.receiving, true), (Rule::PackageC1, &level.merged, false)] {
            for holder in places {
                let members = members(store, holder, evaluation)?;
                if level.packages && checked.insert(holder.element) {
                    distinguish(store, rule, &members, evaluation)?;
                }
                for member in members {
                    let key = (member.name.clone(), member.class, member.name.is_none().then_some(member.place.uuid));
                    let group = groups.entry(key).or_default();
                    if receiving { group.0.push(member) } else { group.1.push(member) }
                }
            }
        }
        for ((name, metatype, _), (mut receiving, mut merged)) in groups {
            receiving.sort_by_key(|m| m.place.uuid);
            merged.sort_by_key(|m| m.place.uuid);
            let (nests, holds) = (conforms(store, metatype, PACKAGE), classifiers::merges_members(store, metatype));
            let packages: Vec<Obj> = receiving.iter().map(|m| m.place.element).collect();
            let imports = if nests { kept(store, &packages, evaluation)? } else { Box::default() };
            let uuids = |side: &[Member]| side.iter().map(|m| m.place.uuid).collect();
            let found = receiving.iter().chain(&merged);
            let found = found.map(|m| Found { source: m.place.uuid, package: m.holder, path: m.place.path.clone(), top: m.place.top }).collect();
            let at = out.len();
            let result = Matched { parent: Some(level.at), metatype, name, receiving: uuids(&receiving), merged: uuids(&merged), imports };
            out.push((result, found));
            if nests || holds {
                let places = |side: Vec<Member>| side.into_iter().map(|m| m.place).collect();
                let depth = level.depth.saturating_add(1);
                levels.push_back(Level { at, receiving: places(receiving), merged: places(merged), depth, packages: nests });
            }
        }
    }
    Ok(out)
}

/// The place of `package`, the root of one side: its display path and whether it has a qualified
/// name, read up through the namespaces that hold it, one unit and one level a namespace.
fn place(store: &Store, package: Obj, evaluation: &mut Evaluation<'_>) -> Result<Place, MatchingError> {
    let own = name(store, package)?;
    let (mut named, mut path) = (own.is_some(), vec![shown(store, package, own)?]);
    let (mut at, mut level) = (package, 0u64);
    while let Some((holder, _)) = store.container(at)?.filter(|(holder, _)| store.class_of(*holder).is_ok_and(|c| conforms(store, c, NAMESPACE))) {
        level = level.saturating_add(1);
        evaluation.spend(1)?;
        evaluation.enter(level)?;
        let held = name(store, holder)?;
        named &= held.is_some();
        path.push(shown(store, holder, held)?);
        at = holder;
    }
    let uuid = store.uuid(package)?;
    Ok(Place { uuid, element: package, path: path.into_iter().rev().collect(), named, top: None, within: uuid })
}

/// The packaged elements of `holder`, a package, or the members a classifier's result matches,
/// ordered by UUID, one unit each read, each held by the package nearest it.
fn members(store: &Store, holder: &Place, evaluation: &mut Evaluation<'_>) -> Result<Vec<Member>, MatchingError> {
    let classifier = !conforms(store, store.class_of(holder.element)?, PACKAGE);
    let list = if classifier { namespace::OWNED_MEMBER } else { package::PACKAGED_ELEMENT };
    let mut found = Vec::new();
    for element in refs(store.list(holder.element, list)?) {
        evaluation.spend(1)?;
        if classifiers::left(store, element)? {
            continue;
        }
        let (own, class, uuid) = (name(store, element)?, store.class_of(element)?, store.uuid(element)?);
        let path = holder.path.child(&shown(store, element, own.clone())?);
        let within = if conforms(store, class, PACKAGE) { uuid } else { holder.within };
        let place = Place { uuid, element, path, named: holder.named && own.is_some(), top: holder.top, within };
        found.push(Member { class, name: own, holder: holder.within, place });
    }
    found.sort_by_key(|m| m.place.uuid);
    Ok(found)
}

/// Finds what `rule` refuses among the `members` of one package: each classifier without a
/// qualified name, and each set of members sharing a name that cannot be told apart, classifiers by
/// `rule` and packages by T1, unsettled. Each pair sharing a name is compared once, at one unit.
fn distinguish(store: &Store, rule: Rule, members: &[Member], evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
    let mut by_name: BTreeMap<&str, Vec<&Member>> = BTreeMap::new();
    for member in members {
        if checked(store, member.class) && !member.place.named {
            evaluation.find(rule, FindingStatus::Violation, Box::new([member.place.uuid]), Box::new([member.place.path.to_string().into()]));
        }
        if let Some(name) = &member.name {
            by_name.entry(name).or_default().push(member);
        }
    }
    for same in by_name.values() {
        // A classifier and a package never conform to each other, so a name's clashes fall apart
        // into its classifiers' and its packages'.
        let (mut classifiers, mut packages) = (BTreeSet::new(), BTreeSet::new());
        for (at, a) in same.iter().enumerate() {
            for (other, b) in same.iter().enumerate().skip(at.saturating_add(1)) {
                evaluation.spend(1)?;
                if !(conforms(store, a.class, b.class) || conforms(store, b.class, a.class)) {
                    continue;
                }
                if checked(store, a.class) && checked(store, b.class) {
                    classifiers.extend([at, other]);
                } else if conforms(store, a.class, PACKAGE) {
                    packages.extend([at, other]);
                }
            }
        }
        for (found, rule, status) in [(classifiers, rule, FindingStatus::Violation), (packages, Rule::PackageT1, FindingStatus::Unresolved)] {
            let clashing: Vec<&Member> = found.into_iter().filter_map(|i| same.get(i).copied()).collect();
            if !clashing.is_empty() {
                let paths = clashing.iter().map(|m| m.place.path.to_string().into()).collect();
                evaluation.find(rule, status, clashing.iter().map(|m| m.place.uuid).collect(), paths);
            }
        }
    }
    Ok(())
}

/// Whether the package rules C1 and C2 check a classifier of the metaclass `class`: every kind of
/// Classifier but an Association, which Archforge leaves out (owner, 2026-12-03), so an unnamed
/// association, as most are, refuses nothing; an AssociationClass is still checked, as a class.
fn checked(store: &Store, class: ClassId) -> bool {
    conforms(store, class, CLASSIFIER) && (conforms(store, class, CLASS) || !conforms(store, class, ASSOCIATION))
}

/// The ElementImports the receiving `packages` own, as routes sorted, one unit each: kept in the
/// result, their targets not merged. An import without its target imports nothing.
fn kept(store: &Store, packages: &[Obj], evaluation: &mut Evaluation<'_>) -> Result<Box<[ImportRoute]>, MatchingError> {
    let mut routes = Vec::new();
    for &holder in packages {
        for import in refs(store.list(holder, namespace::ELEMENT_IMPORT)?) {
            evaluation.spend(1)?;
            let Some(element) = store.get(import, element_import::IMPORTED_ELEMENT)?.as_ref() else { continue };
            let public = store.get(import, element_import::VISIBILITY)? == Value::Enum(VisibilityKind::Public.index());
            routes.push(ImportRoute { relationship: store.uuid(import)?, from: store.uuid(holder)?, to: store.uuid(element)?, public });
        }
    }
    routes.sort_unstable();
    Ok(routes.into())
}

/// The name of `element`; none when it has none or an empty one.
pub(super) fn name(store: &Store, element: Obj) -> Result<Option<Box<str>>, Invalid> {
    Ok(match store.get(element, named_element::NAME)? {
        Value::Str(name) if !name.is_empty() => Some(Box::from(&*name)),
        _ => None,
    })
}

/// How `element`, named `own`, reads in a display path: its name, or its UUID when it has none.
pub(super) fn shown(store: &Store, element: Obj, own: Option<Box<str>>) -> Result<String, Invalid> {
    Ok(match own {
        Some(own) => own.into(),
        None => store.uuid(element)?.to_string(),
    })
}

/// The objects `values` refer to.
fn refs(values: Vec<Value>) -> impl Iterator<Item = Obj> {
    values.into_iter().filter_map(|v| v.as_ref())
}
