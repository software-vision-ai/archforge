use std::collections::{BTreeMap, HashSet};

use archforge_diagram::default_diagram_binding::{DEFAULT_DIAGRAM, OWNER_ELEMENT};
use archforge_diagram::{DEFAULT_DIAGRAM_BINDING, DIAGRAM, ProjectView, defaults, diagram};
use archforge_engine::{BindingFault, CommandError, Ctx, Params, Reason, expected_revision, expected_revision_if_given};
use archforge_mof::{Obj, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::applications::{kind_param, name_or_id};
use crate::commands::{fail, id_of, uuid_of};
use crate::effective::{Inspected, Path};
use crate::findings::{Finding, FindingStatus};
use crate::{PACKAGE, PROFILE, STRUCTURE_DIAGRAM};

const NAMED: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultDiagram {
    Bound(Obj),
    NoDiagramYet,
    DoesNotApply,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingProblem {
    Missing,
    Duplicate(Vec<Obj>),
    DeadTarget { binding: Obj },
    WrongKind { binding: Obj, diagram: Obj },
    WrongOwner { binding: Obj, diagram: Obj },
}

impl std::fmt::Display for BindingProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            BindingProblem::Missing => "the package has structure diagrams but no default diagram",
            BindingProblem::Duplicate(_) => "the package has more than one default diagram",
            BindingProblem::DeadTarget { .. } => "the package's default diagram is gone",
            BindingProblem::WrongKind { .. } => "the package's default diagram is no structure diagram",
            BindingProblem::WrongOwner { .. } => "the default diagram is not the package's own",
        })
    }
}

impl std::error::Error for BindingProblem {}

impl BindingProblem {
    pub(crate) fn code(&self) -> &'static str {
        code_of(fault_of(self))
    }

    pub(crate) fn objects(&self) -> Vec<Obj> {
        match self {
            BindingProblem::Missing => Vec::new(),
            BindingProblem::Duplicate(all) => all.clone(),
            BindingProblem::DeadTarget { binding } => vec![*binding],
            BindingProblem::WrongKind { binding, diagram } | BindingProblem::WrongOwner { binding, diagram } => vec![*binding, *diagram],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnosis {
    pub owner: Option<Obj>,
    pub problem: BindingProblem,
}

pub fn resolve(store: &Store, package: Obj) -> Result<DefaultDiagram, BindingProblem> {
    if store.class_of(package).ok() != Some(PACKAGE) {
        return Ok(DefaultDiagram::DoesNotApply);
    }
    match by_id(store, defaults::bindings_of(store, package))[..] {
        [] if has_eligible(store, package) => Err(BindingProblem::Missing),
        [] => Ok(DefaultDiagram::NoDiagramYet),
        [binding] => target(store, binding, Some(package)).map(DefaultDiagram::Bound),
        ref many => Err(BindingProblem::Duplicate(many.to_vec())),
    }
}

pub fn eligible(store: &Store, package: Obj) -> Vec<Obj> {
    if store.class_of(package).ok() != Some(PACKAGE) {
        return Vec::new();
    }
    let own = archforge_diagram::views_of(store, package).0.into_iter().filter(|d| is_structure(store, *d)).collect();
    by_id(store, own)
}

pub fn has_eligible(store: &Store, package: Obj) -> bool {
    store.class_of(package).ok() == Some(PACKAGE)
        && store.referrers(package).into_iter().any(|(d, prop)| prop == diagram::ELEMENT && is_structure(store, d))
}

pub fn problems(store: &Store) -> Vec<Diagnosis> {
    let mut out: Vec<Diagnosis> = store
        .alive()
        .filter(|o| store.class_of(*o).ok() == Some(PACKAGE))
        .filter_map(|package| resolve(store, package).err().map(|problem| Diagnosis { owner: Some(package), problem }))
        .collect();
    for binding in defaults::bindings(store) {
        let owner = store.get(binding, OWNER_ELEMENT).ok().and_then(|v| v.as_ref()).filter(|o| store.is_alive(*o));
        if owner.is_some_and(|o| store.class_of(o).ok() == Some(PACKAGE)) {
            continue;
        }
        if let Err(problem) = target(store, binding, None) {
            out.push(Diagnosis { owner, problem });
        }
    }
    out.sort_by_key(|d| (d.owner.and_then(|o| store.uuid(o).ok()), first_binding(store, &d.problem)));
    out
}

pub fn findings(store: &Store, at: &Inspected) -> Vec<Finding> {
    let found = problems(store).into_iter().filter_map(|d| {
        let objs: Vec<Obj> = d.owner.into_iter().chain(d.problem.objects()).collect();
        let subjects = objs.iter().map(|o| store.uuid(*o).ok()).collect::<Option<Box<[Uuid]>>>()?;
        let paths = objs.iter().map(|o| path_of(store, *o).into()).collect();
        Some(Finding { rule: d.problem.code(), status: FindingStatus::Violation, subjects, paths, inspected: at.clone() })
    });
    found.collect()
}

pub fn path_of(store: &Store, o: Obj) -> Path {
    let class = store.class_of(o).ok();
    let plain = |x: &Obj| ![Some(DEFAULT_DIAGRAM_BINDING), Some(DIAGRAM)].contains(&store.class_of(*x).ok());
    let named = |prop| store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x)).filter(plain);
    let named_path = |x| path_with(store, x, name_or_id);
    if class == Some(DEFAULT_DIAGRAM_BINDING) {
        named(OWNER_ELEMENT).map_or_else(|| [name_or_id(store, o)].into_iter().collect(), named_path)
    } else if class == Some(DIAGRAM) {
        named(diagram::ELEMENT).map_or_else(Path::default, named_path).child(&name_or_id(store, o))
    } else {
        named_path(o)
    }
}

pub(crate) fn path_with(store: &Store, o: Obj, said: fn(&Store, Obj) -> String) -> Path {
    let starts = |c: &Obj| {
        let class = store.class_of(*c).ok();
        class == Some(archforge_core::MODEL) || (class != Some(PACKAGE) && crate::profiles::is_kind(store, *c, PACKAGE))
    };
    let (mut seen, mut names, mut at) = (HashSet::new(), Vec::new(), Some(o));
    while let Some(p) = at.filter(|p| seen.insert(*p)) {
        names.push(said(store, p));
        at = store.container(p).ok().flatten().map(|(c, _)| c).filter(|c| !starts(c));
    }
    names.into_iter().rev().collect()
}

pub(crate) fn default_get(ctx: &mut Ctx<'_, Store, ProjectView>, p: &Params) -> Result<Json, CommandError> {
    expected_revision_if_given(ctx, p)?;
    let store = &*ctx.doc;
    let package = id_of(store, p, "package", PROFILE, "a package").or_else(|_| id_of(store, p, "package", PACKAGE, "a package"))?;
    let (state, binding, diagram) = match resolve(store, package) {
        Ok(DefaultDiagram::Bound(d)) => {
            let binding = defaults::bindings_of(store, package).first().map(|b| uuid_of(store, *b)).transpose()?;
            ("bound", binding, Some(uuid_of(store, d)?))
        }
        Ok(DefaultDiagram::NoDiagramYet) => ("no_diagram_yet", None, None),
        Ok(DefaultDiagram::DoesNotApply) => ("does_not_apply", None, None),
        Err(problem) => return Err(invalid(store, package, &problem)),
    };
    Ok(json!({ "package": uuid_of(store, package)?, "state": state, "binding": binding, "diagram": diagram }))
}

pub(crate) fn entry(ctx: &mut Ctx<'_, Store, ProjectView>, p: &Params) -> Result<Json, CommandError> {
    let store = &*ctx.doc;
    let package = id_of(store, p, "package", PACKAGE, "package")?;
    match resolve(store, package) {
        Ok(DefaultDiagram::Bound(d)) => Ok(json!({ "id": uuid_of(store, d)? })),
        Ok(DefaultDiagram::NoDiagramYet | DefaultDiagram::DoesNotApply) => {
            let named = name_or_id(store, package);
            let said = format!("the package {named} has no UML structure diagram yet, so none opens; make one for it with diagram.add first");
            Err(CommandError::about("package", said).because(Reason::NoDiagramYet { package: named.into() }))
        }
        Err(problem) => Err(invalid(store, package, &problem)),
    }
}

pub(crate) fn default_set(ctx: &mut Ctx<'_, Store, ProjectView>, p: &Params) -> Result<Json, CommandError> {
    expected_revision(ctx, p)?;
    let store = &*ctx.doc;
    let package = kind_param(store, p, "package", "package", |o| store.class_of(o).ok() == Some(PACKAGE))?;
    let chosen = kind_param(store, p, "diagram", "UML structure diagram", |d| store.class_of(d).ok() == Some(DIAGRAM) && is_structure(store, d))?;
    if store.get(chosen, diagram::ELEMENT).ok().and_then(|v| v.as_ref()) != Some(package) {
        let (d, pkg) = (name_or_id(store, chosen), name_or_id(store, package));
        let own = has_eligible(store, package);
        let mend = if own { "choose one of its own structure diagrams as its default" } else { MAKE_ONE };
        let said = format!("the diagram {d} is not one of {pkg}'s own; {mend}");
        return Err(CommandError::about("diagram", said).because(Reason::NotOwnDiagram { diagram: d.into(), package: pkg.into(), own }));
    }
    let mut extra = by_id(store, defaults::bindings_of(store, package));
    let kept = (!extra.is_empty()).then(|| extra.remove(0));
    let removed = extra.iter().map(|b| uuid_of(store, *b)).collect::<Result<Vec<_>, _>>()?;
    let mut linked = BTreeMap::new();
    for b in &extra {
        for l in archforge_core::links_of(store, *b).map_err(fail)? {
            linked.insert(uuid_of(store, l)?, l);
        }
    }
    let binding = match kept {
        Some(b) => b,
        None => {
            let model = crate::commands::model(ctx.doc)?;
            let b = ctx.doc.create(DEFAULT_DIAGRAM_BINDING).map_err(fail)?;
            ctx.doc.set(b, OWNER_ELEMENT, Value::Ref(package)).map_err(fail)?;
            ctx.doc.push(model, archforge_core::model::MEMBER, Value::Ref(b)).map_err(fail)?;
            b
        }
    };
    ctx.doc.set(binding, DEFAULT_DIAGRAM, Value::Ref(chosen)).map_err(fail)?;
    for b in extra {
        archforge_core::destroy_with_links(ctx.doc, b).map_err(fail)?;
    }
    let store = &*ctx.doc;
    let links: Vec<String> = linked.into_iter().filter(|(_, l)| !store.is_alive(*l)).map(|(id, _)| id).collect();
    let (package, binding, chosen) = (uuid_of(store, package)?, uuid_of(store, binding)?, uuid_of(store, chosen)?);
    Ok(json!({ "package": package, "binding": binding, "diagram": chosen, "removed": removed, "links_removed": links }))
}

const MAKE_ONE: &str = "it has no structure diagram of its own to choose; make one for it with diagram.add first, then choose that one as its default with uml.package.default.set";

fn invalid(store: &Store, package: Obj, problem: &BindingProblem) -> CommandError {
    let id = |o: &Obj| store.uuid(*o).map(|u| u.to_string()).unwrap_or_default();
    let mut named = format!("package {}", id(&package));
    match problem {
        BindingProblem::Missing => {}
        BindingProblem::Duplicate(all) => {
            let ids: Vec<String> = all.iter().take(NAMED).map(id).collect();
            named.push_str(&format!(", bindings {}", ids.join(", ")));
            if let Some(more) = all.len().checked_sub(NAMED).filter(|n| *n > 0) {
                named.push_str(&format!(" and {more} more"));
            }
        }
        BindingProblem::DeadTarget { binding } => named.push_str(&format!(", binding {}", id(binding))),
        BindingProblem::WrongKind { binding, diagram } | BindingProblem::WrongOwner { binding, diagram } => {
            named.push_str(&format!(", binding {}, diagram {}", id(binding), id(diagram)));
        }
    }
    let (fault, own) = (fault_of(problem), has_eligible(store, package));
    let mend = match fault {
        _ if !own => MAKE_ONE,
        BindingFault::Duplicate => {
            "choose which of its structure diagrams stays its default with uml.package.default.set, which removes the other bindings"
        }
        _ => "choose one of its own structure diagrams as its default with uml.package.default.set",
    };
    CommandError::about("package", format!("{problem} ({named}); {mend}")).because(Reason::InvalidBinding { fault, own })
}

pub fn fault_of(problem: &BindingProblem) -> BindingFault {
    match problem {
        BindingProblem::Missing => BindingFault::Missing,
        BindingProblem::Duplicate(_) => BindingFault::Duplicate,
        BindingProblem::DeadTarget { .. } => BindingFault::DeadTarget,
        BindingProblem::WrongKind { .. } => BindingFault::WrongKind,
        BindingProblem::WrongOwner { .. } => BindingFault::WrongOwner,
    }
}

fn code_of(fault: BindingFault) -> &'static str {
    match fault {
        BindingFault::Missing => "default_diagram_missing",
        BindingFault::Duplicate => "default_diagram_duplicate",
        BindingFault::DeadTarget => "default_diagram_dead_target",
        BindingFault::WrongKind => "default_diagram_wrong_kind",
        BindingFault::WrongOwner => "default_diagram_wrong_owner",
    }
}

pub fn fault_of_rule(rule: &str) -> Option<BindingFault> {
    let all = [BindingFault::Missing, BindingFault::Duplicate, BindingFault::DeadTarget, BindingFault::WrongKind, BindingFault::WrongOwner];
    all.into_iter().find(|f| code_of(*f) == rule)
}

pub(crate) fn handoff_problem(store: &Store, pkg: Obj, parent: Obj) -> Option<CommandError> {
    if !archforge_diagram::views_of(store, pkg).0.into_iter().any(|d| is_structure(store, d)) {
        return None;
    }
    let named = name_or_id(store, parent);
    let own = has_eligible(store, parent);
    let (fault, said) = match resolve(store, parent) {
        Ok(DefaultDiagram::Bound(_) | DefaultDiagram::DoesNotApply) => return None,
        Ok(DefaultDiagram::NoDiagramYet) => (
            None,
            format!("its diagrams cannot move up: {named} has no structure diagram yet to be its default; make one for it with diagram.add first"),
        ),
        Err(problem) => {
            let repair = if own { "choose one of its own structure diagrams as its default with uml.package.default.set first" } else { MAKE_ONE };
            (Some(fault_of(&problem)), format!("its diagrams cannot move up: the default diagram of {named} is unsound ({problem}); {repair}"))
        }
    };
    Some(CommandError::about("ids", said).because(Reason::ParentDefaultUnsound { parent: named.into(), fault, own }))
}

fn target(store: &Store, binding: Obj, owner: Option<Obj>) -> Result<Obj, BindingProblem> {
    let named = store.get(binding, DEFAULT_DIAGRAM).ok().and_then(|v| v.as_ref());
    let Some(diagram) = named.filter(|d| store.is_alive(*d)) else { return Err(BindingProblem::DeadTarget { binding }) };
    if !is_structure(store, diagram) {
        return Err(BindingProblem::WrongKind { binding, diagram });
    }
    let of = store.get(diagram, diagram::ELEMENT).ok().and_then(|v| v.as_ref());
    if owner.is_none() || of != owner {
        return Err(BindingProblem::WrongOwner { binding, diagram });
    }
    Ok(diagram)
}

pub(crate) fn is_structure(store: &Store, d: Obj) -> bool {
    store.get(d, diagram::KIND).ok().is_some_and(|v| v.as_str() == Some(STRUCTURE_DIAGRAM))
}

fn by_id(store: &Store, mut objs: Vec<Obj>) -> Vec<Obj> {
    objs.sort_by_key(|o| store.uuid(*o).ok());
    objs
}

fn first_binding(store: &Store, problem: &BindingProblem) -> Option<Uuid> {
    let binding = match problem {
        BindingProblem::Missing => None,
        BindingProblem::Duplicate(all) => all.first().copied(),
        BindingProblem::DeadTarget { binding } | BindingProblem::WrongKind { binding, .. } | BindingProblem::WrongOwner { binding, .. } => {
            Some(*binding)
        }
    };
    binding.and_then(|b| store.uuid(b).ok())
}
