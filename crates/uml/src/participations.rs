use std::collections::{BTreeMap, BTreeSet};

use archforge_engine::{CommandError, CommonSubject, Params, ParticipationRule, Reason};
use archforge_mof::{Delta, Obj, Op, PropId, Store, TypeRef, Value};

use crate::applications::name_or_id;
use crate::commands::{a_what, classifier_of, element_of, name_of, refuse, uuid_of};
use crate::{ACTOR, ASSOCIATION, BEHAVIOR, CLASS, COMPONENT, PROPERTY, USE_CASE, association, nary, typed_element, use_case};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Participation {
    pub actor: Obj,
    pub goal: Obj,
    pub actor_end: Obj,
    pub goal_end: Obj,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    ActorPartner,
    OnlyActorWithGoal,
    KeepsKind(Obj),
    Again(Obj),
    CommonSubject { goal: Obj, other: Obj, subject: Obj },
}

pub fn takes_part<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> bool {
    store.class_of(o).is_ok_and(|c| c == ACTOR || c == USE_CASE)
}

pub fn of(store: &Store, a: Obj) -> Option<Participation> {
    if store.class_of(a).ok() != Some(ASSOCIATION) {
        return None;
    }
    let [first, second] = crate::figures::member_ends(store, a)?;
    let pair = |actor_end: Obj, goal_end: Obj| {
        let (actor, goal) = (nary::end_type(store, actor_end)?, nary::end_type(store, goal_end)?);
        (is(store, actor, ACTOR) && is(store, goal, USE_CASE)).then_some(Participation { actor, goal, actor_end, goal_end })
    };
    pair(first, second).or_else(|| pair(second, first))
}

pub fn between(store: &Store, one: Obj, other: Obj) -> Vec<Obj> {
    joining(store, one, other).into_iter().filter(|a| of(store, *a).is_some()).collect()
}

pub fn joining(store: &Store, one: Obj, other: Obj) -> Vec<Obj> {
    let joins = |a: &Obj| {
        let ends = is(store, *a, ASSOCIATION).then(|| crate::figures::ends(store, *a)).flatten();
        ends.is_some_and(|ends| [(one, other), (other, one)].contains(&ends))
    };
    let fewer = if store.referring(one).count() <= store.referring(other).count() { one } else { other };
    let mut out: Vec<Obj> = joined_ends(store, fewer).into_iter().map(|(_, a)| a).filter(joins).collect();
    out.sort();
    out.dedup();
    out
}

pub fn join_problem(store: &Store, from: Obj, to: Obj) -> Option<Problem> {
    pair_problem(store, from, to).or_else(|| between(store, from, to).first().map(|a| Problem::Again(*a)))
}

pub fn move_problem(store: &Store, a: Obj, end: Obj, onto: Obj) -> Option<Problem> {
    let other = nary::ends(store, a).into_iter().find(|e| *e != end)?;
    ends_problem(store, a, [(end, onto), (other, nary::end_type(store, other)?)])
}

pub fn ends_problem(store: &Store, a: Obj, moves: [(Obj, Obj); 2]) -> Option<Problem> {
    let (was, now) = (moves.map(|(end, _)| nary::end_type(store, end)), moves.map(|(_, onto)| onto));
    if was == now.map(Some) || !was.into_iter().flatten().chain(now).any(|o| takes_part(store, o)) {
        return None;
    }
    let of_another_kind = was.into_iter().zip(now).find_map(|(was, onto)| (!same_kind(store, was?, onto)).then_some(onto));
    match pair_problem(store, now[0], now[1]) {
        Some(Problem::OnlyActorWithGoal) if of_another_kind.is_none() && !was.contains(&None) => None,
        None => of_another_kind.map(Problem::KeepsKind).or_else(|| between(store, now[0], now[1]).into_iter().find(|b| *b != a).map(Problem::Again)),
        refused => refused,
    }
}

pub(crate) fn same_kind(store: &Store, was: Obj, onto: Obj) -> bool {
    store.class_of(was).ok() == store.class_of(onto).ok() || (is_plain_class(store, was) && is_plain_class(store, onto))
}

pub fn subject_problem(store: &Store, goal: Obj, subject: Obj) -> Option<Problem> {
    let offered = |other: &Obj| *other == goal || crate::use_cases::subjects(store, *other).contains(&subject);
    let other = associated_goals(store, goal).into_iter().find(offered)?;
    Some(Problem::CommonSubject { goal, other, subject })
}

pub fn associated_goals(store: &Store, goal: Obj) -> Vec<Obj> {
    let others = |(end, a): (Obj, Obj)| nary::ends(store, a).into_iter().filter(move |e| *e != end).filter_map(|e| nary::end_type(store, e));
    let mut out: Vec<Obj> = joined_ends(store, goal).into_iter().flat_map(others).filter(|o| is(store, *o, USE_CASE)).collect();
    out.sort();
    out.dedup();
    out
}

impl Problem {
    pub fn why(self, store: &Store, from: Obj, to: Obj) -> String {
        let named = |o: Obj| format!("{} ({})", name_of(store, o), uuid_of(store, o).unwrap_or_default());
        match self {
            Problem::ActorPartner => format!(
                "{} is {} and {} is {}: UML associates an actor only with a use case, a component or a class",
                uuid_of(store, from).unwrap_or_default(),
                a_what(store, from),
                uuid_of(store, to).unwrap_or_default(),
                a_what(store, to)
            ),
            Problem::OnlyActorWithGoal => format!(
                "{} is {} and {} is {}: UML allows their association, but Archforge associates an actor only with a use case and a use case only with an actor",
                uuid_of(store, from).unwrap_or_default(),
                a_what(store, from),
                uuid_of(store, to).unwrap_or_default(),
                a_what(store, to)
            ),
            Problem::KeepsKind(onto) => format!(
                "{} is {}: an end of an association with an actor or a use case moves only onto an element of its own kind, a class and a component being one kind",
                uuid_of(store, onto).unwrap_or_default(),
                a_what(store, onto)
            ),
            Problem::Again(a) => format!(
                "{} and {} are associated already, by the association {}; an actor and a use case are associated once",
                named(from),
                named(to),
                uuid_of(store, a).unwrap_or_default()
            ),
            Problem::CommonSubject { goal, other, subject } if goal == other => {
                format!(
                    "UML allows no use case with a subject to be associated with itself: {} cannot be a subject of {}",
                    named(subject),
                    named(goal)
                )
            }
            Problem::CommonSubject { goal, other, subject } => format!(
                "UML allows no association between two use cases with a subject in common: {} cannot be a subject of both {} and {} while they are associated",
                named(subject),
                named(goal),
                named(other)
            ),
        }
    }

    pub fn reason(self, store: &Store) -> Reason {
        match self {
            Problem::ActorPartner => Reason::Participation(ParticipationRule::ActorPartner),
            Problem::OnlyActorWithGoal => Reason::Participation(ParticipationRule::OnlyActorWithGoal),
            Problem::KeepsKind(_) => Reason::Participation(ParticipationRule::KeepsKind),
            Problem::Again(_) => Reason::Again { relationship: "association" },
            Problem::CommonSubject { goal, other, subject } => {
                let [goal_name, other_name] = told_apart(store, goal, other);
                let other = (goal != other).then_some(other_name);
                Reason::CommonSubject(Box::new(CommonSubject { goal: goal_name, other, subject: name_or_id(store, subject).into() }))
            }
        }
    }

    pub(crate) fn refusal(self, store: &Store, key: &str, from: Obj, to: Obj) -> CommandError {
        refuse(key, self.why(store, from, to)).because(self.reason(store))
    }
}

fn told_apart(store: &Store, one: Obj, other: Obj) -> [Box<str>; 2] {
    let pair = [one, other];
    let names = pair.map(|o| name_or_id(store, o));
    if one == other || !archforge_mof::same_name(&names[0], &names[1]) {
        return names.map(Into::into);
    }
    pair.map(|o| {
        let path = crate::nesting::owners(store, o).into_iter().chain([o]).map(|o| name_of(store, o));
        path.collect::<Vec<_>>().join("::").into()
    })
}

pub(crate) fn end_of(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let o = element_of(store, p, key)?;
    if takes_part(store, o) || is(store, o, COMPONENT) { Ok(o) } else { classifier_of(store, p, key) }
}

pub(crate) fn nary_refusal(store: &Store, key: &str, o: Obj) -> Option<CommandError> {
    let why = || {
        let id = uuid_of(store, o).unwrap_or_default();
        format!(
            "{id} is {}, and UML gives an association with an actor or a use case exactly two ends; an n-ary association joins classes and interfaces",
            a_what(store, o)
        )
    };
    takes_part(store, o).then(|| refuse(key, why()).because(Reason::Participation(ParticipationRule::TwoEnds)))
}

pub fn is_drawn_between_both(store: &Store, a: Obj) -> bool {
    is(store, a, ASSOCIATION) && undrawn_end(store, a).is_none()
}

fn undrawn_end(store: &Store, a: Obj) -> Option<Obj> {
    nary::ends(store, a).into_iter().filter_map(|e| nary::end_type(store, e)).find(|o| !takes_part(store, *o))
}

pub(crate) fn drawn_refusal(store: &Store, a: Obj) -> Option<CommandError> {
    let o = undrawn_end(store, a)?;
    let why = format!(
        "the association {} ends at {}, {}: a UML use case diagram draws an association only when each of its ends is an actor or a use case",
        uuid_of(store, a).unwrap_or_default(),
        name_or_id(store, o),
        a_what(store, o)
    );
    Some(refuse("element", why).because(Reason::Participation(ParticipationRule::DrawnBetweenBoth)))
}

pub(crate) fn plain_refusal(key: &str) -> CommandError {
    let why =
        "an association of an actor and a use case has no direction and no aggregation: neither end is navigable, and neither is a whole or a part";
    refuse(key, why).because(Reason::Participation(ParticipationRule::Plain))
}

fn is(store: &Store, o: Obj, class: archforge_mof::ClassId) -> bool {
    store.class_of(o).ok() == Some(class)
}

fn is_plain_class(store: &Store, o: Obj) -> bool {
    let conforms = |of| store.class_of(o).is_ok_and(|c| store.universe().conforms(c, TypeRef::Class(of)));
    conforms(CLASS) && !conforms(BEHAVIOR)
}

fn pair_problem(store: &Store, one: Obj, other: Obj) -> Option<Problem> {
    let [actors, goals] = [ACTOR, USE_CASE].map(|class| [one, other].into_iter().filter(|o| is(store, *o, class)).count());
    match (actors, goals) {
        (0, 0) | (1, 1) => None,
        (1, 0) if is_plain_class(store, one) || is_plain_class(store, other) => Some(Problem::OnlyActorWithGoal),
        (1 | 2, _) => Some(Problem::ActorPartner),
        (_, 2) => {
            Some(common_subject(store, one, other).map_or(Problem::OnlyActorWithGoal, |s| Problem::CommonSubject { goal: one, other, subject: s }))
        }
        _ => Some(Problem::OnlyActorWithGoal),
    }
}

fn common_subject(store: &Store, goal: Obj, other: Obj) -> Option<Obj> {
    let offering = crate::use_cases::subjects(store, other);
    crate::use_cases::subjects(store, goal).into_iter().find(|s| offering.contains(s))
}

fn joined_ends(store: &Store, o: Obj) -> Vec<(Obj, Obj)> {
    let ends = store.referring(o).filter(|(e, prop)| *prop == typed_element::TYPE && is(store, *e, PROPERTY));
    ends.filter_map(|(e, _)| Some((e, crate::relations::association_at(store, e)?))).collect()
}

#[derive(Default)]
struct Before {
    types: BTreeMap<Obj, Option<Obj>>,
    gained: BTreeMap<(Obj, PropId, Obj), i64>,
}

impl Before {
    fn of(delta: &Delta) -> Before {
        let mut before = Before::default();
        for op in &delta.0 {
            match op {
                Op::Set { obj, prop, old, .. } if *prop == typed_element::TYPE => _ = before.types.entry(*obj).or_insert(old.as_ref()),
                Op::Insert { obj, prop, value, .. } => before.count(*obj, *prop, value, 1),
                Op::Remove { obj, prop, value, .. } => before.count(*obj, *prop, value, -1),
                _ => {}
            }
        }
        before.gained.retain(|_, n| *n > 0);
        before
    }

    fn count(&mut self, obj: Obj, prop: PropId, value: &Value, by: i64) {
        if [use_case::SUBJECT, association::MEMBER_END].contains(&prop)
            && let Some(value) = value.as_ref()
        {
            *self.gained.entry((obj, prop, value)).or_default() += by;
        }
    }

    fn had(&self, obj: Obj, prop: PropId, value: Obj) -> bool {
        !self.gained.contains_key(&(obj, prop, value))
    }

    fn joined(&self, store: &Store, a: Obj, ends: [Obj; 2], goals: [Obj; 2]) -> bool {
        let were = ends.map(|e| self.types.get(&e).copied().unwrap_or_else(|| nary::end_type(store, e)));
        let [one, other] = goals.map(Some);
        ends.iter().all(|e| self.had(a, association::MEMBER_END, *e)) && (were == [one, other] || were == [other, one])
    }

    fn touched(&self, store: &Store) -> BTreeSet<Obj> {
        let retyped = self.types.keys().filter(|e| store.is_alive(**e)).filter_map(|e| crate::relations::association_at(store, *e));
        let of_gained = |(obj, prop, _): &(Obj, PropId, Obj)| match *prop {
            use_case::SUBJECT => joined_ends(store, *obj).into_iter().map(|(_, a)| a).collect(),
            _ => vec![*obj],
        };
        retyped.chain(self.gained.keys().filter(|(obj, ..)| store.is_alive(*obj)).flat_map(of_gained)).collect()
    }
}

pub(crate) fn commit_problem(store: &Store, delta: &Delta) -> Option<CommandError> {
    let before = Before::of(delta);
    before.touched(store).into_iter().find_map(|a| new_common_subject(store, &before, a))
}

fn new_common_subject(store: &Store, before: &Before, a: Obj) -> Option<CommandError> {
    let ends = nary::ends(store, a);
    let goals: Vec<(Obj, Obj)> = ends.into_iter().filter_map(|e| Some((e, nary::end_type(store, e).filter(|o| is(store, *o, USE_CASE))?))).collect();
    let pairs = goals.iter().enumerate().flat_map(|(i, one)| goals.iter().skip(i + 1).map(move |other| (*one, *other)));
    for ((end, goal), (other_end, other)) in pairs {
        let was_joined = before.joined(store, a, [end, other_end], [goal, other]);
        let offering = crate::use_cases::subjects(store, other);
        let kept = |s: Obj| was_joined && [goal, other].into_iter().all(|g| before.had(g, use_case::SUBJECT, s));
        if let Some(subject) = crate::use_cases::subjects(store, goal).into_iter().find(|s| offering.contains(s) && !kept(*s)) {
            let problem = Problem::CommonSubject { goal, other, subject };
            return Some(CommandError { key: None, ..problem.refusal(store, "", goal, other) });
        }
    }
    None
}
