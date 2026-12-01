//! Converting a relationship to another kind, previewed (AR-708): an ordinary dependency, a package
//! import or a package merge would become one of the other two, in any of the six directions, its
//! direction kept. The client, the importing package and the receiving package stand for one
//! another, and so do the supplier, the imported package and the merged package; no end moves, and
//! the end drawn from owns the result as its new kind has it (a package client its dependency, the
//! importing package its import, the receiving package its merge).
//!
//! The preview checks the new kind as adding it would: an import and a merge join two packages of
//! the model only, a classifier end refused as the wrong end; an import is public or private, said
//! explicitly and never assumed; a merge meets the merge rules about its two packages (401-1) and is
//! not fully verified until the rules about what they hold are checked (401-14). A relationship is
//! never converted to the kind it is.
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

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hasher};

use archforge_diagram::{DiagramView, ProjectView, diagram, edge, label};
use archforge_engine::{CommandError, Ctx, End, Params, Reason};
use archforge_mof::{ClassId, Obj, Store, Value};
use serde_json::{Value as Json, json};

use crate::applications::name_or_id;
use crate::commands::{a_what, packaged_visibility, refuse, short, text, uuid_of, what};
use crate::matches::Kind;
use crate::package_relationships::{UNVERIFIED, bounded_path_of, merge_problem, unchecked_finding, visibility_of};
use crate::{DEPENDENCY, PACKAGE, PACKAGE_IMPORT, PACKAGE_MERGE, VisibilityKind, named_element};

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

/// The visibility a conversion to `to` takes: public or private, required for an import and
/// refused for the other two kinds, which take none here.
fn target_visibility(p: &Params, to: Kind) -> Result<Option<VisibilityKind>, CommandError> {
    match (to, p.str("visibility").is_some()) {
        (Kind::PackageImport, true) => crate::package_relationships::visibility(p).map(Some),
        (Kind::PackageImport, false) => {
            let message = "a package import is public or private; give its visibility, which is never assumed";
            Err(refuse("visibility", message).because(Reason::VisibilityNeeded))
        }
        (_, true) => Err(refuse("visibility", format!("a {} takes no visibility here; leave it out", to.word()))),
        (_, false) => Ok(None),
    }
}

/// What the new relationship is checked to: for a merge the merge rules about its two packages,
/// refused under `target_kind` as adding one refuses it (401-1), and otherwise not fully verified
/// with the one finding that the rules about what they hold are not checked yet; for a dependency
/// or an import, which meet every rule checked already, no violations.
fn validation(store: &Store, to: Kind, (from_end, to_end): (Obj, Obj)) -> R {
    if to != Kind::PackageMerge {
        return Ok(json!({ "status": "noViolations", "total": 0, "findings": [] }));
    }
    if let Some(refused) = merge_problem(store, (from_end, to_end), None, "target_kind") {
        return Err(refused);
    }
    Ok(json!({ "status": UNVERIFIED, "total": 1, "findings": [unchecked_finding(store, None, from_end, to_end)?] }))
}

/// The new relationship's own fields, held by `owner`: a dependency's name, empty unless one is
/// given (402-K3), no name expression, and the public visibility a new one has, as
/// `uml.dependency.add` leaves it; an import's visibility, `visibility`; a merge has none.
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
            let name = crate::commands::name_of(store, r);
            if !name.is_empty() {
                out.push(field("name", &name));
            }
            if let Ok(Value::Ref(e)) = store.get(r, named_element::NAME_EXPRESSION) {
                out.push(field("name_expression", &uuid_of(store, e)?));
            }
            if let Some(v) = packaged_visibility(store, r) {
                out.push(field("visibility", v.literal()));
            }
        }
        Kind::PackageImport => out.extend(visibility_of(store, r).map(|v| field("visibility", v.literal()))),
        Kind::PackageMerge => {}
    }
    Ok(out)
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

/// The preview of converting the relationship under `relationship` to `target_kind`, without its
/// token: what [`digest`] covers, which applying it (402-L1a) recomputes from the same parameters.
/// Every refusal names its parameter, and nothing changes either way.
pub(crate) fn body(store: &Store, view: &impl DiagramView, p: &Params) -> R {
    let key = "relationship";
    let r = crate::commands::live_element_of(store, p, key)?;
    let from = kind_of(store, r).ok_or_else(|| refuse(key, format!("{} is no dependency, package import or package merge", short(text(p, key)))))?;
    let ends = from.ends(store, r).ok_or_else(|| refuse(key, format!("the {} joins no one element to one other", from.word())))?;
    let word = text(p, "target_kind");
    let kinds = [Kind::Dependency, Kind::PackageImport, Kind::PackageMerge];
    // The parameter's choices refuse another word before the handler runs; one is still refused
    // here rather than read as another kind, as an import's visibility is.
    let to = kinds
        .into_iter()
        .find(|k| param_word(*k) == word)
        .ok_or_else(|| refuse("target_kind", format!("{:?} is no kind to convert to", short(word))))?;
    if to == from {
        let message = format!("the relationship is a {} already; choose another kind", from.word());
        return Err(refuse("target_kind", message).because(Reason::SameKind { relationship: from.word() }));
    }
    let visibility = target_visibility(p, to)?;
    check_ends(store, (from, to), ends)?;
    let validation = validation(store, to, ends)?;
    // The end drawn from owns the new relationship: an import's and a merge's, and a dependency's
    // when it is a package, as every end checked here is but a damaged document's.
    let owner = if to == Kind::Dependency { crate::relations::dependency_owner(store, ends.0, key)? } else { ends.0 };
    let end = |o: Obj, i: usize| -> R {
        Ok(json!({ "id": uuid_of(store, o)?, "path": &*bounded_path_of(store, o), "role": roles(from)[i], "becomes": roles(to)[i] }))
    };
    Ok(json!({
        "relationship": uuid_of(store, r)?,
        "kind": param_word(from),
        "target_kind": param_word(to),
        "ends": [end(ends.0, 0)?, end(ends.1, 1)?],
        "final": final_values(store, to, owner, visibility)?,
        "removed": removed(store, from, r)?,
        "losses": losses(store, from, r),
        "validation": validation,
        "appearances": appearances_json(store, r, &appearance(store, view, r, class(to), None)?)?,
    }))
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
                let said = format!("a {kind} diagram cannot show the line as the new kind; remove it from {} first", uuid_of(store, d)?);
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

/// The digest of a preview's `body`: a hash of its text, which holds its final values and every
/// change, so two previews that say the same have the same digest and any difference another. It is
/// computed in one session only, as tokens are never kept, so the hash need not be stable across
/// builds.
pub(crate) fn digest(body: &Json) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(body.to_string().as_bytes());
    format!("{:016x}", hasher.finish())
}

/// `uml.relationship.convert.preview`: what converting the relationship to `target_kind` would do
/// ([`body`]), with its `token`: the `history` and `revision` the call read and the preview's
/// [`digest`]. A query: nothing changes, and no undo step is kept.
pub(crate) fn preview(ctx: &mut Ctx<'_, Store, ProjectView>, p: &Params) -> R {
    let mut out = body(ctx.doc, &*ctx.view, p)?;
    let at = ctx.revision();
    let token = json!({ "history": at.history, "revision": at.revision, "digest": digest(&out) });
    if let Some(fields) = out.as_object_mut() {
        fields.insert("token".to_string(), token);
    }
    Ok(out)
}
