use archforge_diagram::commands::{Placement, check_line, draw_line, edges_showing, placement};
use archforge_diagram::{KeptResult, ProjectView};
use archforge_engine::{CommandError, Ctx, Params};
use archforge_mof::{Obj, PropId, Store, Value};
use serde_json::{Map, Value as Json, json};

use crate::commands::{fault, name_of, uuid_of};
use crate::package_relationships::{Checks, UNKEPT};
use crate::{DEPENDENCY, PACKAGE_IMPORT, PACKAGE_MERGE, dependency, package_import, package_merge};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Dependency,
    PackageImport,
    PackageMerge,
}

impl Kind {
    pub fn ends(self, store: &Store, r: Obj) -> Option<(Obj, Obj)> {
        match self {
            Kind::Dependency => {
                if store.class_of(r).ok() != Some(DEPENDENCY) {
                    return None;
                }
                Some((only_live(store, r, dependency::CLIENT)?, only_live(store, r, dependency::SUPPLIER)?))
            }
            Kind::PackageImport => {
                if store.class_of(r).ok() != Some(PACKAGE_IMPORT) {
                    return None;
                }
                crate::figures::ends(store, r)
            }
            Kind::PackageMerge => {
                if store.class_of(r).ok() != Some(PACKAGE_MERGE) {
                    return None;
                }
                crate::figures::ends(store, r)
            }
        }
    }

    fn found_through(self, from: Obj, to: Obj) -> (Obj, PropId) {
        match self {
            Kind::Dependency => (from, dependency::CLIENT),
            Kind::PackageImport => (to, package_import::IMPORTED_PACKAGE),
            Kind::PackageMerge => (to, package_merge::MERGED_PACKAGE),
        }
    }

    fn detail(self, store: &Store, r: Obj, checks: &mut Checks<'_>) -> Result<Map<String, Json>, CommandError> {
        Ok(match self {
            Kind::Dependency => Map::new(),
            Kind::PackageImport => {
                let visibility = crate::package_relationships::visibility_of(store, r).map_or(Json::Null, |v| Json::from(v.literal()));
                Map::from_iter([("visibility".to_string(), visibility)])
            }
            Kind::PackageMerge => Map::from_iter([("status".to_string(), crate::package_relationships::merge_status(store, checks, r)?.into())]),
        })
    }

    pub(crate) fn word(self) -> &'static str {
        match self {
            Kind::Dependency => "dependency",
            Kind::PackageImport => "package import",
            Kind::PackageMerge => "package merge",
        }
    }
}

fn only_live(store: &Store, o: Obj, prop: PropId) -> Option<Obj> {
    let values = store.list(o, prop).ok()?;
    let mut live = values.iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x));
    match (live.next(), live.next()) {
        (Some(one), None) => Some(one),
        _ => None,
    }
}

pub fn existing_matches(store: &Store, kind: Kind, from: Obj, to: Obj) -> Vec<Obj> {
    let (end, by) = kind.found_through(from, to);
    let mut out: Vec<Obj> = store
        .referrers(end)
        .into_iter()
        .filter(|(_, prop)| *prop == by)
        .map(|(r, _)| r)
        .filter(|r| store.is_alive(*r) && kind.ends(store, *r) == Some((from, to)))
        .collect();
    out.sort();
    out.dedup();
    out
}

pub fn candidate_json(store: &Store, kind: Kind, r: Obj, ends: [&'static str; 2]) -> Result<Json, CommandError> {
    candidate_with(store, kind, r, ends, &mut Checks::new(&mut KeptResult::default(), UNKEPT, ends[1]))
}

pub(crate) fn candidate_with(store: &Store, kind: Kind, r: Obj, ends: [&str; 2], checks: &mut Checks<'_>) -> Result<Json, CommandError> {
    let (from, to) = kind.ends(store, r).ok_or_else(|| fault("the relationship no longer joins two elements"))?;
    let mut out = json!({ "id": uuid_of(store, r)?, "name": name_of(store, r), "detail": Json::Object(kind.detail(store, r, checks)?) });
    if let Some(fields) = out.as_object_mut() {
        fields.insert(ends[0].to_string(), Json::String(uuid_of(store, from)?));
        fields.insert(ends[1].to_string(), Json::String(uuid_of(store, to)?));
    }
    Ok(out)
}

#[derive(Debug)]
pub(crate) enum Reuse {
    Reused { relationship: Obj, outcome: &'static str, candidate: Json },
    Choice(Vec<Json>),
    New(Option<Placement>),
}

pub(crate) fn reuse(
    ctx: &mut Ctx<'_, Store, ProjectView>,
    kind: Kind,
    p: &Params,
    (from, to): (Obj, Obj),
    names: [&'static str; 2],
) -> Result<Reuse, CommandError> {
    let at = placement(ctx.doc, p)?;
    let found = existing_matches(ctx.doc, kind, from, to);
    let reused = match p.str("existing") {
        Some(chosen) => Some(crate::relations::chosen_match(ctx.doc, kind, &found, chosen, (from, to))?),
        None => found.first().copied().filter(|_| found.len() == 1),
    };
    if let (Some(at), Some(first)) = (at, found.first()) {
        check_line(&*ctx.view, ctx.doc, at, *first)?;
    }
    let shown = |store: &Store, r: Obj| at.map(|at| !edges_showing(store, at.diagram, r).is_empty());
    let revision = ctx.revision();
    let mut checks = Checks::new(&mut ctx.view.kept, revision, names[1]);
    let mut candidate = |store: &Store, r: Obj| -> Result<Json, CommandError> {
        let mut out = candidate_with(store, kind, r, names, &mut checks)?;
        if let (Some(fields), Some(shown)) = (out.as_object_mut(), shown(store, r)) {
            fields.insert("shown".to_string(), Json::Bool(shown));
        }
        Ok(out)
    };
    let Some(r) = reused else {
        if found.is_empty() {
            return Ok(Reuse::New(at));
        }
        return Ok(Reuse::Choice(found.iter().map(|r| candidate(ctx.doc, *r)).collect::<Result<_, _>>()?));
    };
    let chosen = candidate(ctx.doc, r)?;
    let outcome = match at {
        Some(at) if shown(ctx.doc, r) == Some(false) => {
            draw_line(&*ctx.view, ctx.doc, at, r)?;
            "appearanceAdded"
        }
        _ => "selected",
    };
    ctx.view.selection = vec![r];
    Ok(Reuse::Reused { relationship: r, outcome, candidate: chosen })
}
