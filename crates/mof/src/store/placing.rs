//! What a command does to places and marks ([`crate::places`]), worked out once, at its end, from
//! the ops it recorded: every way a command, a repair or an import changes a list is seen alike,
//! and the ops that carry it ([`Op::Placed`]) are part of the same step, with an exact inverse.
//!
//! - An element that joined a list with additions, or was moved in it, gets a rank between its
//!   neighbours; every other entry keeps its own. One that is where it was keeps its rank too.
//! - An entry of a list decided as a whole has the rank of its position, counted from the start: its
//!   mark says the order and no ranks, so one order has one set of ranks, whichever moves led to it.
//! - A list whose order changed, or that an element from another owner or list joined, is marked;
//!   an element made in the command joins without a word, and removing one leaves the mark alone.
//! - A list decided as a whole is marked whenever its entries, their order or anything held inside
//!   one of them is not what it was before the command. The mark takes in all that is inside it by
//!   then, so that what an entry went through before it came here counts too.
//! - The tree is marked when an element that may close a loop of owners got another.
//!
//! A store given no rules marks nothing, and places every list as one with additions: nobody merges
//! what it holds.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;

use super::{Obj, Op, Store};
use crate::digest::Digest;
use crate::meta::PropId;
use crate::places::{ListRule, Mark, Rank, before, spread};
use crate::value::Value;

/// One list of one object.
pub(crate) type List = (Obj, PropId);

/// What a mark is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Marked {
    /// Who owns whom, in the whole model, as far as a loop of owners may come of it.
    Tree,
    /// One list of one object.
    List(Obj, PropId),
}

/// What a step changed of places and marks: each object and each mark once, with what it had
/// before and what it has after.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placing {
    pub(crate) ranks: Vec<(Obj, Option<Rank>, Option<Rank>)>,
    pub(crate) marks: Vec<(Marked, Option<Mark>, Option<Mark>)>,
}

impl Placing {
    pub(super) fn inverse(&self) -> Placing {
        Placing {
            ranks: self.ranks.iter().map(|(obj, old, new)| (*obj, new.clone(), old.clone())).collect(),
            marks: self.marks.iter().map(|(of, old, new)| (*of, *new, *old)).collect(),
        }
    }

    pub(super) fn bytes(&self) -> usize {
        let rank = |r: &Option<Rank>| r.as_ref().map_or(0, Rank::heap_bytes);
        let ranks: usize = self.ranks.iter().map(|(_, old, new)| size_of::<(Obj, Option<Rank>, Option<Rank>)>() + rank(old) + rank(new)).sum();
        ranks.saturating_add(self.marks.len().saturating_mul(size_of::<(Marked, Option<Mark>, Option<Mark>)>()))
    }

    fn is_empty(&self) -> bool {
        self.ranks.is_empty() && self.marks.is_empty()
    }
}

/// What a command's ops did to one list.
#[derive(Default)]
struct Touched {
    /// The ops, by their place among the command's.
    ops: Vec<usize>,
    inserted: bool,
    /// Whether an entry was taken out, or changed its place.
    taken: bool,
    moved: bool,
    /// The elements put in or moved.
    entries: Vec<Obj>,
    /// Whether every entry may have moved.
    all: bool,
}

/// What a command did, as far as places and marks hang on it.
#[derive(Default)]
struct Step {
    made: HashSet<Obj>,
    /// Where each element that was put somewhere or taken from somewhere was before.
    was: BTreeMap<Obj, Option<List>>,
    lists: BTreeMap<List, Touched>,
    /// The value each single slot held before.
    slots: BTreeMap<List, Value>,
    /// What the command placed and marked itself, as a restore does from the rows it reads.
    placed: HashSet<Obj>,
    marked: HashSet<Marked>,
}

impl Store {
    /// Places and marks what `ops`, the whole of a command, left, and adds what it did to them. It
    /// refuses nothing: a command is never undone for its places.
    pub(super) fn place_all(&mut self, ops: &mut Vec<Op>) {
        if !self.placing || self.corrupt.is_some() || ops.is_empty() {
            return;
        }
        let step = self.step(ops);
        #[cfg(feature = "testing")]
        self.check_rules(&step);
        let placing = self.placing_of(&step, ops);
        if placing.is_empty() {
            return;
        }
        let op = Op::Placed(Arc::new(placing));
        match self.apply_op(&op) {
            Ok(()) => ops.push(op),
            Err(e) => log::error!("the places of a change were not kept: {e}"),
        }
    }

    fn step(&self, ops: &[Op]) -> Step {
        let mut step = Step::default();
        for (at, op) in ops.iter().enumerate() {
            match op {
                Op::Create { obj, .. } => _ = step.made.insert(*obj),
                Op::Destroy { .. } => {}
                Op::Set { obj, prop, old, new } => {
                    step.slots.entry((*obj, *prop)).or_insert_with(|| old.clone());
                    if self.holds_parts(*prop) {
                        for (value, was) in [(old, Some((*obj, *prop))), (new, None)] {
                            if let Value::Ref(part) = value {
                                step.was.entry(*part).or_insert(was);
                            }
                        }
                    }
                }
                Op::Insert { obj, prop, value, .. } | Op::Remove { obj, prop, value, .. } => {
                    let put = matches!(op, Op::Insert { .. });
                    let touched = step.touch((*obj, *prop), at);
                    touched.inserted |= put;
                    touched.taken |= !put;
                    if let (Value::Ref(part), true) = (value, self.holds_parts(*prop)) {
                        if put {
                            touched.entries.push(*part);
                        }
                        step.was.entry(*part).or_insert(if put { None } else { Some((*obj, *prop)) });
                    }
                }
                Op::Move { obj, prop, value, .. } => {
                    let touched = step.touch((*obj, *prop), at);
                    touched.moved = true;
                    if let (Value::Ref(part), true) = (value, self.holds_parts(*prop)) {
                        touched.entries.push(*part);
                        step.was.entry(*part).or_insert(Some((*obj, *prop)));
                    }
                }
                Op::Reorder { obj, prop, .. } => {
                    let touched = step.touch((*obj, *prop), at);
                    touched.moved = true;
                    touched.all = true;
                }
                Op::Placed(placing) => {
                    step.placed.extend(placing.ranks.iter().map(|(obj, ..)| *obj));
                    step.marked.extend(placing.marks.iter().map(|(of, ..)| *of));
                }
            }
        }
        step
    }

    fn placing_of(&self, step: &Step, ops: &[Op]) -> Placing {
        let mut out = Placing::default();
        let marks_too = !self.rules.is_empty();
        // What made each list's mark change, beside the mark it had: a set, whatever order the
        // command took.
        let mut why: BTreeMap<Marked, BTreeSet<[u8; 16]>> = BTreeMap::new();
        for (list, touched) in &step.lists {
            // Where a rank is a position, taking an entry out moves those behind it.
            if touched.inserted || touched.moved || (touched.taken && self.by_position(list.1)) {
                for (part, rank) in self.ranks_in(*list, touched, step) {
                    // One that something held before, this list or another, is no addition.
                    let was_held = step.was.get(&part).is_none_or(Option::is_some);
                    if was_held && marks_too && self.rules.of(list.1) == ListRule::Additions {
                        let what = Digest::of("placed").with(&self.id_of(part)).with(rank.bytes());
                        why.entry(Marked::List(list.0, list.1)).or_default().insert(what.bytes());
                    }
                    out.ranks.push((part, self.rank(part).cloned(), Some(rank)));
                }
            }
        }
        for (part, was) in &step.was {
            let Some(now) = self.held_by(*part) else { continue };
            // What a list holds no more, or a single property holds now, has no rank.
            if !now.is_some_and(|(_, prop)| self.is_list(prop)) && self.rank(*part).is_some() {
                out.ranks.push((*part, self.rank(*part).cloned(), None));
            }
            let (Some((from, _)), Some((to, prop))) = (was, now) else { continue };
            if marks_too && *from != to && !step.made.contains(part) && !self.is_leaf(*part) {
                let what = Digest::of("owned").with(&self.id_of(*part)).with(&self.id_of(to)).with(self.pname(prop).as_bytes());
                why.entry(Marked::Tree).or_default().insert(what.bytes());
            }
        }
        if marks_too {
            for list in self.changed_as_a_whole(step, ops) {
                why.entry(Marked::List(list.0, list.1)).or_default().insert(self.all_inside(list).bytes());
            }
        }
        for (of, what) in why {
            if step.marked.contains(&of) {
                continue;
            }
            let old = self.mark(of);
            let from = Digest::of("mark").with(old.as_ref().map_or(&[], |m| &m.0));
            let new = Mark(what.iter().fold(from, |mark, what| mark.with(what)).bytes());
            out.marks.push((of, old, Some(new)));
        }
        out
    }

    /// The entries of `list` that get another rank, each with it.
    fn ranks_in(&self, list: List, touched: &Touched, step: &Step) -> Vec<(Obj, Rank)> {
        if !self.holds_parts(list.1) || !self.is_alive(list.0) {
            return Vec::new();
        }
        let Ok(values) = self.slice(list.0, list.1) else { return Vec::new() };
        if self.by_position(list.1) {
            return self.afresh(values);
        }
        let entry = |at: usize| values.get(at).and_then(Value::as_ref);
        if self.rules.of(list.1) == ListRule::NoOrder {
            let joined: BTreeSet<Obj> = touched.entries.iter().copied().filter(|o| self.held_by(*o) == Some(Some(list))).collect();
            return joined.into_iter().filter(|o| self.rank(*o) != Some(&Rank::none())).map(|o| (o, Rank::none())).collect();
        }
        let mut open: HashSet<Obj> =
            if touched.all { (0..values.len()).filter_map(entry).collect() } else { touched.entries.iter().copied().collect() };
        open.retain(|o| self.held_by(*o) == Some(Some(list)));
        // An entry that was put in or moved keeps the rank it had here as long as it fits.
        let kept = |o: Obj| {
            let here = step.placed.contains(&o) || step.was.get(&o).is_none_or(|was| *was == Some(list));
            self.rank(o).filter(|_| here).map(|rank| (rank, self.uuid_of(o)))
        };
        let mut out = Vec::new();
        // From the end, where most entries are put: a long list is walked no further than the first
        // of them.
        let mut high: Option<(Rank, crate::id::Uuid)> = None;
        let mut run: Vec<Obj> = Vec::new();
        let mut at = values.len();
        let mut left = open.len();
        // The place of the next entry that stays for sure, further on towards the start; the places
        // up to which there is none need no second look.
        let mut low: Option<usize> = None;
        let mut searched = values.len();
        while left > 0 || !run.is_empty() {
            let here = at.checked_sub(1).and_then(entry);
            let stays = match here {
                None => None,
                Some(o) if !open.contains(&o) => match self.rank(o) {
                    Some(rank) => Some((rank.clone(), self.uuid_of(o))),
                    None => return self.afresh(values),
                },
                Some(o) => {
                    left -= 1;
                    let fits = kept(o).filter(|own| {
                        let below_high = high.as_ref().is_none_or(|h| before(*own, (&h.0, h.1)).is_lt());
                        if below_high && searched >= at {
                            low = (0..at.saturating_sub(1)).rev().find(|i| entry(*i).is_some_and(|o| !open.contains(&o)));
                            searched = low.map_or(0, |i| i + 1);
                        }
                        let above_low =
                            low.and_then(entry).is_none_or(|l| self.rank(l).is_some_and(|rank| before((rank, self.uuid_of(l)), *own).is_lt()));
                        below_high && above_low
                    });
                    match fits {
                        Some((rank, id)) => Some((rank.clone(), id)),
                        None => {
                            run.push(o);
                            at -= 1;
                            continue;
                        }
                    }
                }
            };
            if !run.is_empty() {
                run.reverse();
                let ids: Vec<_> = run.iter().map(|o| self.uuid_of(*o)).collect();
                let end = |e: &Option<(Rank, crate::id::Uuid)>| e.clone();
                let (low, above) = (end(&stays), end(&high));
                let Some(ranks) = spread(low.as_ref().map(|(r, i)| (r, *i)), above.as_ref().map(|(r, i)| (r, *i)), &ids) else {
                    return self.afresh(values);
                };
                out.extend(run.drain(..).zip(ranks));
            }
            if stays.is_none() {
                break;
            }
            high = stays;
            at -= 1;
        }
        out
    }

    /// Whether the rank of an entry of `list` is its position.
    fn by_position(&self, list: PropId) -> bool {
        !self.rules.is_empty() && self.rules.of(list) == ListRule::Whole
    }

    /// The rank of its position for every entry that has another: in a list decided as a whole, and in
    /// one that has room for no more between two of its entries.
    fn afresh(&self, values: &[Value]) -> Vec<(Obj, Rank)> {
        values.iter().filter_map(Value::as_ref).enumerate().map(|(at, o)| (o, Rank::at(at))).filter(|(o, rank)| self.rank(*o) != Some(rank)).collect()
    }

    /// The lists decided as a whole in which the command changed something, at any depth, each by the
    /// list whose mark it has. What a value names as inside it ([`crate::places::Inside`]) is held in
    /// the value's lists too.
    fn changed_as_a_whole(&self, step: &Step, ops: &[Op]) -> BTreeSet<List> {
        let whole = |(owner, prop): List| (self.is_list(prop) && self.rules.of(prop) == ListRule::Whole).then(|| (owner, self.rules.marked_as(prop)));
        let mut found = BTreeSet::new();
        let mut open = Vec::new();
        for (at, was) in &step.slots {
            if self.is_alive(at.0) && self.single(at.0, at.1).is_ok_and(|now| now != *was) {
                open.push(at.0);
            }
        }
        for (at, touched) in &step.lists {
            if self.is_alive(at.0) && self.slice(at.0, at.1).is_ok_and(|now| self.list_changed(at.1, now, touched, ops)) {
                found.extend(whole(*at));
                open.push(at.0);
            }
        }
        let mut seen = HashSet::new();
        while let Some(at) = open.pop() {
            if !seen.insert(at) {
                continue;
            }
            let holder = self.held_by(at).flatten();
            for by in self.rules.named_inside(holder.map(|(_, prop)| prop)) {
                open.extend(self.referring(at).filter(|(_, prop)| *prop == by).map(|(source, _)| source));
            }
            if let Some(list) = holder {
                found.extend(whole(list));
                open.push(list.0);
            }
        }
        found
    }

    /// Whether a list, which holds `now`, is not what it was before `ops`.
    fn list_changed(&self, prop: PropId, now: &[Value], touched: &Touched, ops: &[Op]) -> bool {
        // Values only put in, or only taken out, leave another list.
        if !touched.moved && touched.inserted != touched.taken {
            return true;
        }
        let mut was = now.to_vec();
        for op in touched.ops.iter().rev().filter_map(|at| ops.get(*at)) {
            match op {
                Op::Insert { index, .. } if (*index as usize) < was.len() => _ = was.remove(*index as usize),
                Op::Remove { index, value, .. } if *index as usize <= was.len() => was.insert(*index as usize, value.clone()),
                Op::Move { from, to, .. } if (*from.max(to) as usize) < was.len() => {
                    let value = was.remove(*to as usize);
                    was.insert(*from as usize, value);
                }
                Op::Reorder { old, .. } => was.clone_from(old),
                _ => {}
            }
        }
        self.as_seen(prop, now) != self.as_seen(prop, &was)
    }

    /// The values of the list `prop` in the order anyone may see: a list without order in the order
    /// of its entries' ids, whatever order it has in memory.
    fn as_seen<'v>(&self, prop: PropId, values: &'v [Value]) -> Vec<&'v Value> {
        let mut values: Vec<&Value> = values.iter().collect();
        if self.rules.of(prop) == ListRule::NoOrder {
            values.sort_by_key(|value| value.as_ref().map(|o| self.uuid_of(o)));
        }
        values
    }

    /// All that is inside `list`, and the lists that share its mark, as it is now: at any depth,
    /// whoever put it there and when. A slot or a list that holds nothing is left out.
    fn all_inside(&self, (owner, list): List) -> Digest {
        let mut digest = Digest::of("inside");
        let (mut seen, mut open) = (HashSet::new(), Vec::new());
        for list in self.rules.marked_with(list) {
            digest = self.with_held(digest, (owner, list), &mut seen, &mut open);
        }
        while let Some(part) = open.pop() {
            // An empty word, which no class is called, so what follows is the next element.
            digest = digest.with(&[]).with(&self.id_of(part));
            let stored = self.reg.class.get(part.0 as usize).and_then(|class| self.universe.info(*class)).map(|info| &info.stored);
            for prop in stored.into_iter().flatten() {
                digest = self.with_held(digest, (part, *prop), &mut seen, &mut open);
            }
        }
        digest
    }

    /// Adds what one slot or list holds, and to `open` the elements that are inside it and not among
    /// those `seen`.
    fn with_held(&self, digest: Digest, (obj, prop): List, seen: &mut HashSet<Obj>, open: &mut Vec<Obj>) -> Digest {
        let mut add = |digest: Digest, value: &Value| {
            if let Some(part) = value.as_ref() {
                let held_in = || self.held_by(part).flatten().map(|(_, prop)| prop);
                if (self.holds_parts(prop) || self.rules.named_inside(held_in()).any(|by| by == prop)) && seen.insert(part) {
                    open.push(part);
                }
            }
            self.with_value(digest, value)
        };
        let named = |count: usize| {
            let own = self.universe.prop(prop);
            let class = own.and_then(|p| self.universe.class(p.owner)).map_or("", |c| &c.name);
            digest.with(class.as_bytes()).with(own.map_or("", |p| &p.name).as_bytes()).with(&(count as u64).to_be_bytes())
        };
        if !self.is_list(prop) {
            return match self.single(obj, prop) {
                Ok(Value::Null) | Err(_) => digest,
                Ok(value) => add(named(1), &value),
            };
        }
        match self.slice(obj, prop).unwrap_or_default() {
            [] => digest,
            values if self.rules.of(prop) == ListRule::NoOrder => self.as_seen(prop, values).into_iter().fold(named(values.len()), add),
            values => values.iter().fold(named(values.len()), add),
        }
    }

    fn with_value(&self, digest: Digest, value: &Value) -> Digest {
        match value {
            Value::Null => digest.with(b"none"),
            Value::Bool(b) => digest.with(b"bool").with(&[u8::from(*b)]),
            Value::Int(i) => digest.with(b"int").with(&i.to_be_bytes()),
            // Both zeros are one value.
            Value::Real(r) => digest.with(b"real").with(&if *r == 0.0 { 0 } else { r.to_bits() }.to_be_bytes()),
            Value::Str(s) => digest.with(b"text").with(s.as_bytes()),
            Value::Unlimited(n) => digest.with(b"natural").with(&n.map(u64::to_be_bytes).unwrap_or_default()).with(&[u8::from(n.is_some())]),
            Value::Enum(i) => digest.with(b"literal").with(&i.to_be_bytes()),
            Value::Ref(o) => digest.with(b"element").with(&self.id_of(*o)),
        }
    }

    /// What the rules take for granted, checked wherever tests run: every list a command writes was
    /// given a rule, what a single property holds never gets another holder, and what moves without
    /// a mark of the tree stands inside no element of its own class or of one it holds in a list. An
    /// element a single property holds, such as the class a template parameter stands for, goes
    /// nowhere, so no loop is closed by its going there.
    #[cfg(feature = "testing")]
    fn check_rules(&self, step: &Step) {
        if self.rules.is_empty() {
            return;
        }
        for (_, prop) in step.lists.keys() {
            assert!(self.rules.given(*prop), "{} was changed and no rule says what two branches may do to it", self.pname(*prop));
        }
        for (part, was) in &step.was {
            let (Some(was), Some(Some(now))) = (*was, self.held_by(*part)) else { continue };
            if was == now {
                continue;
            }
            assert!(self.is_list(was.1) && self.is_list(now.1), "what {} held went to {}", self.pname(was.1), self.pname(now.1));
            if self.is_leaf(*part) {
                let class = |o: Obj| self.reg.class.get(o.0 as usize).copied();
                let moves = |o: &Obj| self.held_by(*o).flatten().is_some_and(|(_, prop)| self.is_list(prop));
                let holds: HashSet<_> = self.subtree(*part).unwrap_or_default().into_iter().filter(moves).filter_map(class).collect();
                let mut above = Some(now.0);
                while let Some(o) = above {
                    assert!(class(o).is_none_or(|c| !holds.contains(&c)), "{} may close a loop of owners", self.pname(now.1));
                    above = self.held_by(o).flatten().map(|(owner, _)| owner);
                }
            }
        }
    }

    fn holds_parts(&self, prop: PropId) -> bool {
        self.universe.prop(prop).is_some_and(|p| p.is_composite)
    }

    fn is_list(&self, prop: PropId) -> bool {
        self.universe.prop(prop).is_some_and(crate::meta::Property::is_many)
    }

    fn is_leaf(&self, obj: Obj) -> bool {
        self.reg.class.get(obj.0 as usize).is_some_and(|class| self.rules.is_leaf(*class))
    }

    /// What holds a live `obj`; none for one that is gone.
    fn held_by(&self, obj: Obj) -> Option<Option<List>> {
        if self.is_alive(obj) { self.reg.container.get(obj.0 as usize).copied() } else { None }
    }

    /// The id of an object, gone or not.
    fn uuid_of(&self, obj: Obj) -> crate::id::Uuid {
        self.reg.uuid.get(obj.0 as usize).copied().unwrap_or(crate::id::Uuid([0; 16]))
    }

    fn id_of(&self, obj: Obj) -> [u8; 16] {
        self.uuid_of(obj).0
    }
}

impl Step {
    fn touch(&mut self, list: List, op: usize) -> &mut Touched {
        let touched = self.lists.entry(list).or_default();
        touched.ops.push(op);
        touched
    }
}

#[cfg(test)]
mod tests {
    use archforge_engine::Document;

    use super::*;
    use crate::places::{ListRules, MAX_RANK};
    use crate::toy::{self, CLASS, CLASS_FEATURE, CLASS_OWNED_ATTRIBUTE, PROPERTY};

    /// In a list decided as a whole a command writes the ranks of the entries whose position changed,
    /// and of no other. A store without rules writes the entry it moved alone.
    #[test]
    fn the_entries_whose_position_changed_get_another_rank_and_no_other() {
        let rules = ListRules::new([(CLASS_OWNED_ATTRIBUTE, ListRule::Whole), (CLASS_FEATURE, ListRule::NoOrder)], [PROPERTY], []);
        for whole in [true, false] {
            let mut st = toy::store().unwrap();
            if whole {
                st = st.with_rules(Arc::new(rules.clone()));
            }
            let class = st.create(CLASS).unwrap();
            let entries: Vec<Obj> = (0..5).map(|_| st.create(PROPERTY).unwrap()).collect();
            for entry in &entries {
                st.push(class, CLASS_OWNED_ATTRIBUTE, Value::Ref(*entry)).unwrap();
            }
            let mut written = |f: &dyn Fn(&mut Store)| {
                st.begin();
                f(&mut st);
                let ops = st.end().unwrap().0;
                let placed = ops.iter().filter_map(|op| if let Op::Placed(placing) = op { Some(placing) } else { None });
                placed.flat_map(|p| &p.ranks).filter_map(|(o, _, new)| new.as_ref().and(entries.iter().position(|e| e == o))).collect::<BTreeSet<_>>()
            };
            let moved = written(&|st| st.move_item(class, CLASS_OWNED_ATTRIBUTE, 1, 2).unwrap());
            assert_eq!(moved, if whole { BTreeSet::from([1, 2]) } else { BTreeSet::from([1]) });
            let removed = written(&|st| _ = st.destroy(entries[2]).unwrap());
            assert_eq!(removed, if whole { BTreeSet::from([1, 3, 4]) } else { BTreeSet::new() });
        }
    }

    /// Where no rank is left between two entries, or an entry has none, the whole list gets fresh
    /// ranks and a mark: an addition then changes its order as another branch sees it.
    #[test]
    fn a_full_gap_places_the_whole_list_afresh_and_marks_it() {
        for full in [true, false] {
            let lists = [(CLASS_OWNED_ATTRIBUTE, ListRule::Additions), (CLASS_FEATURE, ListRule::NoOrder)];
            let rules = ListRules::new(lists, [PROPERTY], []);
            let mut st = toy::store().unwrap().with_rules(Arc::new(rules));
            let class = st.create(CLASS).unwrap();
            let entries: Vec<Obj> = (0..3).map(|_| st.create(PROPERTY).unwrap()).collect();
            for (at, entry) in entries.iter().take(2).enumerate() {
                st.insert(class, CLASS_OWNED_ATTRIBUTE, at as u32, Value::Ref(*entry)).unwrap();
            }
            assert_eq!(st.mark(Marked::List(class, CLASS_OWNED_ATTRIBUTE)), None);
            let rank = |last: u8| Rank::new(&[vec![0; MAX_RANK - 1], vec![last]].concat());
            let ranks = if full { [rank(1), rank(2)] } else { [Some(Rank::at(0)), None] };
            let ranks = entries.iter().zip(ranks).map(|(o, new)| (*o, st.rank(*o).cloned(), new)).collect();
            st.placed(Placing { ranks, marks: Vec::new() }).unwrap();
            st.insert(class, CLASS_OWNED_ATTRIBUTE, 1, Value::Ref(entries[2])).unwrap();
            let now = [entries[0], entries[2], entries[1]].map(|o| st.rank(o).cloned());
            assert_eq!(now, [0, 1, 2].map(|at| Some(Rank::at(at))));
            assert!(st.mark(Marked::List(class, CLASS_OWNED_ATTRIBUTE)).is_some());
        }
    }
}
