use std::collections::{BTreeMap, BTreeSet, VecDeque};

use archforge_mof::{ClassId, Invalid, Obj, Store, Uuid, Value};

use super::classifiers::{self, conforms};
use super::{Evaluation, Failed, Rule};
use crate::effective::Path;
use crate::findings::FindingStatus;
use crate::imports::ImportRoute;
use crate::{ASSOCIATION, CLASS, CLASSIFIER, NAMESPACE, PACKAGE, VisibilityKind, element_import, named_element, namespace, package, package_merge};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matched {
    pub parent: Option<usize>,
    pub metatype: ClassId,
    pub name: Option<Box<str>>,
    pub receiving: Box<[Uuid]>,
    pub merged: Box<[Uuid]>,
    pub imports: Box<[ImportRoute]>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MatchingError {
    Failed(Failed),
    Store(Invalid),
    Unknown(Uuid),
}

impl From<Failed> for MatchingError {
    fn from(failed: Failed) -> Self {
        MatchingError::Failed(failed)
    }
}

impl From<Invalid> for MatchingError {
    fn from(invalid: Invalid) -> Self {
        MatchingError::Store(invalid)
    }
}

struct Place {
    uuid: Uuid,
    element: Obj,
    path: Path,
    named: bool,
    top: Option<Uuid>,
    within: Uuid,
}

struct Member {
    class: ClassId,
    name: Option<Box<str>>,
    holder: Uuid,
    place: Place,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Found {
    pub(super) source: Uuid,
    pub(super) package: Uuid,
    pub(super) path: Path,
    pub(super) top: Option<Uuid>,
}

struct Level {
    at: usize,
    receiving: Vec<Place>,
    merged: Vec<Place>,
    depth: u64,
    packages: bool,
}

type Key = (Option<Box<str>>, ClassId, Option<Uuid>);

pub fn matching(store: &Store, receiving: Obj, evaluation: &mut Evaluation<'_>) -> Result<Vec<Matched>, MatchingError> {
    let mut merged = BTreeMap::new();
    for (_, uuid, package) in merges(store, receiving, evaluation)? {
        merged.insert(uuid, package);
    }
    Ok(matched(store, receiving, merged, evaluation)?.into_iter().map(|(matched, _)| matched).collect())
}

pub(super) fn merges(store: &Store, package: Obj, evaluation: &mut Evaluation<'_>) -> Result<Vec<(Uuid, Uuid, Obj)>, MatchingError> {
    let mut found = Vec::new();
    for merge in refs(store.list(package, package::PACKAGE_MERGE)?) {
        evaluation.spend(1)?;
        let Some(merged) = store.get(merge, package_merge::MERGED_PACKAGE)?.as_ref() else { continue };
        found.push((store.uuid(merge)?, store.uuid(merged)?, merged));
    }
    Ok(found)
}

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

fn distinguish(store: &Store, rule: Rule, members: &[Member], evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
    let mut by_name: BTreeMap<&str, Vec<&Member>> = BTreeMap::new();
    for member in members {
        if checked(store, member.class) && !member.place.named {
            evaluation.find(rule, FindingStatus::Violation, Box::new([member.place.uuid]), Box::new([member.place.path.clone().into()]));
        }
        if let Some(name) = &member.name {
            by_name.entry(name).or_default().push(member);
        }
    }
    for same in by_name.values() {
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
                let paths = clashing.iter().map(|m| m.place.path.clone().into()).collect();
                evaluation.find(rule, status, clashing.iter().map(|m| m.place.uuid).collect(), paths);
            }
        }
    }
    Ok(())
}

fn checked(store: &Store, class: ClassId) -> bool {
    conforms(store, class, CLASSIFIER) && (conforms(store, class, CLASS) || !conforms(store, class, ASSOCIATION))
}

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

pub(super) fn name(store: &Store, element: Obj) -> Result<Option<Box<str>>, Invalid> {
    Ok(match store.get(element, named_element::NAME)? {
        Value::Str(name) if !name.is_empty() => Some(Box::from(&*name)),
        _ => None,
    })
}

pub(super) fn shown(store: &Store, element: Obj, own: Option<Box<str>>) -> Result<String, Invalid> {
    Ok(match own {
        Some(own) => own.into(),
        None => store.uuid(element)?.to_string(),
    })
}

fn refs(values: Vec<Value>) -> impl Iterator<Item = Obj> {
    values.into_iter().filter_map(|v| v.as_ref())
}
