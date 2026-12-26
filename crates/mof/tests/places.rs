//! What a command does to the order of lists as two branches may change it: ranks, marks, and that
//! undo and redo bring back exactly what was there.
#![allow(clippy::unwrap_used, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use archforge_engine::{CommandError, Ctx, Document, Options, Params, Registry, Session, View, always, cmd};
use archforge_mof::digest::Digest;
use archforge_mof::places::{Inside, ListRule, ListRules, Mark, Rank, before};
use archforge_mof::toy::{self, *};
use archforge_mof::{ClassId, Delta, Invalid, Marked, Obj, Op, PropId, Store, Uuid, Value, meta::Property};
use serde_json::{Value as Json, json};

const ADDITIONS: [PropId; 4] = [PACKAGE_PACKAGED_ELEMENT, CLASS_OWNED_ATTRIBUTE, CLASS_OWNED_OPERATION, CLASS_GENERALIZATION];
const NO_ORDER: [PropId; 2] = [ELEMENT_OWNED_COMMENT, CLASS_FEATURE];
const WHOLE: [PropId; 5] =
    [OPERATION_OWNED_PARAMETER, ENUMERATION_OWNED_LITERAL, ASSOCIATION_MEMBER_END, ASSOCIATION_OWNED_END, COMMENT_ANNOTATED_ELEMENT];
/// The lists without a mark of their own, each with the one whose mark says what happened to it.
const SHARED: [(PropId, PropId); 1] = [(ASSOCIATION_OWNED_END, ASSOCIATION_MEMBER_END)];
const HOLDERS: [ClassId; 2] = [PACKAGE, CLASS];

/// The toy's rules: a class a package or nothing holds counts as inside what has it as its type, and
/// an association's two lists of ends share one mark.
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
    .sharing(SHARED)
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
    ids: BTreeMap<Obj, Uuid>,
    objects: BTreeMap<Obj, BTreeMap<PropId, Vec<Value>>>,
    held: BTreeMap<Obj, Option<(Obj, PropId)>>,
    ranks: BTreeMap<Obj, Rank>,
    marks: BTreeMap<Marked, Mark>,
}

fn many(st: &Store, prop: PropId) -> bool {
    st.universe().prop(prop).is_some_and(Property::is_many)
}

fn state(st: &Store) -> State {
    let mut out = State { ids: BTreeMap::new(), objects: BTreeMap::new(), held: BTreeMap::new(), ranks: BTreeMap::new(), marks: BTreeMap::new() };
    out.marks.extend(st.mark(Marked::Tree).map(|mark| (Marked::Tree, mark)));
    for o in st.alive() {
        let stored = &st.universe().info(st.class_of(o).unwrap()).unwrap().stored;
        out.ids.insert(o, st.uuid(o).unwrap());
        let values = |p| if many(st, p) { st.list(o, p).unwrap() } else { vec![st.get(o, p).unwrap()] };
        out.objects.insert(o, stored.iter().map(|p| (*p, values(*p))).collect());
        out.held.insert(o, st.container(o).unwrap());
        out.ranks.extend(st.rank(o).map(|rank| (o, rank.clone())));
        out.marks.extend(stored.iter().filter_map(|p| Some((Marked::List(o, *p), mark(st, o, *p)?))));
    }
    out
}

/// Everything in `values`, held at any depth or counting as held, each element by its id and the
/// entries of a list without order by theirs.
fn inside(st: &Store, state: &State, prop: PropId, values: &[Value], seen: &mut HashSet<Obj>, out: &mut Vec<String>) {
    let id = |value: &Value| value.as_ref().map(|o| state.ids[&o]);
    let mut values = values.to_vec();
    if NO_ORDER.contains(&prop) {
        values.sort_by_key(id);
    }
    for value in &values {
        out.push(format!("{prop:?} {}", id(value).map_or_else(|| value.to_string(), |id| id.to_string())));
        let Some(part) = value.as_ref() else { continue };
        let counts = prop == TYPED_ELEMENT_TYPE && state.held[&part].is_none_or(|(_, list)| list == PACKAGE_PACKAGED_ELEMENT);
        if (st.universe().prop(prop).unwrap().is_composite || counts) && seen.insert(part) {
            for (prop, values) in &state.objects[&part] {
                inside(st, state, *prop, values, seen, out);
            }
        }
    }
}

/// All that is inside the lists of `o` that have the mark of `list`, itself among them.
fn marked_with(st: &Store, state: &State, o: Obj, list: PropId) -> Vec<String> {
    let mut out = Vec::new();
    for list in [list].into_iter().chain(SHARED.iter().filter(|(_, with)| *with == list).map(|(shares, _)| *shares)) {
        let values = state.objects.get(&o).and_then(|lists| lists.get(&list)).cloned().unwrap_or_default();
        inside(st, state, list, &values, &mut HashSet::new(), &mut out);
    }
    out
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
            if st.universe().prop(*list).unwrap().is_composite && WHOLE.contains(list) {
                let ranks: Vec<Rank> = parts.iter().map(|p| now.ranks[p].clone()).collect();
                assert_eq!(ranks, (0..parts.len()).map(Rank::at).collect::<Vec<_>>(), "{name} of {o}: {values:?}");
            }
            let expected = if NO_ORDER.contains(list) || SHARED.iter().any(|(shares, _)| shares == list) {
                false
            } else if ADDITIONS.contains(list) {
                let old: Vec<Obj> = earlier.iter().filter_map(Value::as_ref).filter(|p| parts.contains(p)).collect();
                let stayed: Vec<Obj> = parts.iter().copied().filter(|p| old.contains(p)).collect();
                let joined = parts.iter().any(|p| !old.contains(p) && was.held.get(p).is_some_and(Option::is_some));
                joined || old != stayed
            } else {
                marked_with(st, was, *o, *list) != marked_with(st, now, *o, *list)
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
    let kind = rng.below(10);
    edit_of(kind, rng, st)
}

/// The kinds of edit that make nothing and remove nothing.
const IN_PLACE: [usize; 4] = [4, 5, 7, 8];

/// One edit of a kind at random.
fn edit_of(kind: usize, rng: &mut Rng, st: &mut Store) -> Result<(), Invalid> {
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
    match kind {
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

/// The list `list` of `owner` put in another order by up to four moves, and three times in four back in
/// its own by others, from its first place on or from its last: each move a command, all of them one
/// gesture, which a session keeps as one step.
fn there_and_back(rng: &mut Rng, st: &mut Store, owner: Obj, list: PropId, met: &mut Met) {
    let order = st.list(owner, list).unwrap();
    let mut moves: Vec<Option<usize>> = vec![None; 1 + rng.below(4)];
    if rng.below(4) > 0 {
        let places = (0..order.len()).map(Some);
        if rng.below(2) == 0 { moves.extend(places) } else { moves.extend(places.rev()) }
    }
    let start = state(st);
    let mut gesture: Option<Delta> = None;
    for back in moves {
        let now = st.list(owner, list).unwrap();
        let (from, to) = match back {
            Some(place) => (now.iter().position(|v| *v == order[place]).unwrap(), place),
            None => (rng.below(now.len()), rng.below(now.len())),
        };
        let Some(delta) = command(st, |st| st.move_item(owner, list, from as u32, to as u32).unwrap()) else {
            assert_eq!(from, to, "a move that counts as none");
            continue;
        };
        let whole = gesture.map_or(delta.clone(), |first| Store::compose(first, delta));
        met.counted(&whole, &start, &state(st));
        // A session takes back a gesture that ends where it began, for the places and marks it left.
        gesture = if <Store as Document>::is_empty(&whole) {
            st.apply(&Store::invert(&whole)).unwrap();
            assert_eq!(state(st), start, "a gesture back to its start");
            None
        } else {
            Some(whole)
        };
    }
    if let Some(gesture) = gesture {
        let after = state(st);
        check(st, &start, &after);
        st.apply(&Store::invert(&gesture)).unwrap();
        assert_eq!(state(st), start, "a gesture undone");
        st.apply(&gesture).unwrap();
        assert_eq!(state(st), after, "a gesture undone and redone");
    }
}

/// What runs of commands met: the kinds of list that got a mark, none for the tree, and how many edits
/// changed the model and how many left it as it was; of these, how many count as a change all the same.
#[derive(Default)]
struct Met {
    marked: BTreeSet<Option<PropId>>,
    changed: usize,
    unchanged: usize,
    counted_all_the_same: usize,
}

impl Met {
    /// Checks that the edit `delta`, which led from `was` to `now`, counts as one that changed nothing
    /// only when the model is as before, and always then where it sets values and moves entries within
    /// their lists. Otherwise a project with changes would be shown as saved, or a saved one as changed.
    /// An edit that makes an element and removes it, or takes one out of a list and puts it back, may
    /// count as a change: undo then has a step that does nothing, and nobody loses anything.
    fn counted(&mut self, delta: &Delta, was: &State, now: &State) {
        let same = (&was.ids, &was.objects, &was.held) == (&now.ids, &now.objects, &now.held);
        let none = <Store as Document>::is_empty(delta);
        let in_place = delta.0.iter().all(|op| matches!(op, Op::Set { .. } | Op::Move { .. } | Op::Placed(_)));
        assert!(none == same || same && !in_place, "the model is as before: {same}, counts as no change: {none}: {delta:?}");
        *if same { &mut self.unchanged } else { &mut self.changed } += 1;
        self.counted_all_the_same += usize::from(same && !none);
    }
}

/// Says the seed of a run that fails, whichever check it fails.
struct Seed(u64);

impl Drop for Seed {
    fn drop(&mut self) {
        if std::thread::panicking() {
            println!("again with LONG_SEED={} LONG_ROUNDS=1", self.0);
        }
    }
}

/// The lists filled for a run with long ones: whose they are, and an entry of each.
const FILLED: [(ClassId, PropId, ClassId); 6] = [
    (PACKAGE, PACKAGE_PACKAGED_ELEMENT, PRIMITIVE_TYPE),
    (CLASS, CLASS_OWNED_ATTRIBUTE, PROPERTY),
    (CLASS, CLASS_OWNED_OPERATION, OPERATION),
    (OPERATION, OPERATION_OWNED_PARAMETER, PARAMETER),
    (ENUMERATION, ENUMERATION_OWNED_LITERAL, ENUMERATION_LITERAL),
    (ASSOCIATION, ASSOCIATION_OWNED_END, PROPERTY),
];

/// Runs 60 commands at random, of one to three edits each, on a package alone, whose lists stay short,
/// or, with `long`, on some lists of up to 20 entries, which are also put in another order and back.
/// Whatever they do, every entry stands where its rank says, which in a list decided as a whole is its
/// position, a mark changed exactly where the rules ask for it, an edit counts as one that changed
/// nothing only when the model is as before ([`Met::counted`]), and undo and redo bring back every rank
/// and mark as it was.
fn commands_at_random(seed: u64, long: bool, met: &mut Met) {
    let _said = Seed(seed);
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut st = store();
    st.create(PACKAGE).unwrap();
    let mut filled = Vec::new();
    for (owner, list, entry) in FILLED {
        if long && rng.below(2) == 0 {
            let owner = st.create(owner).unwrap();
            for at in 0..2 + rng.below(19) {
                made(&mut st, owner, list, entry, at);
            }
            filled.push((owner, list));
        }
    }
    let mut history: Vec<(Delta, State)> = Vec::new();
    let mut was = state(&st);
    for _ in 0..60 {
        if let Some((owner, list)) = rng.pick(&filled).filter(|_| rng.below(4) == 0)
            && st.list(owner, list).is_ok_and(|entries| entries.len() > 1)
        {
            there_and_back(&mut rng, &mut st, owner, list, met);
            was = state(&st);
            history.clear();
        }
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
        met.counted(&delta, &was, &now);
        met.marked.extend(now.marks.iter().filter(|(of, mark)| was.marks.get(of) != Some(mark)).map(|(of, _)| match of {
            Marked::Tree => None,
            Marked::List(_, list) => Some(*list),
        }));
        st.apply(&Store::invert(&delta)).unwrap();
        assert_eq!(state(&st), was);
        st.apply(&delta).unwrap();
        assert_eq!(state(&st), now);
        assert!(st.changes() > count);
        history.push((delta, std::mem::replace(&mut was, now)));
    }
    for (delta, was) in history.iter().rev() {
        st.apply(&Store::invert(delta)).unwrap();
        assert_eq!(state(&st), *was);
    }
}

/// Runs `rounds` rounds of [`commands_at_random`] from the seed `first` on, each with short lists and with
/// long ones, and gives what they met.
fn rounds_of_commands(first: u64, rounds: u64) -> Met {
    let mut met = Met::default();
    for seed in first..first + rounds {
        for long in [false, true] {
            commands_at_random(seed, long, &mut met);
        }
    }
    met
}

#[test]
fn random_commands_keep_every_place_and_mark_what_they_must() {
    let met = rounds_of_commands(1, 59);
    let all: BTreeSet<Option<PropId>> = ADDITIONS.iter().chain(&WHOLE[..3]).map(|p| Some(*p)).chain([None]).collect();
    assert_eq!(met.marked, all, "every kind of list and the tree got a mark");
    let Met { changed, unchanged, counted_all_the_same: counted, .. } = met;
    assert!(changed > 100 && unchanged - counted > 100, "{changed} changed the model, {unchanged} did not and {counted} of these count");
}

/// The rounds of [`random_commands_keep_every_place_and_mark_what_they_must`], many more of them and
/// others every night.
#[test]
#[ignore = "a long run"]
fn long_run_commands_keep_every_place() {
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let (first, rounds) = (given("LONG_SEED").unwrap_or(1064), given("LONG_ROUNDS").unwrap_or(10_000));
    let met = rounds_of_commands(first, rounds);
    let Met { changed, unchanged, counted_all_the_same: counted, .. } = met;
    println!("{rounds} rounds from {first}: {changed} edits changed the model, {unchanged} did not and {counted} of these count as a change");
}

/// One mark says one content. Two branches that change different things and then take the same steps
/// have one mark for a list decided as a whole only where all that is inside it is the same, whatever
/// an entry went through before it came there: a merge would else mix the two.
#[test]
fn two_branches_with_one_mark_have_one_content() {
    let (mut same, mut different) = (0, 0);
    for seed in 1..200u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut st = store();
        st.create(PACKAGE).unwrap();
        for _ in 0..60 {
            command(&mut st, |st| _ = random_edit(&mut rng, st));
        }
        let was = state(&st);
        let together = rng.0;
        let [one, other] = [1, 2].map(|side| {
            let mut own = Rng(rng.0.wrapping_mul(side * 2 + 1) | 1);
            let mut deltas = Vec::new();
            for _ in 0..1 + own.below(3) {
                let kind = IN_PLACE[own.below(IN_PLACE.len())];
                deltas.extend(command(&mut st, |st| _ = edit_of(kind, &mut own, st)));
            }
            // From here on both take the same steps, on the same elements while both have them.
            let mut rng = Rng(together);
            for _ in 0..12 {
                deltas.extend(command(&mut st, |st| _ = random_edit(&mut rng, st)));
            }
            let now = state(&st);
            let said: BTreeMap<(Obj, PropId), (Option<Mark>, Vec<String>)> = now
                .objects
                .keys()
                .flat_map(|o| WHOLE.map(|list| (*o, list)))
                .filter(|(o, list)| now.objects[o].contains_key(list) && SHARED.iter().all(|(shares, _)| shares != list))
                .map(|(o, list)| ((o, list), (now.marks.get(&Marked::List(o, list)).copied(), marked_with(&st, &now, o, list))))
                .collect();
            for delta in deltas.iter().rev() {
                st.apply(&Store::invert(delta)).unwrap();
            }
            assert_eq!(state(&st), was);
            said
        });
        for (list, (mark, content)) in &one {
            let Some((theirs, their_content)) = other.get(list) else { continue };
            assert!(mark != theirs || content == their_content, "seed {seed}, {list:?}: {content:?} and {their_content:?}");
            let changed = was.marks.get(&Marked::List(list.0, list.1)).copied() != *mark;
            same += usize::from(mark == theirs && changed);
            different += usize::from(mark != theirs);
        }
    }
    assert!(same > 100 && different > 100, "{same} changed alike and {different} changed differently");
}

/// What an entry brings along is in the mark of the list it comes to: two branches that each change
/// another of two parameters and then both move the two to one operation, whose own marks went with
/// the operations they came from, have two marks for it. So has a value two elements in a list name,
/// and what two entries hold in lists of their own.
#[test]
fn what_an_entry_brings_along_is_in_the_mark() {
    let mut st = store();
    let class = st.create(CLASS).unwrap();
    let operations: Vec<Obj> = (0..3).map(|at| made(&mut st, class, CLASS_OWNED_OPERATION, OPERATION, at)).collect();
    let parameters = [0, 1].map(|n| made(&mut st, operations[n], OPERATION_OWNED_PARAMETER, PARAMETER, 0));
    let comments = parameters.map(|p| made(&mut st, p, ELEMENT_OWNED_COMMENT, COMMENT, 0));
    let types = [st.create(CLASS).unwrap(), st.create(CLASS).unwrap()];
    let to = operations[2];
    let changes: [&dyn Fn(&mut Store, usize); 3] = [
        &|st, n| st.set(parameters[n], NAMED_ELEMENT_NAME, Value::str("new")).unwrap(),
        &|st, n| st.set(comments[n], COMMENT_BODY, Value::str("new")).unwrap(),
        &|st, n| st.set(types[n], NAMED_ELEMENT_NAME, Value::str("new")).unwrap(),
    ];
    for (what, change) in changes.iter().enumerate() {
        let marks = [Some(0), Some(1), None, None].map(|n| {
            let mut deltas = Vec::new();
            deltas.extend(n.and_then(|n| command(&mut st, |st| change(st, n))));
            for (n, parameter) in parameters.into_iter().enumerate() {
                deltas.extend(command(&mut st, |st| {
                    st.set(parameter, TYPED_ELEMENT_TYPE, Value::Ref(types[n])).unwrap();
                    st.push(to, OPERATION_OWNED_PARAMETER, Value::Ref(parameter)).unwrap();
                }));
            }
            deltas.extend(command(&mut st, |st| operations[..2].iter().for_each(|o| _ = st.destroy(*o).unwrap())));
            let mark = mark(&st, to, OPERATION_OWNED_PARAMETER).unwrap();
            deltas.iter().rev().for_each(|delta| st.apply(&Store::invert(delta)).unwrap());
            mark
        });
        assert_eq!(marks[2], marks[3], "the same steps alone");
        assert_eq!(marks[..3].iter().map(|m| format!("{m:?}")).collect::<BTreeSet<_>>().len(), 3, "change {what}");
    }
}

/// Lists that are one thing only together have one mark: a change of one of an association's lists
/// of ends, or of what is inside them, marks the member ends, so two branches that each change
/// another meet. A list without order inside an entry is the same in whatever order it is kept.
#[test]
fn lists_that_share_a_mark_are_marked_as_one() {
    let mut st = store();
    let association = st.create(ASSOCIATION).unwrap();
    let ends = [0, 1].map(|at| made(&mut st, association, ASSOCIATION_OWNED_END, PROPERTY, at));
    let first = mark(&st, association, ASSOCIATION_MEMBER_END);
    assert!(first.is_some());
    let steps: [&dyn Fn(&mut Store); 3] = [
        &|st| st.set(ends[0], NAMED_ELEMENT_NAME, Value::str("whole")).unwrap(),
        &|st| st.move_item(association, ASSOCIATION_OWNED_END, 0, 1).unwrap(),
        &|st| st.move_item(association, ASSOCIATION_MEMBER_END, 0, 1).unwrap(),
    ];
    let mut seen = BTreeSet::from([format!("{first:?}")]);
    for step in steps {
        let delta = command(&mut st, step).unwrap();
        assert!(seen.insert(format!("{:?}", mark(&st, association, ASSOCIATION_MEMBER_END))));
        assert_eq!(mark(&st, association, ASSOCIATION_OWNED_END), None, "it has no mark of its own");
        st.apply(&Store::invert(&delta)).unwrap();
    }
    let class = st.create(CLASS).unwrap();
    let operation = made(&mut st, class, CLASS_OWNED_OPERATION, OPERATION, 0);
    let parameter = made(&mut st, operation, OPERATION_OWNED_PARAMETER, PARAMETER, 0);
    for at in 0..2 {
        made(&mut st, parameter, ELEMENT_OWNED_COMMENT, COMMENT, at);
    }
    let before = mark(&st, operation, OPERATION_OWNED_PARAMETER);
    st.move_item(parameter, ELEMENT_OWNED_COMMENT, 0, 1).unwrap();
    assert_eq!(mark(&st, operation, OPERATION_OWNED_PARAMETER), before, "nobody sees that order");
    let rules = ListRules::new([(CLASS_FEATURE, ListRule::Additions)], [], []).sharing([(CLASS_FEATURE, CLASS_OWNED_ATTRIBUTE)]);
    assert_eq!([CLASS_FEATURE, CLASS_OWNED_ATTRIBUTE].map(|list| rules.of(list)), [ListRule::Whole; 2], "lists that share are decided as a whole");
}

/// Two branches that bring a list decided as a whole to one order through the same orders have one mark
/// for it, whichever entries each of them moved, and so one set of ranks: a merge would else take some
/// from one and some from the other. Undo and redo bring each rank back.
#[test]
fn one_order_of_a_list_decided_as_a_whole_has_one_set_of_ranks() {
    let ends = (ASSOCIATION, ASSOCIATION_OWNED_END, PROPERTY, ASSOCIATION_MEMBER_END);
    for (holder, list, class, marked) in [(OPERATION, OPERATION_OWNED_PARAMETER, PARAMETER, OPERATION_OWNED_PARAMETER), ends] {
        let mut st = store();
        let owner = st.create(holder).unwrap();
        let [p, r, s, t] = [0, 1, 2, 3].map(|at| made(&mut st, owner, list, class, at));
        let first = state(&st);
        // Each way as its moves, from where to where, and the entry it removes before them.
        type Way<'a> = (&'a [Obj], &'a [(u32, u32)]);
        let cases: [([Way<'_>; 2], &[Obj]); 3] = [
            // One moves p and s down, the other r and t up.
            ([(&[], &[(0, 1), (2, 3)]), (&[], &[(1, 0), (3, 2)])], &[r, p, t, s]),
            ([(&[], &[(2, 3), (0, 1)]), (&[], &[(3, 2), (1, 0)])], &[r, p, t, s]),
            // Both remove the two in the middle; one moves p there and back, the other t.
            ([(&[r, s], &[(0, 1), (1, 0)]), (&[r, s], &[(1, 0), (0, 1)])], &[p, t]),
        ];
        for (ways, order) in cases {
            let [one, other] = ways.map(|(gone, moves)| {
                let mut steps = vec![(None, first.clone())];
                for part in gone {
                    steps.push((command(&mut st, |st| _ = st.destroy(*part).unwrap()), state(&st)));
                }
                for (from, to) in moves {
                    steps.push((command(&mut st, |st| st.move_item(owner, list, *from, *to).unwrap()), state(&st)));
                }
                assert_eq!(listed(&st, owner, list), order);
                let end = state(&st);
                for at in (1..steps.len()).rev() {
                    st.apply(&Store::invert(steps[at].0.as_ref().unwrap())).unwrap();
                    assert_eq!(state(&st), steps[at - 1].1, "undone");
                }
                for (delta, after) in &steps[1..] {
                    st.apply(delta.as_ref().unwrap()).unwrap();
                    assert_eq!(state(&st), *after, "redone");
                }
                for (delta, _) in steps[1..].iter().rev() {
                    st.apply(&Store::invert(delta.as_ref().unwrap())).unwrap();
                }
                end
            });
            let at = Marked::List(owner, marked);
            assert!(one.marks[&at] == other.marks[&at] && one.marks[&at] != first.marks[&at]);
            assert_eq!(one, other);
            assert_eq!(order.iter().map(|o| one.ranks[o].clone()).collect::<Vec<_>>(), (0..order.len()).map(Rank::at).collect::<Vec<_>>());
        }
    }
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

/// An element taken away and made again under its fixed id is a new one, wherever in the list it comes to
/// stand, and so an addition: the others keep their places and their order, and nothing is marked. The
/// same element put there without being taken away is a reordering.
#[test]
fn an_element_made_again_under_its_id_is_an_addition() {
    let mut st = store();
    let class = st.create(CLASS).unwrap();
    let step = Digest::of("the first");
    let a = st.create_once(PROPERTY, step).unwrap();
    st.push(class, CLASS_OWNED_ATTRIBUTE, Value::Ref(a)).unwrap();
    let (b, c) = (made(&mut st, class, CLASS_OWNED_ATTRIBUTE, PROPERTY, 1), made(&mut st, class, CLASS_OWNED_ATTRIBUTE, PROPERTY, 2));
    let was = state(&st);
    for (at, order) in [(0, ["a", "b", "c"]), (1, ["b", "a", "c"]), (2, ["b", "c", "a"])] {
        let again = command(&mut st, |st| {
            st.destroy(a).unwrap();
            let again = st.create_once(PROPERTY, step).unwrap();
            st.insert(class, CLASS_OWNED_ATTRIBUTE, at, Value::Ref(again)).unwrap();
        })
        .unwrap();
        let now = state(&st);
        let name = |o: &Obj| {
            if *o == b {
                "b"
            } else if *o == c {
                "c"
            } else {
                "a"
            }
        };
        let entries = listed(&st, class, CLASS_OWNED_ATTRIBUTE);
        assert_eq!(entries.iter().map(name).collect::<Vec<_>>(), order);
        assert_eq!(
            entries.iter().map(|o| now.ids[o]).collect::<BTreeSet<_>>(),
            was.ids.iter().filter(|(o, _)| **o != class).map(|(_, id)| *id).collect()
        );
        assert_eq!([now.ranks[&b].clone(), now.ranks[&c].clone()], [was.ranks[&b].clone(), was.ranks[&c].clone()], "{at}: the others stay");
        assert_eq!(now.marks, was.marks, "{at}: nothing is marked");
        st.apply(&Store::invert(&again)).unwrap();
        assert_eq!(state(&st), was, "{at}: undone");
        if at > 0 {
            let moved = command(&mut st, |st| st.move_item(class, CLASS_OWNED_ATTRIBUTE, 0, at).unwrap()).unwrap();
            assert!(mark(&st, class, CLASS_OWNED_ATTRIBUTE).is_some(), "{at}: the one that was there is moved");
            st.apply(&Store::invert(&moved)).unwrap();
        }
    }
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

fn name_parameters(ctx: &mut Ctx<'_, Store, NoView>, p: &Params) -> Result<Json, CommandError> {
    let to = p.str("to").filter(|to| !to.is_empty()).map_or(Value::Null, Value::str);
    let all: Vec<Obj> = ctx.doc.alive().filter(|o| ctx.doc.class_of(*o).ok() == Some(PARAMETER)).collect();
    all.into_iter().try_for_each(|o| ctx.doc.set(o, NAMED_ELEMENT_NAME, to.clone())).map_err(|e| CommandError::new(e.to_string()))?;
    Ok(Json::Null)
}

/// Puts the first class into the package `to`, counted as they were made, at the place it has there.
fn move_class(ctx: &mut Ctx<'_, Store, NoView>, p: &Params) -> Result<Json, CommandError> {
    let of = |st: &Store, class| st.alive().filter(move |o| st.class_of(*o).ok() == Some(class)).collect::<Vec<_>>();
    let (class, packages) = (of(ctx.doc, CLASS)[0], of(ctx.doc, PACKAGE));
    let to = packages[usize::try_from(p.integer("to").unwrap()).unwrap()];
    ctx.doc.insert(to, PACKAGE_PACKAGED_ELEMENT, 0, Value::Ref(class)).map_err(|e| CommandError::new(e.to_string()))?;
    Ok(Json::Null)
}

/// A gesture that ends where it began is no step, and leaves no rank and no mark behind either: the
/// project would be saved with them, and another branch's change of that order refused. So is one
/// that changes several elements and brings each back, and one that goes back by way of other places,
/// other entries or other owners.
#[test]
fn a_gesture_back_to_its_start_leaves_no_place_and_no_mark() {
    let mut st = store();
    let class = st.create(CLASS).unwrap();
    for at in 0..3 {
        made(&mut st, class, CLASS_OWNED_ATTRIBUTE, PROPERTY, at);
    }
    let operation = made(&mut st, class, CLASS_OWNED_OPERATION, OPERATION, 0);
    for at in 0..2 {
        made(&mut st, operation, OPERATION_OWNED_PARAMETER, PARAMETER, at);
    }
    let packages = [(); 3].map(|()| st.create(PACKAGE).unwrap());
    st.push(packages[0], PACKAGE_PACKAGED_ELEMENT, Value::Ref(class)).unwrap();
    let specs = [
        cmd!("attribute.move", "Move", &["Edit"], None, "from: integer; from\nto: integer; to", always, move_attribute),
        cmd!("parameters.name", "Name", &["Edit"], None, "to: string; to", always, name_parameters),
        cmd!("class.move", "Move", &["Edit"], None, "to: integer; to", always, move_class),
    ];
    let mut session: Session<Store, NoView> = Session::new(Registry::new(specs.into()).unwrap(), st, 1, Options::default());
    let was = state(session.doc());
    session.mark_saved().unwrap();
    session.execute("attribute.move", &json!({ "from": 0, "to": 1, "coalesce": "drag" })).unwrap();
    assert!(session.is_dirty() && state(session.doc()).marks != was.marks);
    session.execute("attribute.move", &json!({ "from": 1, "to": 0, "coalesce": "drag" })).unwrap();
    assert!(!session.is_dirty() && !session.can_undo());
    assert_eq!(state(session.doc()), was);
    for to in ["x", "y"] {
        session.execute("parameters.name", &json!({ "to": to, "coalesce": "nudge" })).unwrap();
        assert!(session.is_dirty() && state(session.doc()).marks != was.marks);
    }
    session.execute("parameters.name", &json!({ "to": "", "coalesce": "nudge" })).unwrap();
    assert!(!session.is_dirty() && !session.can_undo());
    assert_eq!(state(session.doc()), was);
    let (mut gone_back, mut moved) = (0, 0);
    let ways: [&[(u32, u32)]; 6] = [
        // One entry by way of others' places, to its own and to another.
        &[(0, 1), (1, 2), (2, 0)],
        &[(0, 2), (2, 1), (1, 2), (2, 0)],
        &[(0, 1), (1, 2), (2, 1)],
        // The same place emptied each time: three entries in turn, and two of the three.
        &[(0, 2), (0, 2), (0, 2)],
        &[(0, 1), (0, 1)],
        &[(0, 2), (0, 2)],
    ];
    for (n, way) in ways.iter().enumerate() {
        let before = listed(session.doc(), class, CLASS_OWNED_ATTRIBUTE);
        for (from, to) in *way {
            session.execute("attribute.move", &json!({ "from": from, "to": to, "coalesce": format!("way {n}") })).unwrap();
        }
        if listed(session.doc(), class, CLASS_OWNED_ATTRIBUTE) == before {
            assert!(!session.is_dirty() && !session.can_undo(), "{way:?}");
            gone_back += 1;
        } else {
            assert!(session.is_dirty() && state(session.doc()).marks != was.marks, "{way:?}");
            session.undo().unwrap();
            moved += 1;
        }
        assert_eq!(state(session.doc()), was, "{way:?}");
    }
    assert_eq!((gone_back, moved), (4, 2));
    for (n, way) in [&[1, 0][..], &[1, 2, 0], &[2, 1, 2]].into_iter().enumerate() {
        for to in way {
            session.execute("class.move", &json!({ "to": to, "coalesce": format!("owner {n}") })).unwrap();
        }
        let back = way.ends_with(&[0]);
        assert_eq!((session.is_dirty(), session.can_undo()), (!back, !back), "{way:?}");
        if !back {
            session.undo().unwrap();
        }
        assert_eq!(state(session.doc()), was, "{way:?}");
    }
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
