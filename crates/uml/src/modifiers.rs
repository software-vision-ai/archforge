use archforge_mof::{Obj, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::commands::{fail, name_of, refuse, short, uuid_of};
use crate::values::{self, ValueForm};
use crate::{
    LITERAL_STRING, PROPERTY, association, literal_integer, literal_unlimited_natural, multiplicity_element, property, structural_feature,
    typed_element,
};
use archforge_engine::{CommandError, Params, Reason, TargetRule};

pub const MAX_TARGETS: usize = 32;
const LISTED: usize = 12;

fn one<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

fn list(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x)).collect()
}

fn flag<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: archforge_mof::PropId, otherwise: bool) -> bool {
    store.get(o, prop).ok().and_then(|v| v.as_bool()).unwrap_or(otherwise)
}

pub fn default_text(store: &Store, p: Obj) -> String {
    one(store, p, property::DEFAULT_VALUE).map(|v| values::text(store, v)).unwrap_or_default()
}

pub fn default_shown(store: &Store, p: Obj) -> Option<String> {
    default_within(store, p, usize::MAX)
}

pub fn default_within<S: crate::reads::Reads + ?Sized>(store: &S, p: Obj, chars: usize) -> Option<String> {
    let v = one(store, p, property::DEFAULT_VALUE)?;
    let text = values::text_within(store, v, chars);
    (!text.is_empty()).then(|| if store.class_of(v).ok() == Some(LITERAL_STRING) { format!("\"{text}\"") } else { text })
}

pub fn set_default(store: &mut Store, p: Obj, value: Option<&values::Value>) -> Result<(), CommandError> {
    if let Some(old) = one(store, p, property::DEFAULT_VALUE) {
        store.destroy(old).map_err(fail)?;
    }
    let Some(value) = value else { return Ok(()) };
    let o = values::make(store, value, one(store, p, typed_element::TYPE))?;
    store.set(p, property::DEFAULT_VALUE, Value::Ref(o)).map_err(fail)
}

pub fn set_type(store: &mut Store, p: Obj, ty: Option<Obj>) -> Result<(), CommandError> {
    let ty = ty.map_or(Value::Null, Value::Ref);
    if let Some(d) = one(store, p, property::DEFAULT_VALUE) {
        store.set(d, typed_element::TYPE, ty.clone()).map_err(fail)?;
    }
    store.set(p, typed_element::TYPE, ty).map_err(fail)
}

pub fn bounds<S: crate::reads::Reads + ?Sized>(store: &S, p: Obj) -> (u64, Option<u64>) {
    let lower = match one(store, p, multiplicity_element::LOWER_VALUE).map(|v| store.get(v, literal_integer::VALUE)) {
        Some(Ok(Value::Int(n))) => u64::try_from(n).unwrap_or(0),
        _ => 1,
    };
    let upper = match one(store, p, multiplicity_element::UPPER_VALUE).map(|v| store.get(v, literal_unlimited_natural::VALUE)) {
        Some(Ok(Value::Unlimited(n))) => n,
        _ => Some(1),
    };
    (lower, upper)
}

pub fn multi_valued<S: crate::reads::Reads + ?Sized>(store: &S, p: Obj) -> bool {
    bounds(store, p).1.is_none_or(|u| u > 1)
}

pub fn is_composite(store: &Store, p: Obj) -> bool {
    matches!(store.get(p, property::AGGREGATION), Ok(Value::Enum(2)))
}

pub fn flags<S: crate::reads::Reads + ?Sized>(store: &S, p: Obj) -> (bool, bool, bool, bool) {
    (
        flag(store, p, property::IS_DERIVED, false),
        flag(store, p, structural_feature::IS_READ_ONLY, false),
        flag(store, p, multiplicity_element::IS_ORDERED, false),
        flag(store, p, multiplicity_element::IS_UNIQUE, true),
    )
}

pub fn subsets(store: &Store, p: Obj) -> Vec<Obj> {
    list(store, p, property::SUBSETTED_PROPERTY)
}

pub fn redefines(store: &Store, p: Obj) -> Vec<Obj> {
    list(store, p, property::REDEFINED_PROPERTY)
}

pub fn braces(store: &Store, p: Obj) -> Vec<String> {
    braces_within(store, p, usize::MAX)
}

pub fn braces_within<S: crate::reads::Reads + ?Sized>(store: &S, p: Obj, chars: usize) -> Vec<String> {
    let held = |t: Obj| {
        let name = crate::figures::shared_name(store, t).unwrap_or_default();
        if chars == usize::MAX { name.to_string() } else { name.chars().take(chars).collect() }
    };
    let (_, read_only, ordered, unique) = flags(store, p);
    let multi = multi_valued(store, p);
    let mut out = Vec::new();
    if crate::relations::is_leaf(store, p) {
        out.push("leaf".to_string());
    }
    if read_only {
        out.push("readOnly".to_string());
    }
    if multi && ordered {
        out.push("ordered".into());
    }
    if multi && !unique {
        out.push("nonunique".into());
    }
    let live = |prop| store.walk(p, prop).filter_map(|v| v.as_ref()).filter(|t| store.is_alive(*t));
    let named = live(property::SUBSETTED_PROPERTY).map(|t| ("subsets", t)).chain(live(property::REDEFINED_PROPERTY).map(|t| ("redefines", t)));
    let mut written = out.iter().map(|w| w.chars().count().saturating_add(2)).fold(0, usize::saturating_add);
    for (word, t) in named {
        if written > chars {
            break;
        }
        let said = format!("{word} {}", held(t));
        written = written.saturating_add(said.chars().count().saturating_add(2));
        out.push(said);
    }
    out
}

pub fn suffix(store: &Store, p: Obj) -> String {
    crate::figures::modifier_text(default_shown(store, p).as_deref(), &braces(store, p))
}

pub fn is_derived<S: crate::reads::Reads + ?Sized>(store: &S, p: Obj) -> bool {
    flag(store, p, property::IS_DERIVED, false)
}

fn association_of(store: &Store, p: Obj) -> Option<Obj> {
    one(store, p, property::ASSOCIATION)
}

pub fn context_of(store: &Store, p: Obj) -> Vec<Obj> {
    match association_of(store, p) {
        Some(a) => {
            list(store, a, association::MEMBER_END).into_iter().filter(|e| *e != p).filter_map(|e| one(store, e, typed_element::TYPE)).collect()
        }
        None => {
            store.container(p).ok().flatten().map(|(c, _)| c).filter(|c| store.class_of(*c).is_ok_and(crate::is_classifier)).into_iter().collect()
        }
    }
}

pub fn properties_of(store: &Store, c: Obj) -> Vec<Obj> {
    let mut out = crate::members::attributes(store, c);
    for (src, prop) in store.referrers(c) {
        if prop != typed_element::TYPE || store.class_of(src).ok() != Some(PROPERTY) {
            continue;
        }
        let Some(a) = association_of(store, src) else { continue };
        out.extend(list(store, a, association::MEMBER_END).into_iter().filter(|e| *e != src));
    }
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|p| seen.insert(*p));
    out
}

pub fn generals_of(store: &Store, c: Obj) -> Vec<Obj> {
    let mut seen = std::collections::BTreeSet::from([c]);
    let mut stack = crate::relations::generals(store, c);
    let mut out = Vec::new();
    while let Some(g) = stack.pop() {
        if seen.insert(g) {
            out.push(g);
            stack.extend(crate::relations::generals(store, g));
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    pub itself: Option<Obj>,
    pub context: Vec<Obj>,
    pub ty: Option<Obj>,
    pub lower: u64,
    pub upper: Option<u64>,
    pub composite: bool,
    pub name: String,
}

impl Shape {
    pub fn of(store: &Store, p: Obj) -> Shape {
        let (lower, upper) = bounds(store, p);
        Shape {
            itself: Some(p),
            context: context_of(store, p),
            ty: one(store, p, typed_element::TYPE),
            lower,
            upper,
            composite: is_composite(store, p),
            name: name_of(store, p),
        }
    }

    fn subset_owners(&self, store: &Store) -> Vec<Obj> {
        let mut out = self.context.clone();
        for c in &self.context {
            out.extend(generals_of(store, *c));
        }
        let mut seen = std::collections::BTreeSet::new();
        out.retain(|c| seen.insert(*c));
        out
    }

    fn redefine_owners(&self, store: &Store) -> Vec<Obj> {
        let mut out = Vec::new();
        for c in &self.context {
            out.extend(generals_of(store, *c));
        }
        let mut seen = std::collections::BTreeSet::new();
        out.retain(|c| seen.insert(*c));
        out
    }

    fn conforms(&self, store: &Store, target: Obj) -> bool {
        match (one(store, target, typed_element::TYPE), self.ty) {
            (None, _) => true,
            (Some(t), Some(mine)) => mine == t || crate::relations::specializes(store, mine, t),
            (Some(_), None) => false,
        }
    }
}

struct Reach {
    order: Vec<Obj>,
    set: std::collections::BTreeSet<Obj>,
}

impl Reach {
    fn of(store: &Store, owners: &[Obj]) -> Reach {
        let mut set = std::collections::BTreeSet::new();
        let order = owners.iter().flat_map(|c| properties_of(store, *c)).filter(|p| set.insert(*p)).collect();
        Reach { order, set }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetProblem {
    NotAProperty,
    Itself,
    Unnamed,
    OutOfReach,
    SameName,
    Cycle,
    Type,
    Upper,
    Multiplicity,
    Composite,
    Leaf,
}

impl TargetProblem {
    pub fn why(self, redefining: bool) -> &'static str {
        match (self, redefining) {
            (TargetProblem::NotAProperty, _) => "is not a property; an attribute or an association's end is",
            (TargetProblem::Itself, false) => "is the property itself; a property subsets another",
            (TargetProblem::Itself, true) => "is the property itself; a property redefines another",
            (TargetProblem::Unnamed, _) => "has no name, so the braces could not name it; name it first",
            (TargetProblem::OutOfReach, false) => {
                "is not a property of this property's classifier or of a classifier it specializes, which is where a subset's properties are"
            }
            (TargetProblem::OutOfReach, true) => {
                "is not a property of a classifier this property's classifier specializes, which is what it may redefine"
            }
            (TargetProblem::SameName, _) => "has this property's name, whatever the case; a subset takes another name",
            (TargetProblem::Cycle, _) => "subsets this property already, directly or through others, and subsets never run round a cycle",
            (TargetProblem::Type, _) => "has a type this property's type does not conform to; its type must be that type or one that specializes it",
            (TargetProblem::Upper, _) => "allows fewer values than this property; a subset's upper bound is not above the one it subsets",
            (TargetProblem::Multiplicity, _) => "has a multiplicity this property's lower and upper bounds do not both lie within",
            (TargetProblem::Composite, _) => "is composite and this property is not; only a composite property redefines a composite one",
            (TargetProblem::Leaf, _) => {
                "is leaf (isLeaf), so nothing may redefine it; clear leaf on it with uml.attribute.set or uml.association.set-end first"
            }
        }
    }

    pub fn rule(self) -> TargetRule {
        match self {
            TargetProblem::NotAProperty => TargetRule::NotAProperty,
            TargetProblem::Itself => TargetRule::Itself,
            TargetProblem::Unnamed => TargetRule::Unnamed,
            TargetProblem::OutOfReach => TargetRule::OutOfReach,
            TargetProblem::SameName => TargetRule::SameName,
            TargetProblem::Cycle => TargetRule::Cycle,
            TargetProblem::Type => TargetRule::Type,
            TargetProblem::Upper => TargetRule::Upper,
            TargetProblem::Multiplicity => TargetRule::Multiplicity,
            TargetProblem::Composite => TargetRule::Composite,
            TargetProblem::Leaf => TargetRule::Leaf,
        }
    }
}

fn target_refusal(store: &Store, shape: &Shape, t: Obj, problem: TargetProblem, redefining: bool) -> CommandError {
    let (key, verb, may) = if redefining {
        ("redefines", "redefine", redefines_candidates(store, shape))
    } else {
        ("subsets", "subset", subsets_candidates(store, shape))
    };
    let (id, name) = (uuid_of(store, t).unwrap_or_default(), name_of(store, t));
    let said = format!("{id} ({name}) {}; it may {verb}: {}", problem.why(redefining), listed(store, &may));
    refuse(key, said).because(Reason::TargetBreaks { name: name.into(), rule: problem.rule(), redefining })
}

fn basic_problem(store: &Store, shape: &Shape, t: Obj) -> Option<TargetProblem> {
    if store.class_of(t).ok() != Some(PROPERTY) || !store.is_alive(t) {
        return Some(TargetProblem::NotAProperty);
    }
    if shape.itself == Some(t) {
        return Some(TargetProblem::Itself);
    }
    name_of(store, t).trim().is_empty().then_some(TargetProblem::Unnamed)
}

fn subsets_problem_in(store: &Store, shape: &Shape, t: Obj, reach: &Reach, named: bool) -> Option<TargetProblem> {
    if let Some(p) = basic_problem(store, shape, t) {
        return Some(p);
    }
    if !reach.set.contains(&t) {
        return Some(TargetProblem::OutOfReach);
    }
    if named && archforge_mof::same_name(&name_of(store, t), shape.name.trim()) {
        return Some(TargetProblem::SameName);
    }
    if shape.itself.is_some_and(|me| subsets_reaches(store, t, me)) {
        return Some(TargetProblem::Cycle);
    }
    if !shape.conforms(store, t) {
        return Some(TargetProblem::Type);
    }
    let (_, upper) = bounds(store, t);
    let above = match (shape.upper, upper) {
        (_, None) => false,
        (None, Some(_)) => true,
        (Some(mine), Some(theirs)) => mine > theirs,
    };
    above.then_some(TargetProblem::Upper)
}

fn subsets_reaches(store: &Store, from: Obj, to: Obj) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    let mut stack = subsets(store, from);
    while let Some(p) = stack.pop() {
        if p == to {
            return true;
        }
        if seen.insert(p) {
            stack.extend(subsets(store, p));
        }
    }
    false
}

fn redefines_problem_in(store: &Store, shape: &Shape, t: Obj, reach: &Reach) -> Option<TargetProblem> {
    if let Some(p) = basic_problem(store, shape, t) {
        return Some(p);
    }
    if !reach.set.contains(&t) {
        return Some(TargetProblem::OutOfReach);
    }
    if !shape.conforms(store, t) {
        return Some(TargetProblem::Type);
    }
    let (lower, upper) = bounds(store, t);
    let upper_within = match (shape.upper, upper) {
        (_, None) => true,
        (None, Some(_)) => false,
        (Some(mine), Some(theirs)) => mine <= theirs,
    };
    if shape.lower < lower || !upper_within {
        return Some(TargetProblem::Multiplicity);
    }
    if is_composite(store, t) && !shape.composite {
        return Some(TargetProblem::Composite);
    }
    crate::relations::is_leaf(store, t).then_some(TargetProblem::Leaf)
}

pub fn subsets_problem(store: &Store, shape: &Shape, t: Obj) -> Option<TargetProblem> {
    subsets_problem_in(store, shape, t, &Reach::of(store, &shape.subset_owners(store)), true)
}

pub fn redefines_problem(store: &Store, shape: &Shape, t: Obj) -> Option<TargetProblem> {
    redefines_problem_in(store, shape, t, &Reach::of(store, &shape.redefine_owners(store)))
}

pub fn subsets_candidates(store: &Store, shape: &Shape) -> Vec<Obj> {
    subsets_candidates_named(store, shape, true)
}

pub fn subsets_candidates_named(store: &Store, shape: &Shape, named: bool) -> Vec<Obj> {
    let reach = Reach::of(store, &shape.subset_owners(store));
    reach.order.iter().copied().filter(|t| subsets_problem_in(store, shape, *t, &reach, named).is_none()).collect()
}

pub fn redefines_candidates(store: &Store, shape: &Shape) -> Vec<Obj> {
    let reach = Reach::of(store, &shape.redefine_owners(store));
    reach.order.iter().copied().filter(|t| redefines_problem_in(store, shape, *t, &reach).is_none()).collect()
}

pub fn redefines_leaf(store: &Store, shape: &Shape) -> Vec<Obj> {
    let reach = Reach::of(store, &shape.redefine_owners(store));
    reach.order.iter().copied().filter(|t| redefines_problem_in(store, shape, *t, &reach) == Some(TargetProblem::Leaf)).collect()
}

fn listed(store: &Store, targets: &[Obj]) -> String {
    if targets.is_empty() {
        return "none".into();
    }
    let shown: Vec<String> = targets
        .iter()
        .take(LISTED)
        .map(|t| match context_of(store, *t).first() {
            Some(c) => format!("{} ({})", name_of(store, *t), name_of(store, *c)),
            None => name_of(store, *t),
        })
        .collect();
    let more = targets.len().saturating_sub(LISTED);
    if more > 0 { format!("{} and {more} more", shown.join(", ")) } else { shown.join(", ") }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Modifiers {
    pub default: Option<values::Value>,
    pub derived: bool,
    pub read_only: bool,
    pub ordered: bool,
    pub unique: bool,
    pub leaf: bool,
    pub subsets: Vec<Obj>,
    pub redefines: Vec<Obj>,
}

fn targets(store: &Store, items: &[Json], key: &str) -> Result<Vec<Obj>, CommandError> {
    let kind = if key == "redefines" { "redefined property" } else { "subsetted property" };
    if items.len() > MAX_TARGETS {
        let most = Reason::TooMany { kind, max: MAX_TARGETS };
        return Err(refuse(key, format!("{} ids; a property names at most {MAX_TARGETS} here", items.len())).because(most));
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if let Some(extra) = item.as_object().and_then(|o| o.keys().find(|k| *k != "id" && *k != "name")) {
            let said = format!("{} is not a key of a property here; an object holds id and name", short(extra));
            return Err(refuse(key, said).because(Reason::NotAnItemKey { key: short(extra) }));
        }
        let Some(id) = item.as_str().or_else(|| item.get("id").and_then(Json::as_str)) else {
            let item = short(&item.to_string());
            let said = format!("{item} is not a property's id; the list holds ids as text, or objects with an id as the reads give them");
            return Err(refuse(key, said).because(Reason::IdsExpected { kind }));
        };
        if id.is_empty() {
            let said = "an item gives no id; the list holds ids of attributes or association ends";
            return Err(refuse(key, said).because(Reason::IdEmpty { kind }));
        }
        let Some(o) = Uuid::parse(id).and_then(|u| store.by_uuid(u)).filter(|o| store.is_alive(*o)) else {
            let said = format!("there is no element {}; the list holds ids of attributes or association ends", short(id));
            return Err(refuse(key, said).because(Reason::NoElement { id: short(id) }));
        };
        if out.contains(&o) {
            let twice = Reason::NamedTwice { kind, name: short(id) };
            return Err(refuse(key, format!("{id} is named twice; name each property once")).because(twice));
        }
        out.push(o);
    }
    Ok(out)
}

pub fn read(store: &Store, p: &Params, shape: &Shape, current: Option<Obj>) -> Result<Modifiers, CommandError> {
    let stored = current.map(|c| default_text(store, c)).unwrap_or_default();
    let type_changed = current.is_some_and(|c| one(store, c, typed_element::TYPE) != shape.ty);
    let form = ValueForm::of(store, shape.ty);
    let type_refusal = |typed: &str| {
        let (value, named) = (short(typed.trim()), shape.ty.map(|t| name_of(store, t)));
        let ty = named.as_deref().unwrap_or("no type");
        let accepted = form.accepted(store);
        let said = format!("the default value {value:?} does not fit {ty}: {accepted}; change or clear the default before changing the type");
        refuse("type", said).because(Reason::DefaultUnfit { value: value.into(), ty: named.map(Into::into) })
    };
    let default = match (p.str("default"), current) {
        (None, Some(c)) if !type_changed => stored_default(store, c),
        (None, Some(c)) => {
            one(store, c, property::DEFAULT_VALUE).map_or(Ok(None), |v| values::reread(store, form, v)).map_err(|_| type_refusal(&stored))?
        }
        (None, None) => None,
        (Some(typed), _) => match values::parse(store, form, typed) {
            Ok(None) => current.and_then(|c| stored_default(store, c)).filter(|d| *d == values::Value::Null),
            Ok(d) => d,
            Err(_) if type_changed && !stored.is_empty() && typed.trim() == stored.trim() => return Err(type_refusal(typed)),
            Err(e) => return Err(e.refusal(store)),
        },
    };
    let list_of = |key: &str, kept: Vec<Obj>| -> Result<(Vec<Obj>, Vec<Obj>), CommandError> {
        match p.get(key).and_then(Json::as_array) {
            Some(items) => Ok((targets(store, items, key)?, kept)),
            None => Ok((kept.clone(), kept)),
        }
    };
    let was = current.map(|c| Shape::of(store, c));
    let (subsets_wanted, subsets_had) = list_of("subsets", current.map(|c| subsets(store, c)).unwrap_or_default())?;
    for t in &subsets_wanted {
        let stale = subsets_had.contains(t) && was.as_ref().is_some_and(|w| subsets_problem(store, w, *t).is_some());
        if let Some(problem) = subsets_problem(store, shape, *t).filter(|_| !stale) {
            return Err(target_refusal(store, shape, *t, problem, false));
        }
    }
    let (redefines_wanted, redefines_had) = list_of("redefines", current.map(|c| redefines(store, c)).unwrap_or_default())?;
    for t in &redefines_wanted {
        let stale = redefines_had.contains(t) && was.as_ref().is_some_and(|w| redefines_problem(store, w, *t).is_some());
        if let Some(problem) = redefines_problem(store, shape, *t).filter(|_| !stale) {
            return Err(target_refusal(store, shape, *t, problem, true));
        }
    }
    let was_leaf = current.is_some_and(|c| crate::relations::is_leaf(store, c));
    let leaf = p.bool("leaf").unwrap_or(was_leaf);
    if leaf
        && !was_leaf
        && let Some(refused) = current.and_then(|c| crate::relations::leaf_problem(store, c))
    {
        return Err(refused);
    }
    let (derived, read_only, ordered, unique) = current.map(|c| flags(store, c)).unwrap_or((false, false, false, true));
    Ok(Modifiers {
        default,
        derived: p.bool("derived").unwrap_or(derived),
        read_only: p.bool("read_only").unwrap_or(read_only),
        ordered: p.bool("ordered").unwrap_or(ordered),
        unique: p.bool("unique").unwrap_or(unique),
        leaf,
        subsets: subsets_wanted,
        redefines: redefines_wanted,
    })
}

fn stored_default(store: &Store, p: Obj) -> Option<values::Value> {
    values::stored(store, one(store, p, property::DEFAULT_VALUE)?)
}

fn set_list(store: &mut Store, p: Obj, prop: archforge_mof::PropId, want: &[Obj]) -> Result<(), CommandError> {
    if list(store, p, prop) == want {
        return Ok(());
    }
    for old in store.list(p, prop).map_err(fail)? {
        store.remove_value(p, prop, &old).map_err(fail)?;
    }
    for t in want {
        store.push(p, prop, Value::Ref(*t)).map_err(fail)?;
    }
    Ok(())
}

pub fn apply(store: &mut Store, p: Obj, m: &Modifiers) -> Result<(), CommandError> {
    if stored_default(store, p) != m.default {
        set_default(store, p, m.default.as_ref())?;
    }
    store.set(p, property::IS_DERIVED, Value::Bool(m.derived)).map_err(fail)?;
    store.set(p, structural_feature::IS_READ_ONLY, Value::Bool(m.read_only)).map_err(fail)?;
    store.set(p, multiplicity_element::IS_ORDERED, Value::Bool(m.ordered)).map_err(fail)?;
    store.set(p, multiplicity_element::IS_UNIQUE, Value::Bool(m.unique)).map_err(fail)?;
    if m.leaf != crate::relations::is_leaf(store, p) {
        store.set(p, crate::redefinable_element::IS_LEAF, Value::Bool(m.leaf)).map_err(fail)?;
    }
    set_list(store, p, property::SUBSETTED_PROPERTY, &m.subsets)?;
    set_list(store, p, property::REDEFINED_PROPERTY, &m.redefines)
}

pub fn drop_stale(store: &mut Store, end: Obj) -> Result<Vec<(&'static str, Obj)>, CommandError> {
    let shape = Shape::of(store, end);
    let subset_reach = Reach::of(store, &shape.subset_owners(store));
    let redefine_reach = Reach::of(store, &shape.redefine_owners(store));
    let had_subsets = subsets(store, end);
    let had_redefines = redefines(store, end);
    let mut dropped = Vec::new();
    let keep_subsets: Vec<Obj> = had_subsets
        .iter()
        .copied()
        .filter(|t| {
            let ok = subsets_problem_in(store, &shape, *t, &subset_reach, true).is_none();
            if !ok {
                dropped.push(("subsets", *t));
            }
            ok
        })
        .collect();
    let keep_redefines: Vec<Obj> = had_redefines
        .iter()
        .copied()
        .filter(|t| {
            let ok = redefines_problem_in(store, &shape, *t, &redefine_reach).is_none();
            if !ok {
                dropped.push(("redefines", *t));
            }
            ok
        })
        .collect();
    set_list(store, end, property::SUBSETTED_PROPERTY, &keep_subsets)?;
    set_list(store, end, property::REDEFINED_PROPERTY, &keep_redefines)?;
    Ok(dropped)
}

pub fn json(store: &Store, p: Obj) -> Json {
    let (derived, read_only, ordered, unique) = flags(store, p);
    let named = |ts: Vec<Obj>| -> Vec<Json> {
        ts.into_iter().map(|t| json!({ "id": uuid_of(store, t).unwrap_or_default(), "name": name_of(store, t) })).collect()
    };
    let default = default_text(store, p);
    json!({
        "default": if default.is_empty() { Json::Null } else { json!(default) },
        "derived": derived,
        "read_only": read_only,
        "ordered": ordered,
        "unique": unique,
        "leaf": crate::relations::is_leaf(store, p),
        "subsets": named(subsets(store, p)),
        "redefines": named(redefines(store, p)),
    })
}

pub fn merge_into(store: &Store, p: Obj, out: &mut Json) {
    if let (Some(fields), Json::Object(m)) = (out.as_object_mut(), json(store, p)) {
        fields.extend(m);
    }
}
