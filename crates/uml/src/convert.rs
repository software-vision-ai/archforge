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

pub const TARGET_KINDS: [&str; 3] = ["dependency", "package_import", "package_merge"];

fn kind_of(store: &Store, r: Obj) -> Option<Kind> {
    match store.class_of(r).ok()? {
        c if c == DEPENDENCY => Some(Kind::Dependency),
        c if c == PACKAGE_IMPORT => Some(Kind::PackageImport),
        c if c == PACKAGE_MERGE => Some(Kind::PackageMerge),
        _ => None,
    }
}

fn param_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Dependency => TARGET_KINDS[0],
        Kind::PackageImport => TARGET_KINDS[1],
        Kind::PackageMerge => TARGET_KINDS[2],
    }
}

fn class(kind: Kind) -> ClassId {
    match kind {
        Kind::Dependency => DEPENDENCY,
        Kind::PackageImport => PACKAGE_IMPORT,
        Kind::PackageMerge => PACKAGE_MERGE,
    }
}

fn roles(kind: Kind) -> [&'static str; 2] {
    match kind {
        Kind::Dependency => ["client", "supplier"],
        Kind::PackageImport => ["importing_package", "imported_package"],
        Kind::PackageMerge => ["receiving_package", "merged_package"],
    }
}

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

#[derive(Debug, Clone, Copy)]
enum Making {
    Dependency,
    Import(VisibilityKind),
    Merge,
}

impl Making {
    fn visibility(self) -> Option<VisibilityKind> {
        if let Making::Import(v) = self { Some(v) } else { None }
    }
}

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

const UNMADE: &str = "00000000-0000-0000-0000-000000000000";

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

fn final_values(store: &Store, to: Kind, owner: Obj, visibility: Option<VisibilityKind>) -> R {
    let owner = uuid_of(store, owner)?;
    Ok(match to {
        Kind::Dependency => json!({ "owner": owner, "name": "", "name_expression": Json::Null, "visibility": VisibilityKind::Public.literal() }),
        Kind::PackageImport => json!({ "owner": owner, "visibility": visibility.map(VisibilityKind::literal) }),
        Kind::PackageMerge => json!({ "owner": owner }),
    })
}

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

fn dependency_fields(store: &Store, r: Obj) -> Result<(String, Option<String>, Option<VisibilityKind>), CommandError> {
    let expression = match store.get(r, named_element::NAME_EXPRESSION) {
        Ok(Value::Ref(e)) => Some(uuid_of(store, e)?),
        _ => None,
    };
    Ok((crate::commands::name_of(store, r), expression, packaged_visibility(store, r)))
}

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

const NO_REUSE: &str = "only an existing package import reused in the relationship's place takes a final visibility; leave it out";

fn final_visibility(p: &Params, to: Kind, survivor: Option<Obj>) -> Result<Option<VisibilityKind>, CommandError> {
    let Some(word) = p.str("final_visibility") else { return Ok(None) };
    if to != Kind::PackageImport || survivor.is_none() {
        return Err(refuse_unseen("final_visibility", NO_REUSE));
    }
    let v = IMPORT_VISIBILITIES.into_iter().find(|v| v.literal() == word);
    v.map(Some).ok_or_else(|| refuse_unseen("final_visibility", format!("{:?} is not public or private", short(word))))
}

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

fn reviewed(existing: &Json, visibility: Option<VisibilityKind>) -> (Json, Vec<Json>) {
    let mut out = existing.clone();
    if let (Some(v), Some(fields)) = (visibility, out.as_object_mut()) {
        fields.insert("visibility".to_string(), Json::from(v.literal()));
    }
    let changed = out.as_object().into_iter().flatten().filter(|(k, v)| existing.get(k.as_str()) != Some(*v));
    let changes = changed.map(|(k, v)| json!({ "field": k, "existing": existing[k.as_str()], "final": v })).collect();
    (out, changes)
}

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

struct Plan {
    original: Obj,
    ends: (Obj, Obj),
    owner: Obj,
    making: Making,
    survivor: Option<Obj>,
    final_visibility: Option<VisibilityKind>,
    references: ReferenceChanges,
    appearances: Vec<DiagramChange>,
}

fn body(store: &Store, view: &impl DiagramView, p: &Params) -> Result<(Json, Plan), CommandError> {
    let key = "relationship";
    let r = crate::commands::live_element_of(store, p, key)?;
    let from =
        kind_of(store, r).ok_or_else(|| refuse_unseen(key, format!("{} is no dependency, package import or package merge", short(text(p, key)))))?;
    let ends = from.ends(store, r).ok_or_else(|| refuse_unseen(key, format!("the {} joins no one element to one other", from.word())))?;
    let word = text(p, "target_kind");
    let kinds = [Kind::Dependency, Kind::PackageImport, Kind::PackageMerge];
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
    let owner = if to == Kind::Dependency { crate::relations::dependency_owner(store, ends.0, key)? } else { ends.0 };
    let requested = final_values(store, to, owner, visibility)?;
    let existing = survivor.map(|s| existing_values(store, to, s)).transpose()?;
    let (values, changes) = existing.as_ref().map_or_else(|| (requested.clone(), Vec::new()), |e| reviewed(e, final_visibility));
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
        "validation": Json::Null,
        "comments": comments,
        "references": redirected,
        "applications": carried,
        "appearances": appearances_json(store, r, &appearances)?,
    });
    Ok((out, Plan { original: r, ends, owner, making, survivor, final_visibility, references, appearances }))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramChange {
    pub diagram: Obj,
    pub kept: Option<Obj>,
    pub survivor_line: Option<Obj>,
    pub redirected: Vec<(Obj, Obj)>,
    pub removed_links: Vec<(Obj, Obj)>,
    pub removed_labels: Vec<Obj>,
}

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

fn unmapped(store: &Store, o: Obj, field: &str, why: &str) -> CommandError {
    let referrer = name_or_id(store, o);
    let kind = store.class_of(o).map(|c| store.universe().class_name(c)).unwrap_or_default();
    let said = format!("the {kind} {referrer} refers to the relationship as its {field}, {why}");
    refuse("target_kind", said).because(Reason::UnsupportedReferenceMapping { referrer: referrer.into(), field: field.into() })
}

fn field_of(store: &Store, o: Obj, prop: PropId) -> Result<&archforge_mof::Property, CommandError> {
    let u = store.universe();
    u.prop(prop).ok_or_else(|| unmapped(store, o, &u.prop_name(prop), "which no metamodel of this project declares; change that first"))
}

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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReferenceChanges {
    pub comments: Vec<(Obj, bool)>,
    pub redirected: Vec<(Obj, PropId, bool)>,
    pub applications: Vec<(Obj, Option<Obj>)>,
}

fn extends(store: &Store, stereotype: Obj, target: ClassId) -> bool {
    let u = store.universe();
    profiles::extensions(store, stereotype).into_iter().any(|e| {
        let name = crate::commands::name_of(store, e.metaclass);
        u.classes().any(|c| u.class_name(c) == name && u.conforms(target, TypeRef::Class(c)))
    })
}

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

pub(crate) fn digest(body: &Json) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(body.to_string().as_bytes());
    format!("{:016x}", hasher.finish())
}

fn previewed(store: &mut Store, view: &impl DiagramView, p: &Params, at: Revision) -> Result<(Json, Plan), CommandError> {
    let (mut out, plan) = body(store, view, p)?;
    out["validation"] = tried(store, &plan, at)?;
    Ok((out, plan))
}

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

struct Token<'a> {
    history: u64,
    number: u64,
    digest: &'a str,
}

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

fn check_digest(token: &Token<'_>, preview: &Json) -> Result<(), CommandError> {
    if token.digest == digest(preview) { Ok(()) } else { Err(review_required()) }
}

fn reuse_gone(e: CommandError) -> CommandError {
    if e.key.as_deref() == Some("final_visibility") && e.message == NO_REUSE { review_required() } else { e }
}

fn review_required() -> CommandError {
    let said = "the preview this token was read with is not what converting the relationship does now: the model changed what it says, or the token is another session's; preview it again and review that";
    refuse("token", said).because(Reason::ReviewRequired)
}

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
            archforge_diagram::destroy_edge_with_links(store, beside).map_err(fail)?;
        }
        store.set(line, edge::ELEMENT, Value::Ref(to)).map_err(fail)?;
        for l in &change.removed_labels {
            store.destroy(*l).map_err(fail)?;
        }
    }
    Ok(())
}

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
