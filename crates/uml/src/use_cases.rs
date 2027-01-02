use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, Params, Reason, always};
use archforge_mof::{ClassId, Obj, PropId, Store, TypeRef, Value, name_key};
use serde_json::{Value as Json, json};

use crate::applications::name_or_id;
use crate::commands::{
    a_what, all_packages, check_name, classifiers_within, detach, element_of, fail, has_packages, id_of, live_element_of, members, name_of,
    package_of, packages, refuse, refuse_for, refuse_unseen, root_package, set_name, text, uuid_of, what, with_article,
};
use crate::nesting::{entry, owner_of};
use crate::{ASSOCIATION, CLASS, CLASSIFIER, COMPONENT, PACKAGE, STEREOTYPE, USE_CASE, classifier, component, package, use_case};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

const OWNERS: &str = "a package, a classifier of the model's own, an actor, a component or another use case does";

pub fn is_owning_classifier(store: &Store, class: ClassId) -> bool {
    let is = |of| store.universe().conforms(class, TypeRef::Class(of));
    is(CLASSIFIER) && !is(STEREOTYPE) && (is(CLASS) || !is(ASSOCIATION))
}

fn lists_of(store: &Store, owner: Obj) -> &'static [PropId] {
    match store.class_of(owner) {
        Ok(PACKAGE) => &[package::PACKAGED_ELEMENT],
        Ok(COMPONENT) => &[classifier::OWNED_USE_CASE, component::PACKAGED_ELEMENT],
        Ok(c) if is_owning_classifier(store, c) => &[classifier::OWNED_USE_CASE],
        _ => &[],
    }
}

pub fn owned(store: &Store, owner: Obj) -> Vec<Obj> {
    lists_of(store, owner).iter().flat_map(|list| members(store, owner, *list, USE_CASE)).collect()
}

pub fn classifier_owner(store: &Store, o: Obj) -> Option<Obj> {
    let (owner, list) = store.container(o).ok().flatten()?;
    let goal = store.class_of(o).ok() == Some(USE_CASE) && store.class_of(owner).ok() != Some(PACKAGE);
    (goal && lists_of(store, owner).contains(&list)).then_some(owner)
}

pub fn all(store: &Store) -> Vec<Obj> {
    owners(store).into_iter().flat_map(|o| owned(store, o)).collect()
}

fn owners(store: &Store) -> Vec<Obj> {
    let classifiers = packages(store).into_iter().flat_map(|p| classifiers_within(store, p));
    all_packages(store).into_iter().chain(classifiers).collect()
}

pub fn possible_owners(store: &Store) -> Vec<Obj> {
    owners(store).into_iter().filter(|o| owner_problem(store, None, "", *o).is_none()).collect()
}

pub fn can_be_subject(class: ClassId) -> bool {
    class == CLASS || class == COMPONENT
}

pub fn subjects(store: &Store, goal: Obj) -> Vec<Obj> {
    by_name(store, named(store, goal, use_case::SUBJECT))
}

pub fn offered(store: &Store, system: Obj) -> Vec<Obj> {
    by_name(store, named(store, system, classifier::USE_CASE))
}

fn by_name(store: &Store, mut found: Vec<Obj>) -> Vec<Obj> {
    found.sort_by_cached_key(|o| (name_key(&name_of(store, *o)), store.uuid(*o).ok()));
    found
}

fn named(store: &Store, o: Obj, list: PropId) -> Vec<Obj> {
    store.list(o, list).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|o| store.is_alive(*o)).collect()
}

fn is_subject(store: &Store, goal: Obj, subject: Obj) -> bool {
    named(store, goal, use_case::SUBJECT).contains(&subject)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubjectProblem {
    UmlOwn,
    Parameter,
    OffersNone,
    Already,
    Associated(crate::participations::Problem),
}

pub fn subject_problem(store: &Store, goal: Obj, subject: Obj) -> Option<SubjectProblem> {
    if crate::profiles::library_problem(store, subject).is_some() {
        return Some(SubjectProblem::UmlOwn);
    }
    if crate::templates::is_parameter_element(store, subject) {
        return Some(SubjectProblem::Parameter);
    }
    if !store.class_of(subject).is_ok_and(can_be_subject) {
        return Some(SubjectProblem::OffersNone);
    }
    if is_subject(store, goal, subject) {
        return Some(SubjectProblem::Already);
    }
    crate::participations::subject_problem(store, goal, subject).map(SubjectProblem::Associated)
}

pub fn subject_candidates(store: &Store, goal: Obj) -> Vec<(Obj, Option<SubjectProblem>)> {
    crate::contexts::all_systems(store).into_iter().map(|o| (o, subject_problem(store, goal, o))).collect()
}

fn subject_refusal(store: &Store, goal: Obj, subject: Obj, problem: SubjectProblem) -> CommandError {
    let on = name_or_id(store, subject);
    let offers_none = || {
        let kind = with_article(&crate::contexts::kind_word(store, subject));
        refuse_unseen("subject", format!("{on} is {kind}, which offers no use cases; a subject is a class or a component"))
    };
    match problem {
        SubjectProblem::UmlOwn => crate::profiles::library_refusal(store, "subject", subject).unwrap_or_else(offers_none),
        SubjectProblem::Parameter => {
            crate::templates::parameter_element_why(store, subject).map_or_else(offers_none, |why| refuse_for("subject", why))
        }
        SubjectProblem::OffersNone => offers_none(),
        SubjectProblem::Already => refuse_unseen("subject", format!("{on} is a subject of {} already", name_of(store, goal))),
        SubjectProblem::Associated(problem) => problem.refusal(store, "subject", goal, subject),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerProblem {
    Itself,
    Inside,
    OwnsNone,
    UmlOwn,
    Parameter,
    BuiltIn,
    NameTaken(Obj),
    Strands,
}

pub fn owner_problem(store: &Store, goal: Option<Obj>, name: &str, owner: Obj) -> Option<OwnerProblem> {
    let strands = || goal.is_some_and(|g| !crate::profiles::moving_uses(store, g, owner).is_empty());
    place_problem(store, goal, name, owner).or_else(|| strands().then_some(OwnerProblem::Strands))
}

fn place_problem(store: &Store, goal: Option<Obj>, name: &str, owner: Obj) -> Option<OwnerProblem> {
    if goal == Some(owner) {
        return Some(OwnerProblem::Itself);
    }
    if crate::profiles::library_problem(store, owner).is_some() {
        return Some(OwnerProblem::UmlOwn);
    }
    if crate::templates::is_parameter_element(store, owner) {
        return Some(OwnerProblem::Parameter);
    }
    if crate::members::is_built_in(store, owner) {
        return Some(OwnerProblem::BuiltIn);
    }
    if lists_of(store, owner).is_empty() {
        return Some(OwnerProblem::OwnsNone);
    }
    if goal.is_some_and(|g| store.contains(g, owner)) {
        return Some(OwnerProblem::Inside);
    }
    crate::names::clash(store, owner, USE_CASE, name, goal).map(OwnerProblem::NameTaken)
}

pub fn problem_text(store: &Store, goal: Option<Obj>, name: &str, owner: Obj, problem: OwnerProblem) -> String {
    let on = name_or_id(store, owner);
    match problem {
        OwnerProblem::Itself => format!("{name} cannot own itself"),
        OwnerProblem::Inside => format!("{on} lies inside {name}: owning {name} would make a cycle"),
        OwnerProblem::OwnsNone => {
            format!("{on} is {} and owns no use cases; {OWNERS}", with_article(&crate::contexts::kind_word(store, owner)))
        }
        OwnerProblem::UmlOwn => crate::profiles::library_problem(store, owner).unwrap_or_default(),
        OwnerProblem::Parameter => crate::templates::parameter_element_problem(store, owner).unwrap_or_default(),
        OwnerProblem::BuiltIn => format!("{on} is a built-in type, which never changes and owns no use cases; {OWNERS}"),
        OwnerProblem::NameTaken(s) => format!("{on} has {} named {} already", a_what(store, s), name_of(store, s)),
        OwnerProblem::Strands => goal.map(|g| stranding(store, g, owner).message).unwrap_or_default(),
    }
}

pub fn stranding(store: &Store, goal: Obj, owner: Obj) -> CommandError {
    crate::profiles::stranding(store, "owner", goal, &crate::profiles::moving_uses(store, goal, owner))
}

fn owner_refusal(store: &Store, goal: Option<Obj>, name: &str, owner: Obj, problem: OwnerProblem, taken_key: &str) -> CommandError {
    let said = problem_text(store, goal, name, owner, problem);
    match problem {
        OwnerProblem::Itself | OwnerProblem::Inside | OwnerProblem::OwnsNone => refuse_unseen("owner", said),
        OwnerProblem::UmlOwn => crate::profiles::library_refusal(store, "owner", owner).unwrap_or_else(|| refuse_unseen("owner", said)),
        OwnerProblem::Parameter => match crate::templates::parameter_element_why(store, owner) {
            Some(why) => refuse_for("owner", why),
            None => refuse_unseen("owner", said),
        },
        OwnerProblem::BuiltIn => refuse("owner", said).because(Reason::BuiltInKept { name: name_of(store, owner) }),
        OwnerProblem::NameTaken(s) => refuse(taken_key, said).because(Reason::NameTaken { kind: what(store, s), name: name_of(store, s) }),
        OwnerProblem::Strands => goal.map_or_else(|| refuse_unseen("owner", said), |g| stranding(store, g, owner)),
    }
}

pub fn candidates(store: &Store, goal: Obj) -> Vec<(Obj, Option<OwnerProblem>)> {
    let (name, profiles) = (name_of(store, goal), crate::profiles::leans_on(store, goal));
    let strands = |o: Obj| (!crate::profiles::reaches(store, o, &profiles)).then_some(OwnerProblem::Strands);
    let offered = owners(store).into_iter().filter(|o| !crate::members::is_built_in(store, *o));
    offered.map(|o| (o, place_problem(store, Some(goal), &name, o).or_else(|| strands(o)))).collect()
}

pub fn owners_called_as(store: &Store, owner: Obj) -> Vec<Obj> {
    let called = store.by_name(crate::named_element::NAME, &name_of(store, owner)).into_iter();
    let alike: std::collections::BTreeSet<Obj> = called.filter(|o| !lists_of(store, *o).is_empty()).collect();
    if alike.len() < 2 {
        return vec![owner];
    }
    let mut among: Vec<Obj> = owners(store).into_iter().filter(|o| alike.contains(o)).collect();
    if !among.contains(&owner) {
        among.push(owner);
    }
    among
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerRemoval {
    Never,
    TakesItAlong,
    MovesItUp(Obj),
    NameTakenAbove(Obj),
}

pub fn owner_removal(store: &Store, goal: Obj, owner: Obj) -> OwnerRemoval {
    if Some(owner) == root_package(store) || crate::members::removal_problem(store, owner).is_some() {
        return OwnerRemoval::Never;
    }
    match package_of(store, owner).filter(|_| store.class_of(owner).ok() == Some(PACKAGE)) {
        Some(up) if crate::names::clash(store, up, USE_CASE, &name_of(store, goal), Some(goal)).is_some() => OwnerRemoval::NameTakenAbove(up),
        Some(up) => OwnerRemoval::MovesItUp(up),
        None => OwnerRemoval::TakesItAlong,
    }
}

pub fn owner_kept_by_others(store: &Store, goal: Obj, owner: Obj) -> bool {
    match owner_removal(store, goal, owner) {
        OwnerRemoval::Never | OwnerRemoval::NameTakenAbove(_) => false,
        OwnerRemoval::TakesItAlong => crate::commands::removal_refusal(store, &[owner, goal]).is_some(),
        OwnerRemoval::MovesItUp(up) => {
            crate::commands::removal_refusal(store, &[owner]).is_some() || !crate::profiles::moving_uses(store, goal, up).is_empty()
        }
    }
}

fn goal_of(store: &Store, p: &Params) -> Result<Obj, CommandError> {
    id_of(store, p, "use_case", USE_CASE, "a use case")
}

fn place(store: &mut Store, goal: Obj, owner: Obj) -> Result<(), CommandError> {
    let list = *lists_of(store, owner).first().ok_or_else(|| owner_refusal(store, None, "", owner, OwnerProblem::OwnsNone, "owner"))?;
    store.push(owner, list, Value::Ref(goal)).map_err(fail).map(|_| ())
}

fn use_case_add(ctx: &mut C<'_>, p: &Params) -> R {
    let owner = live_element_of(ctx.doc, p, "owner")?;
    let name = text(p, "name");
    check_name(ctx.doc, None, USE_CASE, name, None)?;
    if let Some(problem) = owner_problem(ctx.doc, None, name, owner) {
        return Err(owner_refusal(ctx.doc, None, name, owner, problem, "name"));
    }
    let goal = ctx.doc.create(USE_CASE).map_err(fail)?;
    set_name(ctx.doc, goal, name)?;
    place(ctx.doc, goal, owner)?;
    ctx.view.selection = vec![goal];
    Ok(json!({ "id": uuid_of(ctx.doc, goal)? }))
}

fn use_case_rename(ctx: &mut C<'_>, p: &Params) -> R {
    let goal = goal_of(ctx.doc, p)?;
    let name = text(p, "name");
    check_name(ctx.doc, owner_of(ctx.doc, goal), USE_CASE, name, Some(goal))?;
    set_name(ctx.doc, goal, name)?;
    Ok(json!({ "id": uuid_of(ctx.doc, goal)? }))
}

fn use_case_move(ctx: &mut C<'_>, p: &Params) -> R {
    let goal = goal_of(ctx.doc, p)?;
    let to = live_element_of(ctx.doc, p, "owner")?;
    if owner_of(ctx.doc, goal) == Some(to) {
        return Ok(json!({ "id": uuid_of(ctx.doc, goal)? }));
    }
    let name = name_of(ctx.doc, goal);
    if let Some(problem) = owner_problem(ctx.doc, Some(goal), &name, to) {
        return Err(owner_refusal(ctx.doc, Some(goal), &name, to, problem, "owner"));
    }
    detach(ctx.doc, goal)?;
    place(ctx.doc, goal, to)?;
    ctx.view.selection = vec![goal];
    Ok(json!({ "id": uuid_of(ctx.doc, goal)? }))
}

fn use_case_json(store: &Store, goal: Obj) -> Json {
    let id = |o: Obj| uuid_of(store, o).unwrap_or_default();
    let short = |o: Obj| json!({ "id": id(o), "name": name_of(store, o) });
    let listed = |list| named(store, goal, list).into_iter().map(short).collect::<Vec<Json>>();
    let included = |(i, goal): (Obj, Obj)| json!({ "id": id(goal), "name": name_of(store, goal), "include": id(i) });
    let includes: Vec<Json> = crate::inclusions::included(store, goal).into_iter().map(included).collect();
    json!({
        "id": id(goal), "name": name_of(store, goal),
        "description": crate::descriptions::description_of(store, goal),
        "owner": owner_of(store, goal).map(|o| entry(store, o)), "path": crate::figures::owner_path(store, goal),
        "subjects": subjects(store, goal).into_iter().map(|s| entry(store, s)).collect::<Vec<Json>>(),
        "extension_points": listed(use_case::EXTENSION_POINT), "includes": includes, "extends": listed(use_case::EXTEND),
    })
}

fn use_case_list(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let goals = if text(p, "owner").is_empty() {
        all(store)
    } else {
        let owner = live_element_of(store, p, "owner")?;
        if let Some(problem) = owner_problem(store, None, "", owner) {
            return Err(owner_refusal(store, None, "", owner, problem, "owner"));
        }
        owned(store, owner)
    };
    Ok(json!({ "use_cases": goals.into_iter().map(|g| use_case_json(store, g)).collect::<Vec<Json>>() }))
}

fn owners_list(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let goal = goal_of(store, p)?;
    let (name, current) = (name_of(store, goal), owner_of(store, goal));
    let row = |(o, problem): (Obj, Option<OwnerProblem>)| {
        let mut row = entry(store, o);
        if let Some(fields) = row.as_object_mut() {
            fields.insert("current".into(), Json::Bool(Some(o) == current));
            fields.insert("allowed".into(), Json::Bool(problem.is_none()));
            if let Some(problem) = problem {
                fields.insert("reason".into(), Json::String(problem_text(store, Some(goal), &name, o, problem)));
            }
        }
        row
    };
    let outside = candidates(store, goal).into_iter().filter(|(_, problem)| *problem != Some(OwnerProblem::Inside));
    let owners: Vec<Json> = outside.map(row).collect();
    Ok(json!({
        "use_case": uuid_of(store, goal)?, "owner": current.map(|o| entry(store, o)),
        "path": crate::figures::owner_path(store, goal), "owners": owners,
    }))
}

fn subject_add(ctx: &mut C<'_>, p: &Params) -> R {
    let goal = goal_of(ctx.doc, p)?;
    let subject = element_of(ctx.doc, p, "subject")?;
    if let Some(problem) = subject_problem(ctx.doc, goal, subject) {
        return Err(subject_refusal(ctx.doc, goal, subject, problem));
    }
    ctx.doc.push(goal, use_case::SUBJECT, Value::Ref(subject)).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, goal)? }))
}

fn subject_remove(ctx: &mut C<'_>, p: &Params) -> R {
    let goal = goal_of(ctx.doc, p)?;
    let subject = live_element_of(ctx.doc, p, "subject")?;
    if !is_subject(ctx.doc, goal, subject) {
        let said = format!("{} is no subject of {}", name_or_id(ctx.doc, subject), name_of(ctx.doc, goal));
        return Err(refuse_unseen("subject", said));
    }
    if let Some(refused) = crate::boundaries::depicted_refusal(ctx.doc, ctx.view, goal, subject) {
        return Err(refused);
    }
    ctx.doc.remove_value(goal, use_case::SUBJECT, &Value::Ref(subject)).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, goal)? }))
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.use-case.add",
            "Add use case",
            &["Use case"],
            None,
            concat!(
                "owner: string; the id of the one element that owns it: a package, or a class, an interface, an enumeration, a data type, a primitive type, an association class, a component, an actor or another use case of the model's own; never a built-in type, a template parameter, a stereotype, a profile, an association or an object\n",
                "name: string; the goal it names, such as Reserve a book, free among the owner's use cases whatever the case; an element of another kind there may have it"
            ),
            has_packages,
            use_case_add
        ),
        cmd!(
            "uml.use-case.rename",
            "Rename use case",
            &["Use case"],
            None,
            "use_case: string; the use case's id\nname: string; the new name, free among its owner's use cases whatever the case",
            has_packages,
            use_case_rename
        ),
        cmd!(
            "uml.use-case.move",
            "Move use case",
            &["Use case"],
            None,
            concat!(
                "use_case: string; the use case's id; only its owner changes: it keeps its id, its name, its description, its subjects, its extension points, its relationships, the use cases inside it and its place on every diagram\n",
                "owner: string; the id of its new owner, any owner uml.use-case.add takes, where its name is free among the use cases whatever the case; never itself nor one inside it; deleting a classifier, a component, an actor or a use case that owns it deletes it too, while deleting a package that lies in another package moves it up into that one"
            ),
            has_packages,
            use_case_move
        ),
        cmd!(
            query "uml.use-case.list",
            "List use cases",
            &["Use case"],
            None,
            "owner: string = \"\"; the id of a package, a classifier, a component, an actor or a use case, for those it owns itself, not those further inside; nothing for every use case of the model; each with its id, its name, its description, its owner, the names of its owners from the root down (path), its subjects, which are the classes and components that offer it, its extension points and extends, and the use cases it includes, each with the id of the include that says so",
            always,
            use_case_list
        ),
        cmd!(
            query "uml.use-case.owners",
            "List a use case's possible owners",
            &["Use case"],
            None,
            "use_case: string; the use case's id; its owner, the names of its owners from the root down (path) and every package, classifier, component, actor and use case it may be moved to, each allowed or with the reason it may not, those inside it left out",
            has_packages,
            owners_list
        ),
        cmd!(
            "uml.use-case.subject.add",
            "Add subject",
            &["Use case"],
            None,
            "use_case: string; the use case's id; its owner and its figures stay\nsubject: string; the id of a class or a component that offers it, not a subject of it yet; refused while the use case is associated with another one of that subject, which UML rules out; diagram.place and diagram.move never add one, so a batch that draws the use case inside a system's boundary adds the system first",
            has_packages,
            subject_add
        ),
        cmd!(
            "uml.use-case.subject.remove",
            "Remove subject",
            &["Use case"],
            None,
            "use_case: string; the use case's id; its owner and its other subjects stay\nsubject: string; the id of one of its subjects, which stays in the model; refused while a diagram draws the use case inside that subject's boundary, with the middle of its figure in it and in no smaller one: move the figure out with diagram.move, or take it off the diagram with diagram.unplace, first or in the same batch",
            has_packages,
            subject_remove
        ),
    ]
}
