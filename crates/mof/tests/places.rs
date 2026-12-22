//! What a command does to the order of lists as two branches may change it: ranks, marks, and that
//! undo and redo bring back exactly what was there.
#![allow(clippy::unwrap_used, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use archforge_engine::{CommandError, Ctx, Document, Options, Params, Registry, Session, View, always, cmd};
use archforge_mof::places::{Inside, ListRule, ListRules, Mark, Rank, before};
use archforge_mof::toy::{self, *};
use archforge_mof::{ClassId, Delta, Invalid, Marked, Obj, PropId, Store, Value, meta::Property};
use serde_json::{Value as Json, json};

const ADDITIONS: [PropId; 4] = [PACKAGE_PACKAGED_ELEMENT, CLASS_OWNED_ATTRIBUTE, CLASS_OWNED_OPERATION, CLASS_GENERALIZATION];
const NO_ORDER: [PropId; 2] = [ELEMENT_OWNED_COMMENT, CLASS_FEATURE];
const WHOLE: [PropId; 5] =
    [OPERATION_OWNED_PARAMETER, ENUMERATION_OWNED_LITERAL, ASSOCIATION_OWNED_END, ASSOCIATION_MEMBER_END, COMMENT_ANNOTATED_ELEMENT];
const HOLDERS: [ClassId; 2] = [PACKAGE, CLASS];

/// The toy's rules: a class a package or nothing holds counts as inside what has it as its type.
fn rules() -> ListRules {
    let of = |lists: &[PropId], rule| lists.iter().map(move |list| (*list, rule)).collect::<Vec<_>>();
    let leaves = [
        COMMENT,
        PROPERTY,
        OPERATION,
        PARAMETER,
        GENERALIZATION,
        ASSOCIATION,
        LITERAL_INTEGER,
        LITERAL_UNLIMITED_NATURAL,
        PRIMITIVE_TYPE,
        ENUMERATION,
        ENUMERATION_LITERAL,
    ];
    ListRules::new(
        [of(&ADDITIONS, ListRule::Additions), of(&NO_ORDER, ListRule::NoOrder), of(&WHOLE, ListRule::Whole)].concat(),
        leaves,
        [Inside { by: TYPED_ELEMENT_TYPE, held_in: PACKAGE_PACKAGED_ELEMENT }],
    )
}

fn store() -> Store {
    toy::store().unwrap().with_rules(Arc::new(rules()))
}

/// Runs `f` as one command; none when it changed nothing.
fn command(st: &mut Store, f: impl FnOnce(&mut Store)) -> Option<Delta> {
    st.begin();
    f(st);
    st.end()
}

fn made(st: &mut Store, owner: Obj, list: PropId, class: ClassId, at: usize) -> Obj {
    let obj = st.create(class).unwrap();
    st.insert(owner, list, at as u32, Value::Ref(obj)).unwrap();
    obj
}

fn listed(st: &Store, owner: Obj, list: PropId) -> Vec<Obj> {
    st.list(owner, list).unwrap().iter().filter_map(Value::as_ref).collect()
}

fn mark(st: &Store, owner: Obj, list: PropId) -> Option<Mark> {
    st.mark(Marked::List(owner, list))
}

/// All a store keeps, gone objects' ranks included.
#[derive(Debug, PartialEq, Clone)]
struct State {
    objects: BTreeMap<Obj, BTreeMap<PropId, Vec<Value>>>,
    held: BTreeMap<Obj, Option<(Obj, PropId)>>,
    ranks: BTreeMap<Obj, Rank>,
    marks: BTreeMap<Marked, Mark>,
}

fn many(st: &Store, prop: PropId) -> bool {
    st.universe().prop(prop).is_some_and(Property::is_many)
}

fn state(st: &Store) -> State {
    let mut out = State { objects: BTreeMap::new(), held: BTreeMap::new(), ranks: BTreeMap::new(), marks: BTreeMap::new() };
    out.marks.extend(st.mark(Marked::Tree).map(|mark| (Marked::Tree, mark)));
    for o in st.alive() {
        let stored = &st.universe().info(st.class_of(o).unwrap()).unwrap().stored;
        let values = |p| if many(st, p) { st.list(o, p).unwrap() } else { vec![st.get(o, p).unwrap()] };
        out.objects.insert(o, stored.iter().map(|p| (*p, values(*p))).collect());
        out.held.insert(o, st.container(o).unwrap());
        out.ranks.extend(st.rank(o).map(|rank| (o, rank.clone())));
        out.marks.extend(stored.iter().filter_map(|p| Some((Marked::List(o, *p), mark(st, o, *p)?))));
    }
    out
}

/// Everything in `values`, held at any depth or counting as held.
fn inside(st: &Store, state: &State, prop: PropId, values: &[Value], seen: &mut HashSet<Obj>, out: &mut Vec<String>) {
    for value in values {
        out.push(format!("{prop:?} {value}"));
        let Some(part) = value.as_ref() else { continue };
        let counts = prop == TYPED_ELEMENT_TYPE && state.held[&part].is_none_or(|(_, list)| list == PACKAGE_PACKAGED_ELEMENT);
        if (st.universe().prop(prop).unwrap().is_composite || counts) && seen.insert(part) {
            for (prop, values) in &state.objects[&part] {
                inside(st, state, *prop, values, seen, out);
            }
        }
    }
}

/// Checks what the command that led from `was` to `now` did to ranks and marks, worked out again
/// from the two states alone.
fn check(st: &Store, was: &State, now: &State) {
    for (o, held) in &now.held {
        let Some((owner, list)) = held.filter(|(_, list)| many(st, *list)) else {
            assert_eq!(now.ranks.get(o), None, "{o} is in no list");
            continue;
        };
        let rank = &now.ranks[o];
        assert_eq!(*rank == Rank::none(), NO_ORDER.contains(&list), "{o} of {owner}: {rank:?}");
    }
    let mut moved_holder = false;
    for (o, held) in &now.held {
        if let (Some(Some((from, _))), Some((to, _))) = (was.held.get(o), held) {
            moved_holder |= from != to && HOLDERS.contains(&st.class_of(*o).unwrap());
        }
    }
    assert_eq!(was.marks.get(&Marked::Tree) != now.marks.get(&Marked::Tree), moved_holder, "the tree");
    for (o, lists) in &now.objects {
        for (list, values) in lists.iter().filter(|(p, _)| many(st, **p)) {
            let earlier = was.objects.get(o).and_then(|l| l.get(list)).cloned().unwrap_or_default();
            let name = st.universe().prop_name(*list);
            let parts: Vec<Obj> = values.iter().filter_map(Value::as_ref).collect();
            if st.universe().prop(*list).unwrap().is_composite && !NO_ORDER.contains(list) {
                let key = |o: &Obj| (now.ranks[o].clone(), st.uuid(*o).unwrap());
                for pair in parts.windows(2) {
                    let (a, b) = (key(&pair[0]), key(&pair[1]));
                    assert_eq!(before((&a.0, a.1), (&b.0, b.1)), Ordering::Less, "{name} of {o}: {values:?}");
                }
            }
            let expected = if NO_ORDER.contains(list) {
                false
            } else if ADDITIONS.contains(list) {
                let old: Vec<Obj> = earlier.iter().filter_map(Value::as_ref).filter(|p| parts.contains(p)).collect();
                let stayed: Vec<Obj> = parts.iter().copied().filter(|p| old.contains(p)).collect();
                let joined = parts.iter().any(|p| !old.contains(p) && was.held.get(p).is_some_and(Option::is_some));
                joined || old != stayed
            } else {
                let all = |state: &State, values: &[Value]| {
                    let mut out = Vec::new();
                    inside(st, state, *list, values, &mut HashSet::new(), &mut out);
                    out
                };
                all(was, &earlier) != all(now, values)
            };
            let at = Marked::List(*o, *list);
            assert_eq!(was.marks.get(&at) != now.marks.get(&at), expected, "{name} of {o}: {earlier:?} to {values:?}");
        }
    }
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }

    fn pick<T: Copy>(&mut self, of: &[T]) -> Option<T> {
        of.get(self.below(of.len())).copied()
    }
}

/// One edit at random; an edit the store refuses changes nothing.
fn random_edit(rng: &mut Rng, st: &mut Store) -> Result<(), Invalid> {
    let of = |st: &Store, class| -> Vec<Obj> { st.alive().filter(|o| st.class_of(*o).ok() == Some(class)).collect() };
    let one = |rng: &mut Rng, st: &Store, class| rng.pick(&of(st, class));
    let parts: [(ClassId, PropId, ClassId); 11] = [
        (PACKAGE, PACKAGE_PACKAGED_ELEMENT, PACKAGE),
        (PACKAGE, PACKAGE_PACKAGED_ELEMENT, CLASS),
        (PACKAGE, PACKAGE_PACKAGED_ELEMENT, ASSOCIATION),
        (PACKAGE, PACKAGE_PACKAGED_ELEMENT, ENUMERATION),
        (CLASS, CLASS_OWNED_ATTRIBUTE, PROPERTY),
        (CLASS, CLASS_OWNED_OPERATION, OPERATION),
        (CLASS, CLASS_GENERALIZATION, GENERALIZATION),
        (OPERATION, OPERATION_OWNED_PARAMETER, PARAMETER),
        (ENUMERATION, ENUMERATION_OWNED_LITERAL, ENUMERATION_LITERAL),
        (ASSOCIATION, ASSOCIATION_OWNED_END, PROPERTY),
        (PARAMETER, ELEMENT_OWNED_COMMENT, COMMENT),
    ];
    let (owner, list, class) = parts[rng.below(parts.len())];
    let Some(owner) = one(rng, st, owner) else { return Ok(()) };
    let length = st.list(owner, list)?.len();
    match rng.below(10) {
        0..=3 => {
            let part = st.create(class)?;
            st.insert(owner, list, rng.below(length + 1) as u32, Value::Ref(part))?;
            if class == PROPERTY && rng.below(3) == 0 {
                let bound = st.create(LITERAL_INTEGER)?;
                st.set(part, MULTIPLICITY_LOWER_VALUE, Value::Ref(bound))?;
            }
        }
        // One that is there already, from this list or another.
        4 => {
            if let Some(part) = one(rng, st, class) {
                st.insert(owner, list, rng.below(length + 1) as u32, Value::Ref(part))?;
            }
        }
        5 if length > 1 => st.move_item(owner, list, rng.below(length) as u32, rng.below(length) as u32)?,
        6 if length > 0 => {
            let part = st.list(owner, list)?[rng.below(length)].clone();
            if let Some(part) = part.as_ref() {
                st.destroy(part)?;
            }
        }
        7 => {
            let (class, prop) = [(PARAMETER, TYPED_ELEMENT_TYPE), (PROPERTY, TYPED_ELEMENT_TYPE)][rng.below(2)];
            let to = one(rng, st, CLASS).filter(|_| rng.below(4) > 0);
            if let Some(o) = one(rng, st, class) {
                st.set(o, prop, to.map_or(Value::Null, Value::Ref))?;
            }
        }
        8 => {
            let (class, prop) =
                [(LITERAL_INTEGER, LITERAL_INTEGER_VALUE), (PARAMETER, NAMED_ELEMENT_NAME), (CLASS, NAMED_ELEMENT_NAME)][rng.below(3)];
            if let Some(o) = one(rng, st, class) {
                let n = rng.below(3);
                st.set(o, prop, if class == LITERAL_INTEGER { Value::Int(n as i64) } else { Value::Str(format!("n{n}").into()) })?;
            }
        }
        _ => {
            if let (Some(a), Some(end)) = (one(rng, st, ASSOCIATION), one(rng, st, PROPERTY)) {
                st.push(a, ASSOCIATION_MEMBER_END, Value::Ref(end))?;
            }
        }
    }
    Ok(())
}

/// Whatever commands do, every entry stands where its rank says, a mark changed exactly where the
/// rules ask for it, and undo and redo bring back every rank and mark as it was.
#[test]
fn random_commands_keep_every_place_and_mark_what_they_must() {
    let mut marked = BTreeSet::new();
    for seed in 1..60u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut st = store();
        st.create(PACKAGE).unwrap();
        let mut history: Vec<(Delta, State)> = Vec::new();
        for _ in 0..60 {
            let was = state(&st);
            let (count, edits) = (st.changes(), 1 + rng.below(3));
            let Some(delta) = command(&mut st, |st| {
                for _ in 0..edits {
                    let _ = random_edit(&mut rng, st);
                }
            }) else {
                assert_eq!(state(&st), was);
                continue;
            };
            let now = state(&st);
            check(&st, &was, &now);
            marked.extend(now.marks.iter().filter(|(of, mark)| was.marks.get(of) != Some(mark)).map(|(of, _)| match of {
                Marked::Tree => None,
                Marked::List(_, list) => Some(*list),
            }));
            st.apply(&Store::invert(&delta)).unwrap();
            assert_eq!(state(&st), was, "seed {seed}");
            st.apply(&delta).unwrap();
            assert_eq!(state(&st), now, "seed {seed}");
            assert!(st.changes() > count);
            history.push((delta, was));
        }
        for (delta, was) in history.iter().rev() {
            st.apply(&Store::invert(delta)).unwrap();
            assert_eq!(state(&st), *was, "seed {seed}");
        }
    }
    let all: BTreeSet<Option<PropId>> = ADDITIONS.iter().chain(&WHOLE[..4]).map(|p| Some(*p)).chain([None]).collect();
    assert_eq!(marked, all, "every kind of list and the tree got a mark");
}

/// An addition takes a place of its own and touches nothing else; putting it in, or taking it out,
/// marks nothing. Another order, and an element from another list, do.
#[test]
fn adding_marks_nothing_and_reordering_and_joining_do() {
    let mut st = store();
    let (one, two) = (st.create(CLASS).unwrap(), st.create(CLASS).unwrap());
    let a = made(&mut st, one, CLASS_OWNED_ATTRIBUTE, PROPERTY, 0);
    let c = made(&mut st, one, CLASS_OWNED_ATTRIBUTE, PROPERTY, 1);
    let ranks = [st.rank(a).cloned(), st.rank(c).cloned()];
    let b = made(&mut st, one, CLASS_OWNED_ATTRIBUTE, PROPERTY, 1);
    assert_eq!([st.rank(a).cloned(), st.rank(c).cloned()], ranks);
    assert_eq!((listed(&st, one, CLASS_OWNED_ATTRIBUTE), mark(&st, one, CLASS_OWNED_ATTRIBUTE)), (vec![a, b, c], None));
    st.destroy(b).unwrap();
    assert_eq!(mark(&st, one, CLASS_OWNED_ATTRIBUTE), None);
    let count = st.changes();
    st.move_item(one, CLASS_OWNED_ATTRIBUTE, 0, 1).unwrap();
    assert_eq!(st.changes(), count + 1, "the move alone changed the content");
    let moved = mark(&st, one, CLASS_OWNED_ATTRIBUTE);
    assert!(moved.is_some());
    st.push(two, CLASS_OWNED_ATTRIBUTE, Value::Ref(a)).unwrap();
    assert_eq!(mark(&st, one, CLASS_OWNED_ATTRIBUTE), moved, "the list it left");
    assert!(mark(&st, two, CLASS_OWNED_ATTRIBUTE).is_some(), "the list it joined");
    assert_eq!(st.mark(Marked::Tree), None, "an attribute holds nothing that holds others");
}

/// The same single step on two copies of one model gives one mark, and two different ones give two.
#[test]
fn one_step_gives_one_mark_wherever_it_is_made() {
    let mut st = store();
    let (outer, inner) = (st.create(PACKAGE).unwrap(), st.create(PACKAGE).unwrap());
    let classes: Vec<Obj> = (0..4).map(|at| made(&mut st, outer, PACKAGE_PACKAGED_ELEMENT, CLASS, at)).collect();
    st.push(outer, PACKAGE_PACKAGED_ELEMENT, Value::Ref(inner)).unwrap();
    let operation = made(&mut st, classes[0], CLASS_OWNED_OPERATION, OPERATION, 0);
    for at in 0..3 {
        made(&mut st, operation, OPERATION_OWNED_PARAMETER, PARAMETER, at);
    }
    let steps: [&dyn Fn(&mut Store); 7] = [
        &|st| st.move_item(outer, PACKAGE_PACKAGED_ELEMENT, 0, 2).unwrap(),
        &|st| st.move_item(outer, PACKAGE_PACKAGED_ELEMENT, 0, 3).unwrap(),
        &|st| _ = st.push(inner, PACKAGE_PACKAGED_ELEMENT, Value::Ref(classes[1])).unwrap(),
        &|st| _ = st.push(inner, PACKAGE_PACKAGED_ELEMENT, Value::Ref(classes[2])).unwrap(),
        &|st| st.move_item(operation, OPERATION_OWNED_PARAMETER, 0, 1).unwrap(),
        &|st| st.move_item(operation, OPERATION_OWNED_PARAMETER, 1, 2).unwrap(),
        &|st| st.set(listed(st, operation, OPERATION_OWNED_PARAMETER)[0], NAMED_ELEMENT_NAME, Value::Str("n".into())).unwrap(),
    ];
    let was = state(&st);
    let mut seen: Vec<BTreeMap<Marked, Mark>> = Vec::new();
    for step in steps {
        let after = [(); 2].map(|()| {
            let delta = command(&mut st, step).unwrap();
            let after = state(&st);
            st.apply(&Store::invert(&delta)).unwrap();
            assert_eq!(state(&st), was);
            after
        });
        assert_eq!(after[0], after[1]);
        let new: BTreeMap<_, _> = after[0].marks.iter().filter(|(of, mark)| was.marks.get(of) != Some(mark)).map(|(of, m)| (*of, *m)).collect();
        assert!(!new.is_empty());
        for (of, mark) in &new {
            assert!(seen.iter().all(|other| other.get(of) != Some(mark)), "{of:?}");
        }
        seen.push(new);
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
struct NoView;

impl View<Store> for NoView {
    fn retain_valid(&mut self, _: &Store) {}
}

fn move_attribute(ctx: &mut Ctx<'_, Store, NoView>, p: &Params) -> Result<Json, CommandError> {
    let class = ctx.doc.alive().find(|o| ctx.doc.class_of(*o).ok() == Some(CLASS)).unwrap();
    let at = |key| u32::try_from(p.integer(key).unwrap()).unwrap();
    ctx.doc.move_item(class, CLASS_OWNED_ATTRIBUTE, at("from"), at("to")).map_err(|e| CommandError::new(e.to_string()))?;
    Ok(Json::Null)
}

/// A gesture that ends where it began is no step, and leaves no rank and no mark behind either: the
/// project would be saved with them, and another branch's change of that order refused.
#[test]
fn a_gesture_back_to_its_start_leaves_no_place_and_no_mark() {
    let mut st = store();
    let class = st.create(CLASS).unwrap();
    for at in 0..3 {
        made(&mut st, class, CLASS_OWNED_ATTRIBUTE, PROPERTY, at);
    }
    let specs = [cmd!("attribute.move", "Move", &["Edit"], None, "from: integer; from\nto: integer; to", always, move_attribute)];
    let mut session: Session<Store, NoView> = Session::new(Registry::new(specs.into()).unwrap(), st, 1, Options::default());
    let was = state(session.doc());
    session.mark_saved().unwrap();
    session.execute("attribute.move", &json!({ "from": 0, "to": 1, "coalesce": "drag" })).unwrap();
    assert!(session.is_dirty() && state(session.doc()).marks != was.marks);
    session.execute("attribute.move", &json!({ "from": 1, "to": 0, "coalesce": "drag" })).unwrap();
    assert!(!session.is_dirty() && !session.can_undo());
    assert_eq!(state(session.doc()), was);
}

/// A store without rules keeps the order of its lists and marks nothing; one with rules decides a
/// list it was given none for as a whole.
#[test]
fn a_store_without_rules_marks_nothing() {
    let mut st = toy::store().unwrap();
    let class = st.create(CLASS).unwrap();
    let parts = [0, 1].map(|at| made(&mut st, class, CLASS_OWNED_ATTRIBUTE, PROPERTY, at));
    st.move_item(class, CLASS_OWNED_ATTRIBUTE, 0, 1).unwrap();
    let key = |o| (st.rank(o).unwrap(), st.uuid(o).unwrap());
    assert_eq!(before(key(parts[1]), key(parts[0])), Ordering::Less);
    assert_eq!(state(&st).marks, BTreeMap::new());
    let rules = ListRules::new([(CLASS_OWNED_OPERATION, ListRule::Additions)], [], []);
    assert_eq!([CLASS_OWNED_OPERATION, CLASS_OWNED_ATTRIBUTE].map(|list| rules.of(list)), [ListRule::Additions, ListRule::Whole]);
}

/// Where tests run, a command that breaks what the rules take for granted fails there and then: one
/// that writes a list no rule is given for, one that gives what a single property holds another
/// holder, and one that moves what is said to be in no loop of owners into one of its own class.
#[test]
fn a_command_the_rules_do_not_cover_fails_its_test() {
    let fails = |rules: ListRules, edit: &dyn Fn(&mut Store)| {
        let mut st = toy::store().unwrap().with_rules(Arc::new(rules));
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| edit(&mut st))).unwrap_err();
        failed.downcast_ref::<String>().cloned().unwrap_or_default()
    };
    let unsaid = ListRules::new([(PACKAGE_PACKAGED_ELEMENT, ListRule::Additions)], [], []);
    let why = fails(unsaid, &|st| {
        let class = st.create(CLASS).unwrap();
        made(st, class, CLASS_OWNED_OPERATION, OPERATION, 0);
    });
    assert!(why.contains("was changed and no rule says"), "{why}");
    let why = fails(rules(), &|st| {
        let holders = [st.create(PROPERTY).unwrap(), st.create(PROPERTY).unwrap()];
        let bound = st.create(LITERAL_INTEGER).unwrap();
        for holder in holders {
            st.set(holder, MULTIPLICITY_LOWER_VALUE, Value::Ref(bound)).unwrap();
        }
    });
    assert!(why.contains("lowerValue held went to"), "{why}");
    let leaves = ListRules::new([(PACKAGE_PACKAGED_ELEMENT, ListRule::Additions)], [PACKAGE], []);
    let why = fails(leaves, &|st| {
        let tops = [st.create(PACKAGE).unwrap(), st.create(PACKAGE).unwrap()];
        let inner = made(st, tops[0], PACKAGE_PACKAGED_ELEMENT, PACKAGE, 0);
        st.push(tops[1], PACKAGE_PACKAGED_ELEMENT, Value::Ref(inner)).unwrap();
    });
    assert!(why.contains("may close a loop of owners"), "{why}");
}
