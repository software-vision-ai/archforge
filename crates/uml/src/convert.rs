//! Converting a relationship to another kind, previewed (AR-708): an ordinary dependency, a package
//! import or a package merge would become one of the other two, in any of the six directions, its
//! direction kept. The client, the importing package and the receiving package stand for one
//! another, and so do the supplier, the imported package and the merged package; no end moves, and
//! the end drawn from owns the result as its new kind has it (a package client its dependency, the
//! importing package its import, the receiving package its merge).
//!
//! The preview checks the new kind as adding it would: an import and a merge join two packages of
//! the model only, a classifier end refused as the wrong end; an import is public or private, said
//! explicitly and never assumed; a merge meets the merge rules about its two packages (401-1), and
//! every other merge rule is checked over the receiving package's merges as the model would store
//! them once the conversion is applied (AR-871), as adding a merge checks them: tried in the store
//! and taken back, so the preview answers the status, total and first page of findings applying it
//! answers. Such a rule never refuses the conversion (owner, 2026-12-03); only a check that reaches
//! its limits does. A relationship is never converted to the kind it is.
//!
//! It gives the ends with the roles they had and take, the final fields of the new relationship,
//! the fields the old one loses with their values, and what it stops doing in fixed sentences per
//! direction: an import's members no longer available (and no longer passed on, for a public
//! one), a merge's contribution gone, with no member list and no member deleted. Nothing changes:
//! the preview carries a token, the history and revision it was read on and a digest of everything
//! it says, which applying it (402-L1a) recomputes and compares.
//!
//! It also says, per diagram with its owning path, what becomes of the lines (AR-709): the
//! original's line is kept, with its style, waypoints and the labels the new kind has, and
//! retargeted; a label of a slot only the old kind has is removed, with its offset and the text it
//! shows, and one of a slot neither kind has is refused, never guessed at. Where a survivor chosen
//! in its place (402-K3) has a line beside it, that line is removed and its note links moved onto
//! the kept line, a note linked to both keeping its link to the kept line alone; a diagram showing
//! only the survivor stays as it is. A relationship shown twice in one diagram is refused, naming
//! the lines, and no line is ever created. The lines before and after are counted.
//!
//! And what becomes of the model's references to it (AR-710): the comments it owns keep their
//! identity and pass to the new relationship, after a survivor's own; every reference to it, a
//! comment's annotation and a constraint's constrained element among them, is redirected where
//! the field takes the new kind, and refused naming the referrer and the field where it does not;
//! a stereotype applied to it is kept where the stereotype extends a metaclass the new kind is,
//! its values unchanged, and refused otherwise, as is one the survivor carries with other values.
//!
//! An existing relationship of the new kind that joins the same two ends in the same order is
//! reused in place of a new one (AR-711), never a parallel one made beside it: the one chosen under
//! `survivor`, or, with none chosen, the only one; several are refused until one is chosen, and none
//! is ever picked by its place in a list or its name. The final values start from the survivor's own
//! (Decision 21): the values asked for, an import's `visibility`, are only requested and shown beside
//! them, and a final visibility given explicitly is listed as a change to the survivor.
//!
//! Applying it (AR-712) previews again and applies only what the preview lists, refused when its
//! token is not the new preview's: the new relationship made with a fresh id, the original's
//! comments, references, stereotype applications and lines moved onto it, and the original
//! retired, as one undo step. A preview that reuses a survivor (AR-714) writes the final values it
//! lists to the survivor and moves the same onto it instead, joining what it holds already: a
//! comment's or a constraint's reference to both keeps the survivor's alone, a stereotype it carries
//! keeps its own application, and where both are drawn the original's line takes the survivor's
//! place (Decision 25), the survivor's line removed with its note links moved or, for a note linked
//! to both, removed. A survivor removed, reconnected or changed since the review changes what the
//! preview says, so its token is refused and never another relationship reused in its place.
//!
//! A token is applied once (AR-713): the session's view numbers each preview's token and keeps the
//! number with its digest, and an apply keeps the token it used, the last
//! [`TOKENS_KEPT`](archforge_diagram::TOKENS_KEPT) of each, so a retry is refused with the earlier
//! result's ids and nothing applied twice, also after Undo. A token without a preview's parts is
//! refused as no preview's, and one whose number the session did not give for its digest, or gave
//! too long ago to tell whether it was applied, as one it cannot vouch for. Nothing of it is saved.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hasher};

use archforge_diagram::{DiagramView, KeptResult, ProjectView, SpentToken, diagram, edge, label};
use archforge_engine::{CommandError, Ctx, End, Params, Reason, Revision};
use archforge_mof::{ClassId, Invalid, Obj, PropId, Store, TypeRef, Value};
use serde_json::{Value as Json, json};

use crate::applications::name_or_id;
use crate::commands::{a_what, fail, fault, packaged_visibility, refuse, refuse_unseen, short, text, uuid_of, what};
use crate::matches::{Kind, candidate_with, existing_matches};
use crate::package_relationships::{
    Checks, IMPORT_VISIBILITIES, UNKEPT, bounded_path_of, merge_problem, merge_validation, merge_validation_of, validated, visibility_of,
};
use crate::{DEPENDENCY, PACKAGE, PACKAGE_IMPORT, PACKAGE_MERGE, VisibilityKind, applications, comment, element, named_element, profiles};

type R = Result<Json, CommandError>;

/// The kinds a relationship is converted between, as `target_kind` names them.
pub const TARGET_KINDS: [&str; 3] = ["dependency", "package_import", "package_merge"];

/// The kind `r` is of when a conversion takes it: exactly an ordinary dependency, a package import
/// or a package merge, never a usage or another specialised dependency.
fn kind_of(store: &Store, r: Obj) -> Option<Kind> {
    match store.class_of(r).ok()? {
        c if c == DEPENDENCY => Some(Kind::Dependency),
        c if c == PACKAGE_IMPORT => Some(Kind::PackageImport),
        c if c == PACKAGE_MERGE => Some(Kind::PackageMerge),
        _ => None,
    }
}

/// The kind as `target_kind` names it.
fn param_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Dependency => TARGET_KINDS[0],
        Kind::PackageImport => TARGET_KINDS[1],
        Kind::PackageMerge => TARGET_KINDS[2],
    }
}

/// The metaclass of the kind.
fn class(kind: Kind) -> ClassId {
    match kind {
        Kind::Dependency => DEPENDENCY,
        Kind::PackageImport => PACKAGE_IMPORT,
        Kind::PackageMerge => PACKAGE_MERGE,
    }
}

/// The roles of a kind's two ends, the one it is drawn from first, as its commands name them.
fn roles(kind: Kind) -> [&'static str; 2] {
    match kind {
        Kind::Dependency => ["client", "supplier"],
        Kind::PackageImport => ["importing_package", "imported_package"],
        Kind::PackageMerge => ["receiving_package", "merged_package"],
    }
}

/// Refuses, under `target_kind`, an end of `ends` that the kind `to` does not join: a package or a
/// classifier of the model for a dependency, a package of the model for an import or a merge; the
/// end named by its role in `from`, typed as the wrong end of the new kind, as adding one refuses
/// it (400-2, 401-1). A relationship on one element alone, as only a damaged document holds, is
/// refused as adding one would be.
fn check_ends(store: &Store, (from, to): (Kind, Kind), ends: (Obj, Obj)) -> Result<(), CommandError> {
    let joins = if to == Kind::Dependency { "packages and classifiers" } else { "two packages" };
    let fits = |c| c == PACKAGE || (to == Kind::Dependency && crate::is_classifier(c));
    for ((o, end), role) in [(ends.0, End::Source), (ends.1, End::Target)].into_iter().zip(roles(from)) {
        if !store.class_of(o).is_ok_and(fits) || !crate::constraints::in_model(store, o) {
            let message = format!("the {role} is {}; a {} joins {joins} of this model only", a_what(store, o), to.word());
            return Err(refuse("target_kind", message).because(Reason::WrongEnd { relationship: to.word(), end, kind: what(store, o) }));
        }
    }
    if ends.0 == ends.1 {
        let why = match to {
            Kind::Dependency => Reason::DependsOnItself { kind: what(store, ends.0) },
            _ => Reason::Itself { relationship: to.word(), kind: "package" },
        };
        return Err(refuse("target_kind", format!("the {} would join {} to itself", to.word(), a_what(store, ends.0))).because(why));
    }
    Ok(())
}

/// The new relationship a conversion makes, with what only its kind takes.
#[derive(Debug, Clone, Copy)]
enum Making {
    Dependency,
    /// An import, of its visibility.
    Import(VisibilityKind),
    Merge,
}

impl Making {
    /// The visibility a new import takes; none for the other kinds.
    fn visibility(self) -> Option<VisibilityKind> {
        if let Making::Import(v) = self { Some(v) } else { None }
    }
}

/// The relationship a conversion to `to` makes, with the visibility it takes: public or private,
/// required for an import and refused for the other two kinds, which take none here.
fn making(p: &Params, to: Kind) -> Result<Making, CommandError> {
    match (to, p.str("visibility").is_some()) {
        (Kind::PackageImport, true) => crate::package_relationships::visibility(p).map(Making::Import),
        (Kind::PackageImport, false) => {
            let message = "a package import is public or private; give its visibility, which is never assumed";
            Err(refuse("visibility", message).because(Reason::VisibilityNeeded))
        }
        (_, true) => Err(refuse_unseen("visibility", format!("a {} takes no visibility here; leave it out", to.word()))),
        (Kind::Dependency, false) => Ok(Making::Dependency),
        (Kind::PackageMerge, false) => Ok(Making::Merge),
    }
}

/// What the conversion `plan` lists is checked to once applied to `store`, read at `at`: for a
/// merge, new or reused, every merge rule over the merges of its receiving package as the model
/// stores them, answered as `uml.package-merge.add` answers it ([`validated`],
/// [`merge_validation`]), a broken rule never refused and a check that reaches its limits refused
/// under `target_kind`; for a dependency or an import, which meet every rule checked already, no
/// violations. Given the merge `made` that the conversion applied left in the store, its findings
/// past the first page get the cursor that continues them (AR-628, [`merge_validation_of`]); a
/// conversion tried and taken back gives none, as no model holds it.
fn validation(store: &Store, plan: &Plan, at: Revision, made: Option<Obj>) -> R {
    if !matches!(plan.making, Making::Merge) {
        return Ok(json!({ "status": "noViolations", "total": 0, "findings": [] }));
    }
    let checked = validated(store, plan.ends.0, at, "target_kind")?;
    match made {
        Some(m) => merge_validation_of(store, at.history, m, &checked),
        None => Ok(merge_validation(&checked)),
    }
}

/// The id a preview names the merge a conversion makes by in its findings, the nil id: the merge
/// has none until the conversion is applied, and the one it is tried with ([`tried`]) is another
/// in each preview.
const UNMADE: &str = "00000000-0000-0000-0000-000000000000";

/// [`validation`] of the conversion `plan` lists, before it is applied: for a merge, the conversion
/// made in `store` ([`convert`]), checked and taken back, nothing of it left in the store or in the
/// change the call records; a new merge, which it makes with a fresh id, named [`UNMADE`]. A store
/// that cannot take it back fails, refusing every change from then on.
fn tried(store: &mut Store, plan: &Plan, at: Revision) -> R {
    if !matches!(plan.making, Making::Merge) {
        return validation(store, plan, at, None);
    }
    let mut checked = None;
    let back = store.transaction(|s| {
        let made = convert(s, plan).and_then(|made| uuid_of(s, made));
        checked = Some(made.and_then(|made| Ok((made, validation(s, plan, at, None)?))));
        Err::<(), _>(Invalid::Refused("a conversion tried for its merge rules is taken back".into()))
    });
    let (made, mut validation) = match (back, checked) {
        (Err(Invalid::Refused(_)), Some(checked)) => checked?,
        (Err(e), _) => return Err(fail(e)),
        (Ok(()), _) => return Err(fault("a conversion tried for its merge rules was not taken back")),
    };
    if plan.survivor.is_none() {
        let subjects = validation["findings"].as_array_mut().into_iter().flatten().filter_map(|f| f["subjects"].as_array_mut());
        for subject in subjects.flatten().filter(|s| **s == *made) {
            *subject = Json::from(UNMADE);
        }
    }
    Ok(validation)
}

/// The new relationship's own fields, held by `owner`: a dependency's name, empty, no name
/// expression, and the public visibility a new one has, as `uml.dependency.add` leaves it; an
/// import's visibility, `visibility`; a merge has none. With a survivor they are the values requested.
fn final_values(store: &Store, to: Kind, owner: Obj, visibility: Option<VisibilityKind>) -> R {
    let owner = uuid_of(store, owner)?;
    Ok(match to {
        Kind::Dependency => json!({ "owner": owner, "name": "", "name_expression": Json::Null, "visibility": VisibilityKind::Public.literal() }),
        Kind::PackageImport => json!({ "owner": owner, "visibility": visibility.map(VisibilityKind::literal) }),
        Kind::PackageMerge => json!({ "owner": owner }),
    })
}

/// The fields of `r`, of the kind `from`, that the new kind has not, each with its value, only those
/// it holds: a dependency's name, its name expression (by its id) and its own visibility; an
/// import's visibility. A merge has none.
fn removed(store: &Store, from: Kind, r: Obj) -> Result<Vec<Json>, CommandError> {
    let field = |name: &str, value: &str| json!({ "field": name, "value": value });
    let mut out = Vec::new();
    match from {
        Kind::Dependency => {
            let (name, expression, visibility) = dependency_fields(store, r)?;
            if !name.is_empty() {
                out.push(field("name", &name));
            }
            out.extend(expression.map(|e| field("name_expression", &e)));
            out.extend(visibility.map(|v| field("visibility", v.literal())));
        }
        Kind::PackageImport => out.extend(visibility_of(store, r).map(|v| field("visibility", v.literal()))),
        Kind::PackageMerge => {}
    }
    Ok(out)
}

/// A dependency's own fields as a conversion reads them: its name, empty for none, its name
/// expression's id and its own visibility, each none where it holds none.
fn dependency_fields(store: &Store, r: Obj) -> Result<(String, Option<String>, Option<VisibilityKind>), CommandError> {
    let expression = match store.get(r, named_element::NAME_EXPRESSION) {
        Ok(Value::Ref(e)) => Some(uuid_of(store, e)?),
        _ => None,
    };
    Ok((crate::commands::name_of(store, r), expression, packaged_visibility(store, r)))
}

/// The existing relationships of the kind `to` that join `ends` in their order (402-D1), and the one
/// a conversion reuses in place of a new one (Decision 20): the one chosen under `survivor`, refused
/// under it when it is not among them, naming those that are; with none chosen, the only one, or
/// none. Several with none chosen are refused, naming them all, as none is ever picked by its place.
fn survivor_of(store: &Store, p: &Params, to: Kind, ends: (Obj, Obj)) -> Result<(Vec<Obj>, Option<Obj>), CommandError> {
    let found = existing_matches(store, to, ends.0, ends.1);
    let survivor = match (p.str("survivor"), &found[..]) {
        (Some(chosen), _) => {
            let picked = crate::relations::chosen_match(store, to, &found, chosen, ends);
            Some(picked.map_err(|e| CommandError { key: Some("survivor".to_string()), ..e })?)
        }
        (None, [] | [_]) => found.first().copied(),
        (None, _) => {
            let ids = found.iter().map(|r| uuid_of(store, *r)).collect::<Result<Vec<_>, _>>()?;
            let (a, b) = (name_or_id(store, ends.0), name_or_id(store, ends.1));
            let said = format!("{} join {a} to {b} as a {} already; choose one of them as survivor", ids.join(", "), to.word());
            return Err(refuse("survivor", said).because(Reason::SurvivorNeeded { candidates: ids.into_iter().map(Box::from).collect() }));
        }
    };
    Ok((found, survivor))
}

/// The refusal of a final visibility without a package import reused to take it.
const NO_REUSE: &str = "only an existing package import reused in the relationship's place takes a final visibility; leave it out";

/// The final visibility of a package import reused in the relationship's place (Decision 21), which
/// changes the import's own; none when left out, the import keeping its own. Refused for a new
/// relationship, whose values are those asked for, and for a dependency or a merge reused.
fn final_visibility(p: &Params, to: Kind, survivor: Option<Obj>) -> Result<Option<VisibilityKind>, CommandError> {
    let Some(word) = p.str("final_visibility") else { return Ok(None) };
    if to != Kind::PackageImport || survivor.is_none() {
        return Err(refuse_unseen("final_visibility", NO_REUSE));
    }
    // The parameter's choices refuse another word before the handler runs; one is still refused.
    let v = IMPORT_VISIBILITIES.into_iter().find(|v| v.literal() == word);
    v.map(Some).ok_or_else(|| refuse_unseen("final_visibility", format!("{:?} is not public or private", short(word))))
}

/// The fields of `s`, the relationship of the kind `to` reused, as it holds them: its `owner`, which
/// never changes, and the fields [`final_values`] gives a new one, each null where it holds none.
fn existing_values(store: &Store, to: Kind, s: Obj) -> R {
    let owner = store.container(s).ok().flatten().map(|(o, _)| uuid_of(store, o)).transpose()?;
    Ok(match to {
        Kind::Dependency => {
            let (name, expression, visibility) = dependency_fields(store, s)?;
            json!({ "owner": owner, "name": name, "name_expression": expression, "visibility": visibility.map(VisibilityKind::literal) })
        }
        Kind::PackageImport => json!({ "owner": owner, "visibility": visibility_of(store, s).map(VisibilityKind::literal) }),
        Kind::PackageMerge => json!({ "owner": owner }),
    })
}

/// The final values of a survivor whose own are `existing` (Decision 21): its own, but `visibility`
/// where one is given as final; and each change that makes to its own, by its `field` with its
/// `existing` and `final` value. A final value equal to its own changes nothing.
fn reviewed(existing: &Json, visibility: Option<VisibilityKind>) -> (Json, Vec<Json>) {
    let mut out = existing.clone();
    if let (Some(v), Some(fields)) = (visibility, out.as_object_mut()) {
        fields.insert("visibility".to_string(), Json::from(v.literal()));
    }
    let changed = out.as_object().into_iter().flatten().filter(|(k, v)| existing.get(k.as_str()) != Some(*v));
    let changes = changed.map(|(k, v)| json!({ "field": k, "existing": existing[k.as_str()], "final": v })).collect();
    (out, changes)
}

/// What `r`, of the kind `from`, stops doing, each loss by its code and in its fixed sentence,
/// never a list of members: an import's members no longer available in the importing package and,
/// for a public import, no longer passed on; a merge's contribution, though no member is deleted.
/// A dependency loses nothing beyond its fields.
fn losses(store: &Store, from: Kind, r: Obj) -> Vec<Json> {
    let loss = |code: &str, said: &str| json!({ "loss": code, "said": said });
    match from {
        Kind::Dependency => Vec::new(),
        Kind::PackageImport => {
            let mut out = vec![loss(
                "importAvailability",
                "The imported package's members are no longer available in the importing package through this import.",
            )];
            if visibility_of(store, r) == Some(VisibilityKind::Public) {
                out.push(loss("importReexport", "The importing package no longer passes the imported members on to the packages that import it."));
            }
            out
        }
        Kind::PackageMerge => vec![loss(
            "mergeContribution",
            "The receiving package no longer takes in the merged package's contents; no member of either package is deleted.",
        )],
    }
}

/// What applying a preview does, read once with it ([`body`]) so the conversion applied is exactly
/// the one the preview lists.
struct Plan {
    /// The relationship converted.
    original: Obj,
    /// Its two ends, the one drawn from first, which the new relationship joins in that order.
    ends: (Obj, Obj),
    /// The package that holds the new relationship.
    owner: Obj,
    /// The relationship it makes.
    making: Making,
    /// The relationship of the new kind reused in its place (402-K3), none for a new one.
    survivor: Option<Obj>,
    /// The survivor's final visibility, given explicitly for an import reused (Decision 21); none
    /// leaves its own.
    final_visibility: Option<VisibilityKind>,
    /// What becomes of the model's references to it.
    references: ReferenceChanges,
    /// What becomes of its lines.
    appearances: Vec<DiagramChange>,
}

/// The preview of converting the relationship under `relationship` to `target_kind`, without its
/// token: what [`digest`] covers, which applying it (402-L1a) recomputes from the same parameters,
/// and the [`Plan`] that applies it. Every refusal names its parameter, and nothing changes either
/// way.
fn body(store: &Store, view: &impl DiagramView, p: &Params) -> Result<(Json, Plan), CommandError> {
    let key = "relationship";
    let r = crate::commands::live_element_of(store, p, key)?;
    let from =
        kind_of(store, r).ok_or_else(|| refuse_unseen(key, format!("{} is no dependency, package import or package merge", short(text(p, key)))))?;
    let ends = from.ends(store, r).ok_or_else(|| refuse_unseen(key, format!("the {} joins no one element to one other", from.word())))?;
    let word = text(p, "target_kind");
    let kinds = [Kind::Dependency, Kind::PackageImport, Kind::PackageMerge];
    // The parameter's choices refuse another word before the handler runs; one is still refused
    // here rather than read as another kind, as an import's visibility is.
    let to = kinds
        .into_iter()
        .find(|k| param_word(*k) == word)
        .ok_or_else(|| refuse_unseen("target_kind", format!("{:?} is no kind to convert to", short(word))))?;
    if to == from {
        let message = format!("the relationship is a {} already; choose another kind", from.word());
        return Err(refuse("target_kind", message).because(Reason::SameKind { relationship: from.word() }));
    }
    let making = making(p, to)?;
    let visibility = making.visibility();
    check_ends(store, (from, to), ends)?;
    let (found, survivor) = survivor_of(store, p, to, ends)?;
    let final_visibility = final_visibility(p, to, survivor)?;
    if to == Kind::PackageMerge
        && let Some(refused) = merge_problem(store, ends, None, "target_kind")
    {
        return Err(refused);
    }
    // The end drawn from owns the new relationship: an import's and a merge's, and a dependency's
    // when it is a package, as every end checked here is but a damaged document's.
    let owner = if to == Kind::Dependency { crate::relations::dependency_owner(store, ends.0, key)? } else { ends.0 };
    let requested = final_values(store, to, owner, visibility)?;
    let existing = survivor.map(|s| existing_values(store, to, s)).transpose()?;
    let (values, changes) = existing.as_ref().map_or_else(|| (requested.clone(), Vec::new()), |e| reviewed(e, final_visibility));
    // A merge candidate's status is its receiving package's check, one for every candidate here.
    let mut kept = KeptResult::default();
    let mut checks = Checks::new(&mut kept, UNKEPT, "target_kind");
    let mut candidate = |c: Obj| candidate_with(store, to, c, roles(to), &mut checks);
    let mut chosen = survivor.map(&mut candidate).transpose()?;
    if let Some(fields) = chosen.as_mut().and_then(Json::as_object_mut) {
        fields.insert("action".to_string(), Json::from("Reuse existing and remove original"));
    }
    let references = references(store, r, class(to), survivor)?;
    let appearances = appearance(store, view, r, class(to), survivor)?;
    let [comments, redirected, carried] = references_json(store, &references)?;
    let end = |o: Obj, i: usize| -> R {
        Ok(json!({ "id": uuid_of(store, o)?, "path": &*bounded_path_of(store, o), "role": roles(from)[i], "becomes": roles(to)[i] }))
    };
    let out = json!({
        "relationship": uuid_of(store, r)?,
        "kind": param_word(from),
        "target_kind": param_word(to),
        "ends": [end(ends.0, 0)?, end(ends.1, 1)?],
        "candidates": found.into_iter().map(candidate).collect::<Result<Vec<_>, _>>()?,
        "survivor": chosen,
        "existing": existing,
        "requested": requested,
        "final": values,
        "changes": changes,
        "removed": removed(store, from, r)?,
        "losses": losses(store, from, r),
        // What applying it breaks, which [`previewed`] tries.
        "validation": Json::Null,
        "comments": comments,
        "references": redirected,
        "applications": carried,
        "appearances": appearances_json(store, r, &appearances)?,
    });
    Ok((out, Plan { original: r, ends, owner, making, survivor, final_visibility, references, appearances }))
}

/// What a conversion does to the lines of one diagram that shows the relationship converted or the
/// survivor chosen in its place (402-K3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramChange {
    /// The diagram.
    pub diagram: Obj,
    /// The original's line, kept with its style, waypoints and the labels the new kind has, and
    /// retargeted to the new relationship or the survivor; none where only the survivor shows.
    pub kept: Option<Obj>,
    /// The survivor's line: removed where the original's is kept, else left as it is.
    pub survivor_line: Option<Obj>,
    /// The note links, each with its note, moved from the survivor's removed line onto the kept one.
    pub redirected: Vec<(Obj, Obj)>,
    /// The note links, each with its note, on the survivor's removed line whose note is linked to
    /// the kept line already: removed, the link to the kept line staying.
    pub removed_links: Vec<(Obj, Obj)>,
    /// The kept line's labels of a slot the old kind has and the new kind has not.
    pub removed_labels: Vec<Obj>,
}

/// The lines of `r` by the diagram they are in; a diagram with more than one is refused as an
/// integrity error naming them, as no diagram command draws a relationship twice.
fn lines_of(store: &Store, r: Obj) -> Result<BTreeMap<Obj, Obj>, CommandError> {
    let mut by: BTreeMap<Obj, Vec<Obj>> = BTreeMap::new();
    for e in archforge_diagram::views_of(store, r).1 {
        if let Some(d) = archforge_diagram::diagram_of(store, e) {
            by.entry(d).or_default().push(e);
        }
    }
    let mut out = BTreeMap::new();
    for (d, lines) in by {
        if let [one] = lines[..] {
            out.insert(d, one);
            continue;
        }
        let mut edges = lines.iter().map(|e| uuid_of(store, *e)).collect::<Result<Vec<_>, _>>()?;
        edges.sort();
        let said = format!(
            "the diagram {} shows the relationship as {} lines, {}; remove the extra ones first",
            uuid_of(store, d)?,
            edges.len(),
            edges.join(", ")
        );
        let edges = edges.into_iter().map(Box::from).collect();
        return Err(refuse("relationship", said).because(Reason::DuplicateAppearanceIntegrity { diagram: name_or_id(store, d).into(), edges }));
    }
    Ok(out)
}

/// The note links on the line `line`, each with its note, the other end, in either direction: only a
/// note's link ends on a line, a relationship's line ending on two nodes.
fn links_of(store: &Store, line: Obj) -> Vec<(Obj, Obj)> {
    let other = |link: Obj, prop| store.get(link, prop).ok().and_then(|v| v.as_ref());
    let mut out = Vec::new();
    for (link, prop) in store.referrers(line) {
        let note = match prop {
            p if p == edge::SOURCE => other(link, edge::TARGET),
            p if p == edge::TARGET => other(link, edge::SOURCE),
            _ => None,
        };
        if let Some(note) = note {
            out.push((link, note));
        }
    }
    out
}

/// The labels of the kept line `line` of `original` that a relationship of the class `target` has
/// no slot for: a slot of the original's kind, removed; a slot neither kind has is refused, as what
/// it shows cannot be weighed. A slot the new kind has stays where it is.
fn removed_labels(store: &Store, (original, target): (Obj, ClassId), (d, line): (Obj, Obj)) -> Result<Vec<Obj>, CommandError> {
    let from = store.class_of(original).map(crate::figures::text_slots).unwrap_or_default();
    let mut out = Vec::new();
    for l in store.list(line, edge::LABEL).unwrap_or_default().iter().filter_map(Value::as_ref) {
        let slot = archforge_diagram::rules::text(store, l, label::KIND);
        if crate::figures::text_slots(target).contains(&slot.as_str()) {
            continue;
        }
        if !from.contains(&slot.as_str()) {
            let said = format!("the line {} has a label of the unknown text slot {:?}; remove it first", uuid_of(store, line)?, short(&slot));
            let why = Reason::InvalidLabelSlot { slot: short(&slot).into(), diagram: name_or_id(store, d).into() };
            return Err(refuse("relationship", said).because(why));
        }
        out.push(l);
    }
    Ok(out)
}

/// The refusal of the reference of `o` to the relationship converted through its field `field`,
/// which `why` the new kind cannot take, naming the referrer and the field: never skipped, as a
/// reference left on the old relationship would be lost when it is retired.
fn unmapped(store: &Store, o: Obj, field: &str, why: &str) -> CommandError {
    let referrer = name_or_id(store, o);
    let kind = store.class_of(o).map(|c| store.universe().class_name(c)).unwrap_or_default();
    let said = format!("the {kind} {referrer} refers to the relationship as its {field}, {why}");
    refuse("target_kind", said).because(Reason::UnsupportedReferenceMapping { referrer: referrer.into(), field: field.into() })
}

/// The field `prop` through which `o` refers to the relationship converted, as the metamodels
/// declare it. One none declares is refused as a reference no conversion maps, named by its id:
/// the store records a reference only when it is set through a declared property of the
/// referrer's class (`Store::set` and `Store::insert` check it, as reading a document does), so
/// none reaches here, and none is ever skipped.
fn field_of(store: &Store, o: Obj, prop: PropId) -> Result<&archforge_mof::Property, CommandError> {
    let u = store.universe();
    u.prop(prop).ok_or_else(|| unmapped(store, o, &u.prop_name(prop), "which no metamodel of this project declares; change that first"))
}

/// What converting `original` to a relationship of the class `target`, or to the `survivor` of that
/// class chosen in its place (402-K3), does to the diagrams: a change for each diagram that shows
/// either, ordered by the diagram's owning path, then its name, then its id. A diagram showing one
/// of them twice is refused as an integrity error, and a kept line on a diagram whose kind cannot
/// show the new kind is refused as not shown, as is a label slot neither kind has.
pub fn appearance(
    store: &Store,
    view: &impl DiagramView,
    original: Obj,
    target: ClassId,
    survivor: Option<Obj>,
) -> Result<Vec<DiagramChange>, CommandError> {
    let kept = lines_of(store, original)?;
    let survivors = match survivor {
        Some(s) => lines_of(store, s)?,
        None => BTreeMap::new(),
    };
    let mut out = Vec::new();
    for d in kept.keys().chain(survivors.keys()).copied().collect::<BTreeSet<Obj>>() {
        let (kept, survivor_line) = (kept.get(&d).copied(), survivors.get(&d).copied());
        let mut change =
            DiagramChange { diagram: d, kept, survivor_line, redirected: Vec::new(), removed_links: Vec::new(), removed_labels: Vec::new() };
        if let Some(line) = kept {
            let kind = archforge_diagram::rules::text(store, d, diagram::KIND);
            if !view.connects(&kind, target) {
                let said = format!(
                    "{} cannot show the line as the new kind; remove it from {} first",
                    archforge_diagram::a_diagram(&kind),
                    uuid_of(store, d)?
                );
                return Err(refuse("target_kind", said).because(Reason::NotShown { name: name_or_id(store, original) }));
            }
            change.removed_labels = removed_labels(store, (original, target), (d, line))?;
            let mut notes: BTreeSet<Obj> = links_of(store, line).into_iter().map(|(_, note)| note).collect();
            for (link, note) in survivor_line.map(|s| links_of(store, s)).unwrap_or_default() {
                if notes.insert(note) { change.redirected.push((link, note)) } else { change.removed_links.push((link, note)) }
            }
        }
        out.push(change);
    }
    let key = |c: &DiagramChange| {
        let path = store.get(c.diagram, diagram::ELEMENT).ok().and_then(|v| v.as_ref()).map(|e| bounded_path_of(store, e));
        (path, crate::commands::name_of(store, c.diagram), store.uuid(c.diagram).ok())
    };
    out.sort_by_cached_key(key);
    Ok(out)
}

/// The changes to the diagrams of converting `original` as a preview says them: each diagram by its
/// id, name and owning path; the `kept` line as `diagram.get` gives it, with the labels it keeps;
/// the survivor's line, the lines removed, the note links redirected and removed, each with its
/// note, the labels removed with their slot, place, offset and the text they show; and the count of
/// lines before and after.
pub fn appearances_json(store: &Store, original: Obj, changes: &[DiagramChange]) -> R {
    let id = |o: Obj| uuid_of(store, o);
    let link = |(l, n): &(Obj, Obj)| -> R { Ok(json!({ "link": id(*l)?, "note": id(*n)? })) };
    let mut out = Vec::with_capacity(changes.len());
    for c in changes {
        let removed: BTreeSet<String> = c.removed_labels.iter().map(|l| id(*l)).collect::<Result<_, _>>()?;
        let mut kept = c.kept.map_or(Json::Null, |e| archforge_diagram::commands::edge_json(store, e));
        let mut gone = Vec::new();
        if let Some(Json::Array(labels)) = kept.get_mut("labels") {
            for mut l in std::mem::take(labels) {
                if !l["id"].as_str().is_some_and(|i| removed.contains(i)) {
                    labels.push(l);
                } else if let Some(fields) = l.as_object_mut() {
                    let slot = fields.get("kind").and_then(Json::as_str).unwrap_or_default();
                    fields.insert("text".into(), Json::from(crate::figures::slot_text(store, original, slot)));
                    gone.push(l);
                }
            }
        }
        let removed_edges = if c.kept.is_some() { c.survivor_line.into_iter().map(id).collect::<Result<Vec<_>, _>>()? } else { Vec::new() };
        let path = store.get(c.diagram, diagram::ELEMENT).ok().and_then(|v| v.as_ref()).map(|e| bounded_path_of(store, e).to_string());
        out.push(json!({
            "diagram": id(c.diagram)?,
            "name": crate::commands::name_of(store, c.diagram),
            "path": path,
            "kept": kept,
            "survivor_line": c.survivor_line.map(id).transpose()?,
            "removed_edges": removed_edges,
            "redirected_links": c.redirected.iter().map(link).collect::<Result<Vec<_>, _>>()?,
            "removed_links": c.removed_links.iter().map(link).collect::<Result<Vec<_>, _>>()?,
            "removed_labels": gone,
            "before": usize::from(c.kept.is_some()) + usize::from(c.survivor_line.is_some()),
            "after": 1,
        }));
    }
    Ok(Json::Array(out))
}

/// What a conversion does to the model's references to the relationship converted (AR-710).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReferenceChanges {
    /// The comments the result owns, each with whether the survivor owns it already: the
    /// survivor's first, in its order, then the original's, moved over in theirs, each the same
    /// comment, never joined to another.
    pub comments: Vec<(Obj, bool)>,
    /// The references redirected to the result, each its referrer and field, and whether the
    /// field lists the survivor already, so the reference to the original goes, not doubled.
    pub redirected: Vec<(Obj, PropId, bool)>,
    /// The stereotype applications carried over, each with the survivor's application of the
    /// same stereotype, with the same values, that it joins, when the survivor carries one.
    pub applications: Vec<(Obj, Option<Obj>)>,
}

/// Whether `stereotype` extends a metaclass that the class `target` is or specializes, by UML's
/// name, as a document may hold one extending `Dependency` or `DirectedRelationship`.
fn extends(store: &Store, stereotype: Obj, target: ClassId) -> bool {
    let u = store.universe();
    profiles::extensions(store, stereotype).into_iter().any(|e| {
        let name = crate::commands::name_of(store, e.metaclass);
        u.classes().any(|c| u.class_name(c) == name && u.conforms(target, TypeRef::Class(c)))
    })
}

/// The stereotype applications on `original` as a conversion to the class `target` carries them,
/// each with the `survivor`'s application of the same stereotype it joins. One whose stereotype
/// extends no metaclass the new kind is, is refused; so is one the survivor carries with other
/// values of a property, as an element takes a stereotype once. The values themselves stay valid:
/// they are read by the stereotype's properties, which the conversion leaves as they are.
fn carried(store: &Store, original: Obj, target: ClassId, survivor: Option<Obj>) -> Result<Vec<(Obj, Option<Obj>)>, CommandError> {
    let mut out = Vec::new();
    for (s, instance) in applications::applied_to(store, original) {
        let stereotype = name_or_id(store, s);
        if !extends(store, s, target) {
            let metaclass = store.universe().class_name(target);
            let said = format!(
                "the stereotype {stereotype} applied to the relationship extends no metaclass a {metaclass} is; remove it from the relationship first"
            );
            let why = Reason::InapplicableStereotype { stereotype: stereotype.into(), metaclass: metaclass.into() };
            return Err(refuse("target_kind", said).because(why));
        }
        let joins = survivor.and_then(|v| applications::application(store, v, s));
        let differs = |j| {
            profiles::properties(store, s)
                .into_iter()
                .find(|p| applications::value_texts(store, instance, *p) != applications::value_texts(store, j, *p))
        };
        if let Some(p) = joins.and_then(differs) {
            let property = name_or_id(store, p);
            let said = format!("the stereotype {stereotype} is applied to the survivor too, with other values of {property}; make them agree first");
            return Err(refuse("survivor", said).because(Reason::ConflictingStereotype { stereotype: stereotype.into(), property: property.into() }));
        }
        out.push((instance, joins));
    }
    Ok(out)
}

/// What converting `original` to a relationship of the class `target`, or to the `survivor` of
/// that class chosen in its place (402-K3), does to the model's references to it: its comments
/// after the survivor's; every reference to it but its lines (see [`appearance`]) and its
/// stereotype applications (`carried`) redirected, ordered by the referrer's id and the field,
/// where the field takes the new kind, and refused naming the referrer and the field where it does
/// not, as a dependency's supplier takes no import.
pub fn references(store: &Store, original: Obj, target: ClassId, survivor: Option<Obj>) -> Result<ReferenceChanges, CommandError> {
    let owned = |o: Obj| store.list(o, element::OWNED_COMMENT).unwrap_or_default().iter().filter_map(Value::as_ref).collect::<Vec<_>>();
    let mut comments: Vec<(Obj, bool)> = survivor.map(owned).unwrap_or_default().into_iter().map(|c| (c, true)).collect();
    comments.extend(owned(original).into_iter().map(|c| (c, false)));
    let applied = |link: Obj| {
        store.get(link, archforge_core::link::SOURCE).ok().and_then(|v| v.as_ref()).is_some_and(|i| applications::is_application(store, i))
    };
    let u = store.universe();
    let mut redirected = Vec::new();
    for (o, prop) in store.referrers(original) {
        if prop == edge::ELEMENT || (prop == archforge_core::link::TARGET && applied(o)) {
            continue;
        }
        let field = field_of(store, o, prop)?;
        if !u.conforms(target, field.ty) {
            let said = format!("which a {} cannot be; change that first", u.class_name(target));
            return Err(unmapped(store, o, &field.name, &said));
        }
        let joins = survivor.is_some_and(|s| store.list(o, prop).unwrap_or_default().contains(&Value::Ref(s)));
        redirected.push((o, prop, joins));
    }
    redirected.sort_by_cached_key(|(o, prop, _)| (store.uuid(*o).ok(), *prop));
    Ok(ReferenceChanges { comments, redirected, applications: carried(store, original, target, survivor)? })
}

/// The changes to the model's references as a preview says them: the `comments`, each by its id
/// with its body and whether it is the survivor's or moved from the original; the `references`
/// redirected, each its referrer's id, UML's name of the field, and whether the field lists the
/// survivor already; and the stereotype `applications` carried over, each by its id with its
/// stereotype's id and name and the survivor's application it joins.
pub fn references_json(store: &Store, changes: &ReferenceChanges) -> Result<[Json; 3], CommandError> {
    let id = |o: Obj| uuid_of(store, o);
    let mut comments = Vec::with_capacity(changes.comments.len());
    for (c, survivor) in &changes.comments {
        let body = store.get(*c, comment::BODY).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        comments.push(json!({ "comment": id(*c)?, "body": body, "from": if *survivor { "survivor" } else { "original" } }));
    }
    let mut redirected = Vec::with_capacity(changes.redirected.len());
    for (o, prop, joins) in &changes.redirected {
        redirected.push(json!({ "referrer": id(*o)?, "field": &*field_of(store, *o, *prop)?.name, "joins_survivor": joins }));
    }
    let mut carried = Vec::with_capacity(changes.applications.len());
    for (instance, joins) in &changes.applications {
        let s = applications::stereotype_of(store, *instance);
        let (stereotype, name) = (s.map(id).transpose()?, s.map(|s| name_or_id(store, s)));
        carried.push(json!({ "application": id(*instance)?, "stereotype": stereotype, "name": name, "joins": joins.map(id).transpose()? }));
    }
    Ok([Json::Array(comments), Json::Array(redirected), Json::Array(carried)])
}

/// The digest of a preview's `body`: a hash of its text, which holds its final values and every
/// change, so two previews that say the same have the same digest and any difference another. It is
/// computed in one session only, as tokens are never kept, so the hash need not be stable across
/// builds.
pub(crate) fn digest(body: &Json) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(body.to_string().as_bytes());
    format!("{:016x}", hasher.finish())
}

/// [`body`] with its `validation`: what applying it breaks of the rules the new kind meets, tried
/// in `store` at `at` and taken back ([`tried`]), as applying it (402-L1a) tries it again.
fn previewed(store: &mut Store, view: &impl DiagramView, p: &Params, at: Revision) -> Result<(Json, Plan), CommandError> {
    let (mut out, plan) = body(store, view, p)?;
    out["validation"] = tried(store, &plan, at)?;
    Ok((out, plan))
}

/// `uml.relationship.convert.preview`: what converting the relationship to `target_kind` would do
/// ([`previewed`]), with its `token`: the `history` and `revision` the call read, the preview's own
/// number, which the session's view gives and keeps with the digest, and its [`digest`]. A query:
/// the model, the selection and the history do not change, and no undo step is kept.
pub(crate) fn preview(ctx: &mut Ctx<'_, Store, ProjectView>, p: &Params) -> R {
    let at = ctx.revision();
    let (mut out, _) = previewed(ctx.doc, &*ctx.view, p, at)?;
    let digest = digest(&out);
    let number = ctx.view.previews.give(&digest);
    let token = json!({ "history": at.history, "revision": at.revision, "preview": number, "digest": digest });
    if let Some(fields) = out.as_object_mut() {
        fields.insert("token".to_string(), token);
    }
    Ok(out)
}

/// A preview's token as an apply takes it: the history it was read in, the preview's number and its
/// digest.
struct Token<'a> {
    history: u64,
    number: u64,
    digest: &'a str,
}

/// The token under `token`, refused there, typed as [`Reason::PreviewTokenMissing`], when it
/// lacks the history, the preview's number or the digest a preview gives it.
fn token_of(p: &Params) -> Result<Token<'_>, CommandError> {
    let token = p.get("token");
    let part = |key: &str| token.and_then(|t| t.get(key));
    let (history, number) = (part("history").and_then(Json::as_u64), part("preview").and_then(Json::as_u64));
    let (Some(history), Some(number), Some(digest)) = (history, number, part("digest").and_then(Json::as_str)) else {
        let said = "the token is no preview's: it lacks the history, the preview's number or the digest a preview gives; preview the conversion and apply it with that preview's token";
        return Err(refuse("token", said).because(Reason::PreviewTokenMissing));
    };
    Ok(Token { history, number, digest })
}

/// Refuses under `token`, before anything is recomputed, a token this session does not apply: one
/// read in another history, as another session's or an earlier opening's is ([`review_required`]);
/// one an apply in this session used already, by its number and digest both, typed as
/// [`Reason::PreviewSpent`] with the ids the earlier result mapped, nothing applied again; and one whose number the session did not give for
/// its digest, or gave too long ago to tell whether it was applied, typed as
/// [`Reason::PreviewUnverifiable`].
fn check_given(at: Revision, view: &ProjectView, token: &Token<'_>) -> Result<(), CommandError> {
    if token.history != at.history {
        return Err(review_required());
    }
    if let Some(earlier) = view.previews.spent(token.number, token.digest) {
        let (old, new) = (earlier.old.clone(), earlier.new.clone());
        let said = format!(
            "this token was applied already, {old} becoming {new}; a token is applied once, so nothing was changed; preview again to convert once more"
        );
        return Err(refuse("token", said).because(Reason::PreviewSpent { old, new }));
    }
    if !view.previews.vouches_for(token.number, token.digest) {
        let said = "this session did not give this token's preview number for its digest, or gave it too long ago to tell whether it was applied; preview the conversion again and apply it with that preview's token";
        return Err(refuse("token", said).because(Reason::PreviewUnverifiable));
    }
    Ok(())
}

/// Refuses under `token`, typed as [`Reason::ReviewRequired`], a token whose digest is not that of
/// the preview `preview`, recomputed now, as the model changed what the preview says since it was
/// read. Its revision alone does not refuse it, as an edit elsewhere changes nothing it says. Never
/// recomputed and applied in its place: the caller previews again and reviews that.
fn check_digest(token: &Token<'_>, preview: &Json) -> Result<(), CommandError> {
    if token.digest == digest(preview) { Ok(()) } else { Err(review_required()) }
}

/// A final visibility refused for want of an import to reuse ([`NO_REUSE`]) once the token checked,
/// typed as [`Reason::ReviewRequired`]: the preview the token was given for took it, so the import
/// it offered is gone since (402-L2), or the parameters are not that preview's.
fn reuse_gone(e: CommandError) -> CommandError {
    if e.key.as_deref() == Some("final_visibility") && e.message == NO_REUSE { review_required() } else { e }
}

/// The refusal of a token whose preview is not what converting the relationship does now, typed as
/// [`Reason::ReviewRequired`].
fn review_required() -> CommandError {
    let said = "the preview this token was read with is not what converting the relationship does now: the model changed what it says, or the token is another session's; preview it again and review that";
    refuse("token", said).because(Reason::ReviewRequired)
}

/// Makes the field `prop` of `o` refer to `to` where it refers to `from`, at the same place of a
/// list, so its order is kept.
fn redirect(store: &mut Store, (o, prop): (Obj, PropId), from: Obj, to: Obj) -> Result<(), CommandError> {
    if !store.universe().prop(prop).is_some_and(archforge_mof::Property::is_many) {
        return store.set(o, prop, Value::Ref(to)).map_err(fail);
    }
    let at = store.list(o, prop).map_err(fail)?.iter().position(|v| *v == Value::Ref(from));
    if let Some(i) = at.and_then(|i| u32::try_from(i).ok()) {
        store.remove_at(o, prop, i).map_err(fail)?;
        store.insert(o, prop, i, Value::Ref(to)).map_err(fail)?;
    }
    Ok(())
}

/// Moves onto `to`, the new relationship or the survivor, what `plan` lists of the original: its
/// comments, the same comments in their order, after the survivor's own; every reference
/// redirected, or dropped where the field lists the survivor already; its stereotype applications,
/// by their links, the only links to it [`references`] leaves, but one joining the survivor's
/// application of the same stereotype, which goes; and its lines, each kept with its route and
/// style and retargeted, the labels of a slot the new kind has not removed. Where the survivor's
/// line is beside a kept one, it goes, its note links moved onto the kept line or, for a note
/// linked to both, removed (Decision 25); a diagram of the survivor alone stays as it is.
fn carry(store: &mut Store, plan: &Plan, to: Obj) -> Result<(), CommandError> {
    let original = plan.original;
    for (c, _) in plan.references.comments.iter().filter(|(_, survivor_s)| !survivor_s) {
        store.remove_value(original, element::OWNED_COMMENT, &Value::Ref(*c)).map_err(fail)?;
        store.push(to, element::OWNED_COMMENT, Value::Ref(*c)).map_err(fail)?;
    }
    for (o, prop, joins) in &plan.references.redirected {
        if *joins {
            store.remove_value(*o, *prop, &Value::Ref(original)).map_err(fail)?;
        } else {
            redirect(store, (*o, *prop), original, to)?;
        }
    }
    for (instance, joins) in &plan.references.applications {
        if joins.is_some() {
            crate::data_values::destroy(store, *instance).map_err(fail)?;
        }
    }
    for (link, prop) in store.referrers(original) {
        if prop == archforge_core::link::TARGET {
            store.set(link, archforge_core::link::TARGET, Value::Ref(to)).map_err(fail)?;
        }
    }
    for change in &plan.appearances {
        let Some(line) = change.kept else { continue };
        if let Some(beside) = change.survivor_line {
            for (link, _) in &change.redirected {
                let end = if store.get(*link, edge::SOURCE).ok() == Some(Value::Ref(beside)) { edge::SOURCE } else { edge::TARGET };
                store.set(*link, end, Value::Ref(line)).map_err(fail)?;
            }
            // The links left on it, those of a note linked to the kept line too, go with it.
            archforge_diagram::destroy_edge_with_links(store, beside).map_err(fail)?;
        }
        store.set(line, edge::ELEMENT, Value::Ref(to)).map_err(fail)?;
        for l in &change.removed_labels {
            store.destroy(*l).map_err(fail)?;
        }
    }
    Ok(())
}

/// `uml.relationship.convert.apply`: the conversion a preview lists, applied as one undo step
/// (AR-712). A token without a preview's parts ([`token_of`]), of another history, applied already
/// in this session or one it cannot vouch for ([`check_given`]) is refused first. The preview is
/// recomputed from the same parameters and its digest checked ([`check_digest`]) before anything
/// changes, a final visibility left without the import it was read for refused as the digest is
/// ([`reuse_gone`]), so only what was reviewed is applied, and once applied the token is kept spent with the
/// ids the answer maps (AR-713). The new
/// relationship is made with a fresh id, held as its kind has it, or the survivor the preview
/// reuses takes its final values (AR-714), nothing else of it changed; the original's comments,
/// references, stereotype applications and lines pass to it ([`carry`]); and the original is
/// retired as `element.remove` removes it ([`convert`]). The relationship that results is
/// selected, and the answer gives its id, the mapping of the old id to it and its `validation`,
/// checked as the model stores it now ([`validation`]): for a merge, what `uml.package-merge.add`
/// answers, which the preview gave naming a new merge by the nil id (AR-871), with the cursor of
/// the findings' next page when they pass the first (AR-628), which the preview never gives. Any refusal, a check
/// that reaches its limits among them, or the commit check's, leaves the model and its history as
/// they were.
pub(crate) fn apply(ctx: &mut Ctx<'_, Store, ProjectView>, p: &Params) -> R {
    let token = token_of(p)?;
    let at = ctx.revision();
    check_given(at, ctx.view, &token)?;
    let (preview, plan) = previewed(ctx.doc, &*ctx.view, p, at).map_err(reuse_gone)?;
    check_digest(&token, &preview)?;
    let old = uuid_of(ctx.doc, plan.original)?;
    let new = convert(ctx.doc, &plan)?;
    let validation = validation(ctx.doc, &plan, at, Some(new))?;
    ctx.view.selection = vec![new];
    let id = uuid_of(ctx.doc, new)?;
    let spent = SpentToken { number: token.number, digest: token.digest.into(), old: old.as_str().into(), new: id.as_str().into() };
    ctx.view.previews.spend(spent);
    Ok(json!({ "id": id, "kind": preview["target_kind"], "mapping": { "old": old, "new": id }, "validation": validation }))
}

/// Applies to `store` the conversion `plan` lists, as [`apply`] does and a preview tries it
/// ([`tried`]): the new relationship made with a fresh id, or the survivor given its final values;
/// what the original holds carried onto it ([`carry`]); and the original retired. The relationship
/// that results.
fn convert(store: &mut Store, plan: &Plan) -> Result<Obj, CommandError> {
    let new = match (plan.survivor, plan.making) {
        (Some(s), _) => {
            if let Some(v) = plan.final_visibility {
                store.set(s, crate::package_import::VISIBILITY, Value::Enum(v.index())).map_err(fail)?;
            }
            s
        }
        (None, Making::Dependency) => crate::relations::new_dependency(store, plan.owner, plan.ends, "")?,
        (None, Making::Import(v)) => crate::package_relationships::new_import(store, plan.ends, v)?,
        (None, Making::Merge) => crate::package_relationships::new_merge(store, plan.ends)?,
    };
    carry(store, plan, new)?;
    crate::commands::remove_elements(store, &[plan.original])?;
    Ok(new)
}
