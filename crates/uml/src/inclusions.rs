use std::collections::{BTreeMap, BTreeSet, HashMap};

use archforge_diagram::ProjectView;
pub use archforge_engine::InclusionRule;
use archforge_engine::{CommandError, CommandSpec, Ctx, End, Params, Reason};
use archforge_mof::{Delta, Obj, Op, PropId, Store, Value};
use serde_json::{Value as Json, json};

use crate::commands::{fail, has_packages, refuse, refuse_unseen, uuid_of};
use crate::nesting::told_apart;
use crate::profiles::named_text;
use crate::{INCLUDE, USE_CASE, include, use_case};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

const NAMED: usize = 4;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Way {
    pub through: Vec<Obj>,
    pub omitted: usize,
}

impl Way {
    fn of(through: Vec<Obj>, omitted: usize) -> Way {
        match through.as_slice() {
            [first, second, left_out @ .., last] if omitted > 0 || through.len() > NAMED => {
                Way { omitted: omitted.saturating_add(left_out.len()), through: vec![*first, *second, *last] }
            }
            _ => Way { through, omitted },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Itself,
    Again(Obj),
    Circle(Way),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    Including(Obj),
    Included(Obj),
}

#[derive(Debug, Clone)]
pub struct Choice {
    kept: Obj,
    joined: HashMap<Obj, Obj>,
    ways: HashMap<Obj, Way>,
}

impl Choice {
    pub fn of(store: &Store, kept: Kept, except: Option<Obj>) -> Choice {
        let (goal, joined) = match kept {
            Kept::Including(goal) => (goal, included(store, goal)),
            Kept::Included(goal) => (goal, including(store, goal)),
        };
        let joined = joined.into_iter().filter(|(i, _)| Some(*i) != except).map(|(i, goal)| (goal, i));
        Choice { kept: goal, joined: joined.collect(), ways: ways(store, kept, except) }
    }

    pub fn problem(&self, goal: Obj) -> Option<Problem> {
        if goal == self.kept {
            return Some(Problem::Itself);
        }
        let again = self.joined.get(&goal).map(|i| Problem::Again(*i));
        again.or_else(|| self.ways.get(&goal).cloned().map(Problem::Circle))
    }
}

pub fn problem(store: &Store, including: Obj, included: Obj, except: Option<Obj>) -> Option<Problem> {
    Choice::of(store, Kept::Included(included), except).problem(including)
}

pub fn ends(store: &Store, i: Obj) -> (Option<Obj>, Option<Obj>) {
    let one = |prop: PropId| store.get(i, prop).ok().and_then(|v| v.as_ref()).filter(|o| store.is_alive(*o));
    (one(include::INCLUDING_CASE), one(include::ADDITION))
}

pub fn included(store: &Store, goal: Obj) -> Vec<(Obj, Obj)> {
    let made = store.list(goal, use_case::INCLUDE).unwrap_or_default();
    made.iter().filter_map(Value::as_ref).filter_map(|i| Some((i, ends(store, i).1?))).collect()
}

pub fn including(store: &Store, goal: Obj) -> Vec<(Obj, Obj)> {
    let made = store.referring(goal).filter(|(_, prop)| *prop == include::ADDITION);
    made.filter_map(|(i, _)| Some((i, ends(store, i).0?))).collect()
}

fn ways(store: &Store, kept: Kept, except: Option<Obj>) -> HashMap<Obj, Way> {
    let counted = |pairs: Vec<(Obj, Obj)>| pairs.into_iter().filter(|(i, _)| Some(*i) != except).map(|(_, goal)| goal).collect::<Vec<Obj>>();
    let (Kept::Including(start) | Kept::Included(start)) = kept;
    let mut ways = HashMap::from([(start, Way::default())]);
    let mut level = vec![start];
    while !level.is_empty() {
        let (mut next, mut found) = (Vec::new(), HashMap::new());
        for at in level {
            let onward = match kept {
                Kept::Included(_) => included(store, at),
                Kept::Including(_) => including(store, at),
            };
            for goal in counted(onward) {
                if ways.contains_key(&goal) || found.contains_key(&goal) {
                    continue;
                }
                let by = match kept {
                    Kept::Included(_) => at,
                    Kept::Including(_) => counted(included(store, goal)).into_iter().find(|g| ways.contains_key(g)).unwrap_or(at),
                };
                let Way { through, omitted } = ways.get(&by).cloned().unwrap_or_default();
                let passed = Some(by).filter(|by| *by != start).into_iter();
                let through = match kept {
                    Kept::Included(_) => through.into_iter().chain(passed).collect(),
                    Kept::Including(_) => passed.chain(through).collect(),
                };
                found.insert(goal, Way::of(through, omitted));
                next.push(goal);
            }
        }
        ways.extend(found);
        level = next;
    }
    ways
}

impl Problem {
    pub fn why(&self, store: &Store, including: Obj, included: Obj) -> String {
        let text = self.rule(store, including, included).map_or_else(|| "a use case cannot include itself".into(), |rule| text_of(&rule));
        match self {
            Problem::Again(i) => format!("{text}, by the include {}", uuid_of(store, *i).unwrap_or_default()),
            _ => text,
        }
    }

    pub fn reason(&self, store: &Store, including: Obj, included: Obj) -> Reason {
        let itself = Reason::Itself { relationship: "include", kind: "use case" };
        self.rule(store, including, included).map_or(itself, |rule| Reason::Inclusion(Box::new(rule)))
    }

    pub(crate) fn refusal(&self, store: &Store, key: &str, including: Obj, included: Obj) -> CommandError {
        refuse(key, self.why(store, including, included)).because(self.reason(store, including, included))
    }

    pub fn rule(&self, store: &Store, including: Obj, included: Obj) -> Option<InclusionRule> {
        Some(match self {
            Problem::Itself => return None,
            Problem::Again(_) => {
                let called = |goal: Obj| told_apart(store, &[including, included], goal);
                InclusionRule::Again { including: called(including), included: called(included) }
            }
            Problem::Circle(way) => {
                let among: Vec<Obj> = [included, including].into_iter().chain(way.through.iter().copied()).collect();
                let called = |goal: Obj| told_apart(store, &among, goal);
                let through = way.through.iter().map(|goal| called(*goal)).collect();
                InclusionRule::Circle { included: called(included), through, omitted: way.omitted, including: called(including) }
            }
        })
    }
}

fn text_of(rule: &InclusionRule) -> String {
    match rule {
        InclusionRule::Again { including, included } => format!("{} includes {} already", named_text(including), named_text(included)),
        InclusionRule::Circle { included, through, omitted, including } => {
            let mut names: Vec<String> = through.iter().map(named_text).collect();
            if *omitted > 0 {
                names.insert(names.len().saturating_sub(1), format!("{omitted} more"));
            }
            let through = match names.split_last() {
                None => String::new(),
                Some((only, [])) => format!(" through {only}"),
                Some((last, rest)) => format!(" through {} and {last}", rest.join(", ")),
            };
            let (included, including) = (named_text(included), named_text(including));
            format!("{included} already includes {including}{through}. A use case cannot include itself, even through another use case.")
        }
    }
}

pub(crate) fn commit_problem(store: &Store, delta: &Delta) -> Option<CommandError> {
    let mut before: BTreeMap<(Obj, PropId), Option<Obj>> = BTreeMap::new();
    for op in &delta.0 {
        if let Op::Set { obj, prop, old, .. } = op
            && [include::INCLUDING_CASE, include::ADDITION].contains(prop)
        {
            before.entry((*obj, *prop)).or_insert(old.as_ref());
        }
    }
    let written: BTreeSet<Obj> = before.keys().map(|(i, _)| *i).filter(|i| store.is_alive(*i)).collect();
    written.into_iter().find_map(|i| {
        let (Some(including), Some(included)) = ends(store, i) else { return None };
        let was = |prop: PropId, now: Obj| before.get(&(i, prop)).copied().unwrap_or(Some(now));
        if was(include::INCLUDING_CASE, including) == Some(including) && was(include::ADDITION, included) == Some(included) {
            return None;
        }
        let problem =
            if including == included { Problem::Itself } else { Problem::Circle(ways(store, Kept::Included(included), Some(i)).remove(&including)?) };
        Some(CommandError { key: None, ..problem.refusal(store, "", including, included) })
    })
}

pub(crate) fn goal_at(store: &Store, p: &Params, key: &str, end: End) -> Result<Obj, CommandError> {
    crate::relations::model_end(store, p, key, end, "include", |class| class == USE_CASE, "use cases")
}

fn include_add(ctx: &mut C<'_>, p: &Params) -> R {
    let including = goal_at(ctx.doc, p, "including", End::Source)?;
    let included = goal_at(ctx.doc, p, "included", End::Target)?;
    if let Some(problem) = problem(ctx.doc, including, included, None) {
        return Err(problem.refusal(ctx.doc, "included", including, included));
    }
    let i = ctx.doc.create(INCLUDE).map_err(fail)?;
    ctx.doc.set(i, include::ADDITION, Value::Ref(included)).map_err(fail)?;
    ctx.doc.push(including, use_case::INCLUDE, Value::Ref(i)).map_err(fail)?;
    ctx.view.selection = vec![i];
    Ok(json!({ "id": uuid_of(ctx.doc, i)? }))
}

pub(crate) fn reconnect(store: &mut Store, i: Obj, source: bool, onto: Obj, other: Option<Obj>) -> Result<(), CommandError> {
    let was = ends(store, i);
    let (including, included) = if source { (Some(onto), other.or(was.1)) } else { (other.or(was.0), Some(onto)) };
    if (including, included) == was {
        return Ok(());
    }
    let (Some(including), Some(included)) = (including, included) else {
        return Err(refuse_unseen("relationship", "the include joins no two use cases; remove it and add it again"));
    };
    if let Some(problem) = problem(store, including, included, Some(i)) {
        let key = if (if source { was.0 } else { was.1 }) == Some(onto) { "other" } else { "class" };
        return Err(problem.refusal(store, key, including, included));
    }
    if was.0 != Some(including) {
        if let Some(was) = was.0 {
            store.remove_value(was, use_case::INCLUDE, &Value::Ref(i)).map_err(fail)?;
        }
        store.push(including, use_case::INCLUDE, Value::Ref(i)).map_err(fail)?;
    }
    store.set(i, include::ADDITION, Value::Ref(included)).map_err(fail)
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![cmd!(
        "uml.include.add",
        "Add include",
        &["Include"],
        None,
        concat!(
            "including: string; the id of the use case that includes the other, such as Reserve a book; it owns the include\n",
            "included: string; the id of the use case whose behaviour it takes in, such as Check availability, which stays one use case however many include it; any two use cases of the model, wherever they are owned, each pair once in this direction; never one that already includes the including use case, directly or through others, as no use case includes itself: refused with the use cases on the shortest way back, in order; extends, generalizations and associations do not count in that"
        ),
        has_packages,
        include_add
    )]
}
