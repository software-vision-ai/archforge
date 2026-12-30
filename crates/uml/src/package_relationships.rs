use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use archforge_diagram::{KeptResult, ProjectView};
use archforge_engine::{
    CommandError, CommandSpec, Ctx, End, InvalidStoredModel, MergeViolation, Params, Reason, ResourceLimit, Revision, expected_revision,
};
use archforge_mof::{Obj, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::commands::{a_what, fail, fault, has_packages, id_of, name_of, refuse, refuse_unseen, text, uuid_of, what};
use crate::findings::order;
use crate::limits::{Budget, LimitReached};
use crate::matches::{Kind, Reuse, existing_matches};
use crate::merge::matching::MatchingError;
use crate::merge::{Checked, Checking, Evaluation, Failed};
use crate::pages::{Cursor, PAGE_MAX, current_cursor, finding_json, findings_page, offset_in};
use crate::{DEPENDENCY, PACKAGE, PACKAGE_IMPORT, PACKAGE_MERGE, VisibilityKind, dependency, namespace, package, package_import, package_merge};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

pub const IMPORT_VISIBILITIES: [VisibilityKind; 2] = [VisibilityKind::Public, VisibilityKind::Private];

fn import_end(store: &Store, p: &Params, key: &str, end: End) -> Result<Obj, CommandError> {
    crate::relations::model_end(store, p, key, end, "package import", |c| c == PACKAGE, "packages")
}

pub fn visibility_of(store: &Store, i: Obj) -> Option<VisibilityKind> {
    let Ok(Value::Enum(v)) = store.get(i, package_import::VISIBILITY) else { return None };
    VisibilityKind::from_index(v).filter(|v| IMPORT_VISIBILITIES.contains(v))
}

pub(crate) fn visibility(p: &Params) -> Result<VisibilityKind, CommandError> {
    let word = text(p, "visibility");
    IMPORT_VISIBILITIES
        .into_iter()
        .find(|v| v.literal() == word)
        .ok_or_else(|| refuse_unseen("visibility", format!("{word:?} is not public or private")))
}

pub fn relationships_of(store: &Store, pkg: Obj) -> Vec<Obj> {
    let by = |(r, prop): &(Obj, archforge_mof::PropId)| match store.class_of(*r) {
        Ok(c) if c == PACKAGE_IMPORT => *prop == package_import::IMPORTED_PACKAGE,
        Ok(c) if c == PACKAGE_MERGE => *prop == package_merge::MERGED_PACKAGE,
        Ok(c) if c == DEPENDENCY => *prop == dependency::CLIENT || *prop == dependency::SUPPLIER,
        _ => false,
    };
    let mut out: Vec<Obj> = store.referrers(pkg).into_iter().filter(by).map(|(r, _)| r).collect();
    out.extend(store.list(pkg, namespace::PACKAGE_IMPORT).unwrap_or_default().iter().filter_map(Value::as_ref));
    out.extend(store.list(pkg, package::PACKAGE_MERGE).unwrap_or_default().iter().filter_map(Value::as_ref));
    out.retain(|r| store.is_alive(*r));
    out.sort();
    out.dedup();
    out
}

fn answer(store: &Store, i: Obj, importing: Obj, imported: Obj) -> R {
    Ok(json!({
        "id": uuid_of(store, i)?,
        "importing_package": uuid_of(store, importing)?,
        "imported_package": uuid_of(store, imported)?,
        "visibility": visibility_of(store, i).map(VisibilityKind::literal),
    }))
}

fn answer_with(store: &Store, i: Obj, (importing, imported): (Obj, Obj), outcome: &str, candidates: Vec<Json>) -> R {
    let mut out = answer(store, i, importing, imported)?;
    if let Some(fields) = out.as_object_mut() {
        fields.insert("outcome".into(), outcome.into());
        fields.insert("candidates".into(), candidates.into());
    }
    Ok(out)
}

fn kept_ends(store: &Store, (kind, short): (&'static str, &str), ends: [(Obj, &str, End); 2]) -> Result<(), CommandError> {
    for (o, given, at) in ends {
        if store.class_of(o).ok() != Some(PACKAGE) || !crate::constraints::in_model(store, o) {
            let why = Reason::WrongEnd { relationship: kind, end: at, kind: what(store, o) };
            let message = format!("the {short}'s {given} is {}, no package of this model; give its {given} as well", a_what(store, o));
            return Err(refuse("relationship", message).because(why));
        }
    }
    Ok(())
}

fn package_import_add(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision(ctx, p)?;
    let importing = import_end(ctx.doc, p, "importing_package", End::Source)?;
    let imported = import_end(ctx.doc, p, "imported_package", End::Target)?;
    if importing == imported {
        let why = Reason::Itself { relationship: "package import", kind: "package" };
        return Err(refuse("imported_package", "a package cannot import itself").because(why));
    }
    let visibility = visibility(p)?;
    let ends = (importing, imported);
    let at = match crate::matches::reuse(ctx, Kind::PackageImport, p, ends, ["importing_package", "imported_package"])? {
        Reuse::Reused { relationship, outcome, candidate } => return answer_with(ctx.doc, relationship, ends, outcome, vec![candidate]),
        Reuse::Choice(candidates) => return Ok(json!({ "id": Json::Null, "outcome": "choiceRequired", "candidates": candidates })),
        Reuse::New(at) => at,
    };
    let i = new_import(ctx.doc, ends, visibility)?;
    if let Some(at) = at {
        archforge_diagram::commands::draw_line(&*ctx.view, ctx.doc, at, i)?;
    }
    ctx.view.selection = vec![i];
    answer_with(ctx.doc, i, ends, "created", Vec::new())
}

pub(crate) fn new_import(store: &mut Store, (importing, imported): (Obj, Obj), visibility: VisibilityKind) -> Result<Obj, CommandError> {
    let i = store.create(PACKAGE_IMPORT).map_err(fail)?;
    store.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).map_err(fail)?;
    store.set(i, package_import::VISIBILITY, Value::Enum(visibility.index())).map_err(fail)?;
    store.push(importing, namespace::PACKAGE_IMPORT, Value::Ref(i)).map_err(fail)?;
    Ok(i)
}

fn package_import_set(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision(ctx, p)?;
    let key = "relationship";
    let i = id_of(ctx.doc, p, key, PACKAGE_IMPORT, "a package import")?;
    let (importing, imported) = crate::figures::ends(ctx.doc, i).ok_or_else(|| refuse_unseen(key, "the package import joins no two packages"))?;
    let end = |doc: &Store, k, e, kept| if p.str(k).is_some() { import_end(doc, p, k, e) } else { Ok(kept) };
    let to_importing = end(ctx.doc, "importing_package", End::Source, importing)?;
    let to_imported = end(ctx.doc, "imported_package", End::Target, imported)?;
    let moved = (to_importing, to_imported) != (importing, imported);
    let ends = [(to_importing, "importing_package", End::Source), (to_imported, "imported_package", End::Target)];
    kept_ends(ctx.doc, ("package import", "import"), ends)?;
    if moved && to_importing == to_imported {
        let at = if to_imported == imported { "importing_package" } else { "imported_package" };
        let why = Reason::Itself { relationship: "package import", kind: "package" };
        return Err(refuse(at, "a package cannot import itself").because(why));
    }
    let visibility = match (p.str("visibility"), visibility_of(ctx.doc, i)) {
        (Some(_), _) => visibility(p)?,
        (None, Some(kept)) => kept,
        (None, None) => return Err(refuse_unseen("visibility", "the import's visibility is neither public nor private; give one of the two")),
    };
    if moved && let Some(&other) = existing_matches(ctx.doc, Kind::PackageImport, to_importing, to_imported).first() {
        let relationship = if visibility_of(ctx.doc, other) == Some(VisibilityKind::Private) { "package access" } else { "package import" };
        let message = format!("the {relationship} {} joins these two packages this way already; select that one instead", uuid_of(ctx.doc, other)?);
        let existing = format!("{} → {}", name_of(ctx.doc, to_importing), name_of(ctx.doc, to_imported)).into();
        return Err(refuse(key, message).because(Reason::ConnectionExists { relationship, existing }));
    }
    if to_importing != importing {
        ctx.doc.remove_value(importing, namespace::PACKAGE_IMPORT, &Value::Ref(i)).map_err(fail)?;
        ctx.doc.push(to_importing, namespace::PACKAGE_IMPORT, Value::Ref(i)).map_err(fail)?;
    }
    ctx.doc.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(to_imported)).map_err(fail)?;
    ctx.doc.set(i, package_import::VISIBILITY, Value::Enum(visibility.index())).map_err(fail)?;
    if moved {
        crate::relations::follow_ends(ctx.doc, i)?;
    }
    ctx.view.selection = vec![i];
    answer(ctx.doc, i, to_importing, to_imported)
}

pub const MERGE_CYCLE: &str = "merge.general.C1";
pub const MERGE_ANCESTOR: &str = "merge.general.C2";
pub const MERGE_DESCENDANT: &str = "merge.general.C3";

fn merge_end(store: &Store, p: &Params, key: &str, end: End) -> Result<Obj, CommandError> {
    crate::relations::model_end(store, p, key, end, "package merge", |c| c == PACKAGE, "packages")
}

fn merged_by(store: &Store, pkg: Obj, except: Option<Obj>) -> Vec<Obj> {
    let merges = store.list(pkg, package::PACKAGE_MERGE).unwrap_or_default();
    let merges = merges.iter().filter_map(Value::as_ref).filter(|m| Some(*m) != except);
    merges.filter_map(|m| store.get(m, package_merge::MERGED_PACKAGE).ok()?.as_ref()).collect()
}

fn merge_route(store: &Store, from: Obj, to: Obj, except: Option<Obj>) -> Option<Vec<Obj>> {
    let mut came: BTreeMap<Obj, Obj> = BTreeMap::new();
    let mut queue = VecDeque::from([from]);
    while let Some(at) = queue.pop_front() {
        if at == to {
            let mut route = vec![to];
            while let Some(&before) = route.last().and_then(|o| came.get(o)) {
                route.push(before);
            }
            route.reverse();
            return Some(route);
        }
        for next in merged_by(store, at, except) {
            if next != from && !came.contains_key(&next) {
                came.insert(next, at);
                queue.push_back(next);
            }
        }
    }
    None
}

const ARROW: &str = " → ";

pub const MERGE_PATH_BYTES: usize = 256;
pub const MERGE_ROUTE_BYTES: usize = 2048;

fn bounded_path(path: String) -> Box<str> {
    if path.len() <= MERGE_PATH_BYTES {
        return path.into_boxed_str();
    }
    let keep = MERGE_PATH_BYTES - '…'.len_utf8();
    let at = (path.len() - keep..path.len()).find(|i| path.is_char_boundary(*i)).unwrap_or(path.len());
    format!("…{}", &path[at..]).into_boxed_str()
}

pub fn bounded_path_up(leaf: Obj, mut name: impl FnMut(Obj) -> String, mut up: impl FnMut(Obj) -> Option<Obj>) -> Box<str> {
    let (mut names, mut bytes, mut at) = (Vec::new(), 0usize, Some(leaf));
    while let Some(o) = at {
        let n = name(o);
        bytes += n.len() + if names.is_empty() { 0 } else { "::".len() };
        names.push(n);
        if bytes > MERGE_PATH_BYTES {
            break;
        }
        at = up(o);
    }
    names.reverse();
    bounded_path(names.join("::"))
}

pub(crate) fn bounded_path_of(store: &Store, o: Obj) -> Box<str> {
    bounded_path_up(o, |p| crate::applications::name_or_id(store, p), |p| crate::commands::package_of(store, p))
}

fn bounded_route(store: &Store, route: &[Obj]) -> (Box<[Box<str>]>, usize) {
    let path = |o: &Obj| bounded_path_of(store, *o);
    let Some((last, before)) = route.split_last() else { return (Box::default(), 0) };
    let last = path(last);
    let mut room = MERGE_ROUTE_BYTES.saturating_sub(last.len());
    let mut kept: Vec<Box<str>> = Vec::new();
    for o in before {
        let p = path(o);
        let needs = p.len() + ARROW.len();
        if needs > room {
            break;
        }
        room -= needs;
        kept.push(p);
    }
    let omitted = before.len() - kept.len();
    kept.push(last);
    (kept.into_boxed_slice(), omitted)
}

fn merge_violation(store: &Store, (key, rule): (&str, &'static str), route: &[Obj], message: impl FnOnce(&str) -> String) -> CommandError {
    let (route, omitted) = bounded_route(store, route);
    let mut said: Vec<String> = route.iter().map(ToString::to_string).collect();
    if omitted > 0 {
        let packages = if omitted == 1 { "package" } else { "packages" };
        said.insert(said.len() - 1, format!("… and {omitted} more {packages}"));
    }
    let said = message(&said.join(ARROW));
    let why = archforge_engine::MergeViolation { rule, route, omitted };
    refuse(key, format!("{rule}: {said}")).because(Reason::MergeViolation(Box::new(why)))
}

fn resource_limit(key: &str, limit: LimitReached) -> CommandError {
    let LimitReached { resource, attempted, cap } = limit;
    let what = resource.counted();
    let message = format!(
        "the merge rules could not all be checked: the check would reach {attempted} {what}, past its cap of {cap}; a merge is never stored unchecked, and trying again reaches the same cap"
    );
    refuse(key, message).because(Reason::ResourceLimit(Box::new(ResourceLimit { resource: resource.word(), attempted, cap })))
}

pub const MERGE_PAGE: usize = PAGE_MAX;

pub(crate) fn validated(store: &Store, receiving: Obj, at: Revision, key: &str) -> Result<Checked, CommandError> {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::StoredModel, at.into(), &mut budget);
    let checked = crate::merge::check(store, receiving, &mut evaluation).and_then(|_| Ok(evaluation.finish()?));
    let mut checked = match checked {
        Ok(checked) => checked,
        Err(MatchingError::Failed(Failed::Limit(limit))) => return Err(resource_limit(key, limit)),
        Err(MatchingError::Failed(Failed::Cancelled)) => return Err(fault("the merge rules' check was cancelled")),
        Err(MatchingError::Store(invalid)) => return Err(fail(invalid)),
        Err(MatchingError::Unknown(uuid)) => return Err(fault(format!("the merge rules read {uuid}, which the model does not hold"))),
    };
    order(&mut checked.findings);
    Ok(checked)
}

pub(crate) fn merge_problem(store: &Store, (receiving, merged): (Obj, Obj), except: Option<Obj>, key: &str) -> Option<CommandError> {
    if let Some(back) = merge_route(store, merged, receiving, except) {
        let route: Vec<Obj> = std::iter::once(receiving).chain(back).collect();
        let said = |r: &str| format!("the merge would close a cycle of merges, {r}; a package never merges itself, directly or through others");
        return Some(merge_violation(store, (key, MERGE_CYCLE), &route, said));
    }
    merge_containment(store, (receiving, merged), key)
}

pub(crate) fn merge_containment(store: &Store, (receiving, merged): (Obj, Obj), key: &str) -> Option<CommandError> {
    if store.contains(merged, receiving) {
        let said = |r: &str| format!("the merged package holds the receiving package ({r}); a package cannot merge a package that holds it");
        return Some(merge_violation(store, (key, MERGE_ANCESTOR), &[receiving, merged], said));
    }
    if store.contains(receiving, merged) {
        let said = |r: &str| format!("the receiving package holds the merged package ({r}); a package cannot merge a package it holds");
        return Some(merge_violation(store, (key, MERGE_DESCENDANT), &[receiving, merged], said));
    }
    None
}

fn components(edges: &BTreeMap<Obj, Vec<Obj>>) -> BTreeMap<Obj, usize> {
    let mut low: BTreeMap<Obj, (usize, usize)> = BTreeMap::new();
    let (mut component, mut held, mut open) = (BTreeMap::new(), Vec::new(), BTreeSet::new());
    let reach = |p: Obj, low: &mut BTreeMap<Obj, (usize, usize)>, held: &mut Vec<Obj>, open: &mut BTreeSet<Obj>| {
        let order = low.len();
        low.insert(p, (order, order));
        held.push(p);
        open.insert(p);
    };
    for &start in edges.keys() {
        if low.contains_key(&start) {
            continue;
        }
        reach(start, &mut low, &mut held, &mut open);
        let mut walk = vec![(start, 0usize)];
        while let Some((at, next)) = walk.last_mut() {
            let at = *at;
            if let Some(&to) = edges.get(&at).and_then(|out| out.get(*next)) {
                *next += 1;
                match low.get(&to).copied() {
                    None => {
                        reach(to, &mut low, &mut held, &mut open);
                        walk.push((to, 0));
                    }
                    Some((order, _)) if open.contains(&to) => lower(&mut low, at, order),
                    Some(_) => {}
                }
                continue;
            }
            walk.pop();
            let Some(&(order, reached)) = low.get(&at) else { continue };
            if let Some(&(above, _)) = walk.last() {
                lower(&mut low, above, reached);
            }
            if order == reached {
                let id = component.len();
                while let Some(p) = held.pop() {
                    open.remove(&p);
                    component.insert(p, id);
                    if p == at {
                        break;
                    }
                }
            }
        }
    }
    component
}

fn lower(low: &mut BTreeMap<Obj, (usize, usize)>, p: Obj, order: usize) {
    if let Some((_, reached)) = low.get_mut(&p) {
        *reached = (*reached).min(order);
    }
}

struct Holding(BTreeMap<Obj, (usize, usize)>);

impl Holding {
    fn of(store: &Store, objects: impl IntoIterator<Item = Obj>) -> Holding {
        let mut owner: BTreeMap<Obj, Option<Obj>> = BTreeMap::new();
        for o in objects {
            let mut at = Some(o);
            while let Some(o) = at.filter(|o| !owner.contains_key(o)) {
                at = store.container(o).ok().flatten().map(|(up, _)| up);
                owner.insert(o, at);
            }
        }
        let mut below: BTreeMap<Obj, Vec<Obj>> = BTreeMap::new();
        for (&o, &up) in &owner {
            below.entry(up.unwrap_or(o)).or_default().extend(up.map(|_| o));
        }
        let (mut span, mut clock) = (BTreeMap::new(), 0usize);
        for top in owner.iter().filter(|(_, up)| up.is_none()).map(|(o, _)| *o) {
            let mut walk = vec![(top, 0usize)];
            span.insert(top, (clock, clock));
            while let Some((at, next)) = walk.last_mut() {
                let at = *at;
                clock += 1;
                if let Some(&child) = below.get(&at).and_then(|b| b.get(*next)) {
                    *next += 1;
                    span.insert(child, (clock, clock));
                    walk.push((child, 0));
                } else {
                    walk.pop();
                    if let Some((_, left)) = span.get_mut(&at) {
                        *left = clock;
                    }
                }
            }
        }
        Holding(span)
    }

    fn nested(&self, a: Obj, b: Obj) -> bool {
        let (Some(&a), Some(&b)) = (self.0.get(&a), self.0.get(&b)) else { return false };
        let ((_, leave), (_, inner_leave)) = if a.0 <= b.0 { (a, b) } else { (b, a) };
        inner_leave < leave
    }
}

pub fn invalid_stored(store: &Store) -> Option<Box<InvalidStoredModel>> {
    let (broken, total) = broken_stored(store, InvalidStoredModel::KEPT);
    let violations = broken.into_iter().map(|(_, v)| v).collect();
    (total > 0).then(|| Box::new(InvalidStoredModel { violations, total }))
}

pub fn broken_stored(store: &Store, kept: usize) -> (Vec<(Obj, MergeViolation)>, usize) {
    let merges = store.alive().filter(|m| store.class_of(*m).ok() == Some(PACKAGE_MERGE));
    let merges: Vec<(Obj, (Obj, Obj))> = merges.filter_map(|m| Some((m, crate::figures::ends(store, m)?))).collect();
    let mut edges: BTreeMap<Obj, Vec<Obj>> = BTreeMap::new();
    for &(_, (receiving, merged)) in &merges {
        edges.entry(receiving).or_default().push(merged);
        edges.entry(merged).or_default();
    }
    let component = components(&edges);
    let cycle = |r: Obj, m: Obj| component.get(&r).is_some_and(|c| component.get(&m) == Some(c));
    let holding = Holding::of(store, edges.keys().copied());
    let broken = merges.into_iter().filter(|&(_, (r, m))| cycle(r, m) || holding.nested(r, m));
    let mut broken: Vec<(Option<Uuid>, Obj, (Obj, Obj))> = broken.map(|(m, ends)| (store.uuid(m).ok(), m, ends)).collect();
    broken.sort_unstable();
    let violation = |&(_, m, ends): &(Option<Uuid>, Obj, (Obj, Obj))| match merge_problem(store, ends, Some(m), "")?.reason? {
        Reason::MergeViolation(v) => Some((m, *v)),
        _ => None,
    };
    (broken.iter().take(kept).filter_map(violation).collect(), broken.len())
}

pub(crate) const UNVERIFIED: &str = "notFullyVerified";

pub(crate) const UNKEPT: Revision = Revision { history: 0, revision: 0 };

pub(crate) struct Checks<'k> {
    kept: &'k mut KeptResult,
    at: Revision,
    key: &'static str,
}

impl<'k> Checks<'k> {
    pub(crate) fn new(kept: &'k mut KeptResult, at: Revision, key: &'static str) -> Checks<'k> {
        Checks { kept, at, key }
    }

    pub(crate) fn of(&mut self, store: &Store, receiving: Obj) -> Result<Arc<Checked>, CommandError> {
        let at = (self.at.history, store.changes(), receiving);
        if let Some(checked) = self.kept.get::<Checked>(at) {
            return Ok(checked);
        }
        let checked = Arc::new(validated(store, receiving, self.at, self.key)?);
        self.kept.keep(at, Arc::clone(&checked));
        Ok(checked)
    }
}

pub(crate) fn merge_status(store: &Store, checks: &mut Checks<'_>, m: Obj) -> Result<&'static str, CommandError> {
    let Some(ends) = crate::figures::ends(store, m) else { return Ok(UNVERIFIED) };
    if merge_problem(store, ends, Some(m), checks.key).is_some() {
        return Ok("violations");
    }
    Ok(checks.of(store, ends.0)?.outcome.status().word())
}

pub(crate) fn merge_validation(checked: &Checked) -> Json {
    let page = checked.findings.iter().take(MERGE_PAGE).map(finding_json);
    json!({ "status": checked.outcome.status().word(), "total": checked.findings.len(), "findings": page.collect::<Vec<Json>>() })
}

pub(crate) fn merge_validation_of(store: &Store, history: u64, m: Obj, checked: &Checked) -> Result<Json, CommandError> {
    let mut validation = merge_validation(checked);
    if checked.findings.len() > MERGE_PAGE
        && let Some(fields) = validation.as_object_mut()
    {
        let id = store.uuid(m).map_err(fail)?;
        fields.insert("next_cursor".into(), Cursor::at(store, history, id, MERGE_PAGE).word().into());
    }
    Ok(validation)
}

fn merge_answer(store: &Store, history: u64, m: Obj, (receiving, merged): (Obj, Obj), checked: &Checked) -> R {
    let mut out = json!({
        "id": uuid_of(store, m)?,
        "receiving_package": uuid_of(store, receiving)?,
        "merged_package": uuid_of(store, merged)?,
    });
    if let (Some(fields), Json::Object(validation)) = (out.as_object_mut(), merge_validation_of(store, history, m, checked)?) {
        fields.extend(validation);
    }
    Ok(out)
}

fn merge_answer_with(store: &Store, (history, m): (u64, Obj), ends: (Obj, Obj), checked: &Checked, outcome: &str, candidates: Vec<Json>) -> R {
    let mut out = merge_answer(store, history, m, ends, checked)?;
    if let Some(fields) = out.as_object_mut() {
        fields.insert("outcome".into(), outcome.into());
        fields.insert("candidates".into(), candidates.into());
    }
    Ok(out)
}

fn package_merge_add(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision(ctx, p)?;
    let receiving = merge_end(ctx.doc, p, "receiving_package", End::Source)?;
    let merged = merge_end(ctx.doc, p, "merged_package", End::Target)?;
    if receiving == merged {
        let why = Reason::Itself { relationship: "package merge", kind: "package" };
        return Err(refuse("merged_package", "a package cannot merge itself").because(why));
    }
    let ends = (receiving, merged);
    if let Some(refused) = merge_problem(ctx.doc, ends, None, "merged_package") {
        return Err(refused);
    }
    let at = match crate::matches::reuse(ctx, Kind::PackageMerge, p, ends, ["receiving_package", "merged_package"])? {
        Reuse::Reused { relationship, outcome, candidate } => {
            let checked = kept_check(ctx, receiving, "merged_package")?;
            return merge_answer_with(ctx.doc, (ctx.revision().history, relationship), ends, &checked, outcome, vec![candidate]);
        }
        Reuse::Choice(candidates) => return Ok(json!({ "id": Json::Null, "outcome": "choiceRequired", "candidates": candidates })),
        Reuse::New(at) => at,
    };
    let m = new_merge(ctx.doc, ends)?;
    if let Some(at) = at {
        archforge_diagram::commands::draw_line(&*ctx.view, ctx.doc, at, m)?;
    }
    let checked = validated(ctx.doc, receiving, ctx.revision(), "merged_package")?;
    ctx.view.selection = vec![m];
    merge_answer_with(ctx.doc, (ctx.revision().history, m), ends, &checked, "created", Vec::new())
}

pub(crate) fn new_merge(store: &mut Store, (receiving, merged): (Obj, Obj)) -> Result<Obj, CommandError> {
    let m = store.create(PACKAGE_MERGE).map_err(fail)?;
    store.set(m, package_merge::MERGED_PACKAGE, Value::Ref(merged)).map_err(fail)?;
    store.push(receiving, package::PACKAGE_MERGE, Value::Ref(m)).map_err(fail)?;
    Ok(m)
}

fn package_merge_set(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision(ctx, p)?;
    let key = "relationship";
    let m = id_of(ctx.doc, p, key, PACKAGE_MERGE, "a package merge")?;
    let (receiving, merged) = crate::figures::ends(ctx.doc, m).ok_or_else(|| refuse_unseen(key, "the package merge joins no two packages"))?;
    let end = |doc: &Store, k, e, kept| if p.str(k).is_some() { merge_end(doc, p, k, e) } else { Ok(kept) };
    let to_receiving = end(ctx.doc, "receiving_package", End::Source, receiving)?;
    let to_merged = end(ctx.doc, "merged_package", End::Target, merged)?;
    let ends = [(to_receiving, "receiving_package", End::Source), (to_merged, "merged_package", End::Target)];
    kept_ends(ctx.doc, ("package merge", "merge"), ends)?;
    let at = if to_merged != merged {
        "merged_package"
    } else if to_receiving != receiving {
        "receiving_package"
    } else {
        key
    };
    if to_receiving == to_merged {
        let why = Reason::Itself { relationship: "package merge", kind: "package" };
        return Err(refuse(at, "a package cannot merge itself").because(why));
    }
    if let Some(refused) = merge_problem(ctx.doc, (to_receiving, to_merged), Some(m), at) {
        return Err(refused);
    }
    let moved = (to_receiving, to_merged) != (receiving, merged);
    if moved && let Some(&other) = existing_matches(ctx.doc, Kind::PackageMerge, to_receiving, to_merged).first() {
        let message = format!("the package merge {} joins these two packages this way already; select that one instead", uuid_of(ctx.doc, other)?);
        let existing = format!("{} → {}", name_of(ctx.doc, to_receiving), name_of(ctx.doc, to_merged)).into();
        return Err(refuse(key, message).because(Reason::ConnectionExists { relationship: "package merge", existing }));
    }
    if to_receiving != receiving {
        ctx.doc.remove_value(receiving, package::PACKAGE_MERGE, &Value::Ref(m)).map_err(fail)?;
        ctx.doc.push(to_receiving, package::PACKAGE_MERGE, Value::Ref(m)).map_err(fail)?;
    }
    ctx.doc.set(m, package_merge::MERGED_PACKAGE, Value::Ref(to_merged)).map_err(fail)?;
    if moved {
        crate::relations::follow_ends(ctx.doc, m)?;
    }
    let checked = validated(ctx.doc, to_receiving, ctx.revision(), at)?;
    ctx.view.selection = vec![m];
    merge_answer(ctx.doc, ctx.revision().history, m, (to_receiving, to_merged), &checked)
}

fn kept_check(ctx: &mut C<'_>, receiving: Obj, key: &'static str) -> Result<Arc<Checked>, CommandError> {
    let at = ctx.revision();
    Checks::new(&mut ctx.view.kept, at, key).of(ctx.doc, receiving)
}

fn package_merge_findings(ctx: &mut C<'_>, p: &Params) -> R {
    let (key, of) = ("relationship", "merge");
    let history = ctx.revision().history;
    let cursor = current_cursor(ctx.doc, history, p, of)?;
    let m = id_of(ctx.doc, p, key, PACKAGE_MERGE, "a package merge")?;
    let id = ctx.doc.uuid(m).map_err(fail)?;
    let offset = offset_in(cursor, id, of)?;
    let (receiving, _) = crate::figures::ends(ctx.doc, m).ok_or_else(|| refuse_unseen(key, "the package merge joins no two packages"))?;
    let checked = kept_check(ctx, receiving, key)?;
    let mut out = json!({ "relationship": id.to_string(), "status": checked.outcome.status().word() });
    let page = findings_page((ctx.doc, history), p, (id, offset), checked.findings.iter(), of)?;
    if let Some(fields) = out.as_object_mut() {
        fields.extend(page);
    }
    Ok(out)
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.package-import.add",
            "Add package import",
            &["Package import"],
            None,
            concat!(
                "importing_package: string; the id of the package that imports, which holds the import; a package of the model, never a classifier, a profile or UML's own library\n",
                "imported_package: string; the id of the package whose members it imports; a package of the model, never the importing package itself\n",
                "visibility: string, public|private; public («import») passes the imported members onward to what imports the importing package, private («access») keeps them to it; an import reused keeps its own\n",
                "existing: string?; the id of the package import to reuse among the candidates a call gave, one that joins the importing package to the imported package in that order; refused when it no longer does (removed or changed since), naming the ones that do; left out or null, a single import that joins them already is reused, several give outcome choiceRequired, with nothing changed, and none adds one\n",
                "diagram: string?; the id of a diagram to show the import on as well, between the nodes source and target: an import added gets its line there, in the same undo step; one reused that the diagram shows is selected with nothing changed (outcome selected), and one it does not show gets its line there and nothing else (outcome appearanceAdded), its visibility kept; with it, each candidate has shown, whether the diagram showed it before the call; left out or null, no line is drawn\n",
                "source: string?; with diagram, the id of the diagram's node that shows the importing package; refused as diagram.connect refuses it, with nothing changed\n",
                "target: string?; with diagram, the id of the diagram's node that shows the imported package; refused as diagram.connect refuses it, with nothing changed\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; refused when left out, null or not the revision the model is at"
            ),
            has_packages,
            package_import_add
        ),
        cmd!(
            "uml.package-import.set",
            "Set package import",
            &["Package import"],
            None,
            concat!(
                "relationship: string; the package import's id, which it keeps; every field left out keeps its value\n",
                "visibility: string?, public|private; public («import») passes the imported members onward, private («access») keeps them to the importing package; left out, kept\n",
                "importing_package: string?; the package that imports instead, which then holds the import; a package of the model, never a classifier, a profile or UML's own library; left out, kept\n",
                "imported_package: string?; the package imported instead; a package of the model, never the importing package itself; left out, kept; the two never the importing and imported package of another import, refused naming that one\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; refused when left out, null or not the revision the model is at"
            ),
            has_packages,
            package_import_set
        ),
        cmd!(
            "uml.package-merge.add",
            "Add package merge",
            &["Package merge"],
            None,
            concat!(
                "receiving_package: string; the id of the package that merges, which holds the merge; a package of the model, never a classifier, a profile or UML's own library\n",
                "merged_package: string; the id of the package it merges; a package of the model, never the receiving package itself, one that merges the receiving package directly or through other merges (merge.general.C1), one that holds it (C2) or one it holds (C3), however deep; another merge rule broken is answered in status and findings, never refused, but a check that reaches its limits is refused (ResourceLimit)\n",
                "existing: string?; the id of the package merge to reuse among the candidates a call gave, one that merges the merged package into the receiving package; refused when it no longer does (removed or changed since), naming the ones that do; left out or null, a single merge that joins them already is reused, several give outcome choiceRequired, with nothing changed, and none adds one; each candidate's detail gives its status\n",
                "diagram: string?; the id of a diagram to show the merge on as well, between the nodes source and target: a merge added gets its line there, in the same undo step; one reused that the diagram shows is selected with nothing changed (outcome selected), and one it does not show gets its line there and nothing else (outcome appearanceAdded); with it, each candidate has shown, whether the diagram showed it before the call; the merge's status and findings are the same with it or without; left out or null, no line is drawn\n",
                "source: string?; with diagram, the id of the diagram's node that shows the receiving package; refused as diagram.connect refuses it, with nothing changed\n",
                "target: string?; with diagram, the id of the diagram's node that shows the merged package; refused as diagram.connect refuses it, with nothing changed\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; refused when left out, null or not the revision the model is at"
            ),
            has_packages,
            package_merge_add
        ),
        cmd!(
            "uml.package-merge.set",
            "Set package merge",
            &["Package merge"],
            None,
            concat!(
                "relationship: string; the package merge's id, which it keeps; every field left out keeps its value; refused while the merge breaks merge.general.C1, C2 or C3 after the change, or checking the other merge rules reaches its limits (ResourceLimit); another merge rule broken is answered, never refused\n",
                "receiving_package: string?; the package that merges instead, which then holds the merge; a package of the model, never a classifier, a profile or UML's own library; left out, kept\n",
                "merged_package: string?; the package merged instead; a package of the model, never the receiving package itself, one that merges the receiving package directly or through other merges (merge.general.C1), one that holds it (C2) or one it holds (C3), however deep; left out, kept; the two never the receiving and merged package of another merge, refused naming that one\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; refused when left out, null or not the revision the model is at"
            ),
            has_packages,
            package_merge_set
        ),
        cmd!(
            query "uml.package-merge.findings",
            "List package merge findings",
            &["Package merge"],
            None,
            concat!(
                "relationship: string; the package merge's id; its findings are those of every merge rule checked over its receiving package's merges as the model stores them, as uml.package-merge.add checks them, in the findings' order: by their first path, then by their subjects\n",
                "cursor: string?; the next_cursor a merge's answer or an earlier page gave, passed back as it was given, to continue from there; refused when it is no such cursor or one of another merge, and as ExpiredResult when the model changed since it was given (an undo or a redo included) or it was given in another session; left out or null, the first page\n",
                "page_size: integer = 100, 1..100; the most findings the page holds"
            ),
            has_packages,
            package_merge_findings
        ),
    ]
}
