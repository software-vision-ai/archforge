//! The relationships of the model that a new one between the same two elements would repeat
//! (AR-699): drawing a relationship again reuses the one there is rather than adding a parallel one.
//!
//! A relationship repeats another when it is of exactly the same metaclass and joins the same two
//! elements in the same order, by their identities, never by a name: the pair the other way round
//! is another relationship, and a realization or a usage, a package import or a merge, is never an
//! ordinary dependency, though its ends are the same. Reusing a repeat is this product's rule, not
//! UML's, which allows parallel relationships.
//!
//! A dependency, a package import (AR-602) and a package merge (AR-611) are the kinds matched, each
//! candidate with its own `detail`.
//!
//! [`reuse`] is the step an `.add` command takes before it adds one, for any kind: the choice under
//! `existing`, and, with a diagram and two of its nodes, the line (AR-700): a match the diagram
//! shows is selected with nothing changed, one it does not show gets its line there and nothing
//! else, and several each say whether the diagram shows them.

use archforge_diagram::commands::{Placement, check_line, draw_line, edges_showing, placement};
use archforge_diagram::{KeptResult, ProjectView};
use archforge_engine::{CommandError, Ctx, Params};
use archforge_mof::{Obj, PropId, Store, Value};
use serde_json::{Map, Value as Json, json};

use crate::commands::{name_of, uuid_of};
use crate::package_relationships::{Checks, UNKEPT};
use crate::{DEPENDENCY, PACKAGE_IMPORT, PACKAGE_MERGE, dependency, package_import, package_merge};

/// The kind of relationship a repeat is matched for; a kind is matched only by exactly its own
/// metaclass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// An ordinary dependency, client to supplier: exactly the metaclass Dependency, of one client
    /// and one supplier.
    Dependency,
    /// A package import, the importing package to the imported one, public or private alike
    /// (AR-602).
    PackageImport,
    /// A package merge, the receiving package to the merged one (AR-611).
    PackageMerge,
}

impl Kind {
    /// The relationship's two ends, from and to, when `r` is one of this kind that joins exactly two
    /// live elements; none for another metaclass, a specialised one included, or for one of several
    /// clients or suppliers, which joins no single pair.
    pub fn ends(self, store: &Store, r: Obj) -> Option<(Obj, Obj)> {
        match self {
            Kind::Dependency => {
                if store.class_of(r).ok() != Some(DEPENDENCY) {
                    return None;
                }
                Some((only_live(store, r, dependency::CLIENT)?, only_live(store, r, dependency::SUPPLIER)?))
            }
            // The importing package holds the import, which names the package it imports.
            Kind::PackageImport => {
                if store.class_of(r).ok() != Some(PACKAGE_IMPORT) {
                    return None;
                }
                crate::figures::ends(store, r)
            }
            // The receiving package holds the merge, which names the package it merges.
            Kind::PackageMerge => {
                if store.class_of(r).ok() != Some(PACKAGE_MERGE) {
                    return None;
                }
                crate::figures::ends(store, r)
            }
        }
    }

    /// The end of the pair `from` to `to` that a relationship of this kind names, and the property
    /// it names it by: a dependency's client, an import's imported package, the importing one
    /// holding the import, and a merge's merged package, the receiving one holding the merge. Those
    /// references are the only ones through which a match is found.
    fn found_through(self, from: Obj, to: Obj) -> (Obj, PropId) {
        match self {
            Kind::Dependency => (from, dependency::CLIENT),
            Kind::PackageImport => (to, package_import::IMPORTED_PACKAGE),
            Kind::PackageMerge => (to, package_merge::MERGED_PACKAGE),
        }
    }

    /// What else tells a candidate of this kind apart, beside its name and ends: nothing for a
    /// dependency; an import's visibility, `public` or `private`, null for one no import takes, as
    /// only a project edited by hand holds; a merge's current validation status, `status`, read
    /// with `checks` ([`crate::package_relationships::merge_status`]), whose check past its limits
    /// is refused.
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

    /// The kind as a refusal names it.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Kind::Dependency => "dependency",
            Kind::PackageImport => "package import",
            Kind::PackageMerge => "package merge",
        }
    }
}

/// The one live element `o` lists under `prop`; none when it lists no live one or more than one,
/// read only as far as the second.
fn only_live(store: &Store, o: Obj, prop: PropId) -> Option<Obj> {
    let values = store.list(o, prop).ok()?;
    let mut live = values.iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x));
    match (live.next(), live.next()) {
        (Some(one), None) => Some(one),
        _ => None,
    }
}

/// The live relationships of `kind` that join `from` to `to`, in that order, each once and in a
/// stable order; none when nothing does. Only identities count, never names.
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

/// A candidate as a command's result gives it: its id, its name (empty for none), its two ends'
/// ids under the names `ends` gives them, such as `client` and `supplier`, and its `detail`; an id
/// that cannot be read, as only a damaged store has, is refused, as is a merge whose check reaches
/// its limits, under the second end's name.
pub fn candidate_json(store: &Store, kind: Kind, r: Obj, ends: [&'static str; 2]) -> Result<Json, CommandError> {
    candidate_with(store, kind, r, ends, &mut Checks::new(&mut KeptResult::default(), UNKEPT, ends[1]))
}

/// [`candidate_json`] with a merge's status read with `checks`.
pub(crate) fn candidate_with(store: &Store, kind: Kind, r: Obj, ends: [&str; 2], checks: &mut Checks<'_>) -> Result<Json, CommandError> {
    let (from, to) = kind.ends(store, r).ok_or_else(|| CommandError::new("the relationship no longer joins two elements"))?;
    let mut out = json!({ "id": uuid_of(store, r)?, "name": name_of(store, r), "detail": Json::Object(kind.detail(store, r, checks)?) });
    if let Some(fields) = out.as_object_mut() {
        fields.insert(ends[0].to_string(), Json::String(uuid_of(store, from)?));
        fields.insert(ends[1].to_string(), Json::String(uuid_of(store, to)?));
    }
    Ok(out)
}

/// What a new relationship between two elements comes to once [`reuse`] has looked for one that
/// joins them already.
#[derive(Debug)]
pub(crate) enum Reuse {
    /// The one that joins them, reused and selected: how, `selected` (nothing changed) or
    /// `appearanceAdded` (its line added to the diagram and nothing else), and its candidate.
    Reused { relationship: Obj, outcome: &'static str, candidate: Json },
    /// Several join them and none is chosen: every candidate, nothing changed.
    Choice(Vec<Json>),
    /// None joins them: the caller adds one and, with a placement, draws its line there with
    /// [`draw_line`], whose refusal takes the new one back with the call.
    New(Option<Placement>),
}

/// The reuse step of an `.add` command for a relationship of `kind` from `from` to `to`, its
/// candidates' ends named `names` (AR-699, AR-700). It reads the chosen one under `existing`, as
/// [`crate::relations::chosen_match`] checks it, and the placement under `diagram`, `source` and
/// `target`, whose nodes must show the two ends as `diagram.connect` checks them; a merge
/// candidate's status is read with the view's kept checks, one past its limits refused under the
/// second end's name. With a placement,
/// each candidate also has `shown`, whether the diagram showed it before the call, and a match
/// reused that the diagram does not show gets its line there. A choice or a placement refused
/// changes nothing.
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
    // Every match joins the same two ends, so the first stands for all in the nodes' check.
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
