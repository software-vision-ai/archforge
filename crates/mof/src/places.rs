//! The order of lists, kept so that two branches of a project that each add to one list merge, and
//! that no order changes without a word.
//!
//! A contained element keeps its [`Rank`] in the list that holds it. The entries of a list stand in
//! the order of their ranks, two of one rank in the order of their ids: each rank and id joined and
//! compared byte by byte ([`before`]). In a list both may add to, an addition takes a rank between its
//! neighbours and touches no other entry, so the additions of two branches lie side by side, in one
//! order whichever branch is merged into the other. In a list decided as a whole an entry's rank is
//! its position ([`Rank::at`]), so two branches that have one order of it have one set of ranks.
//!
//! What two branches must not both do unseen is marked. A list has a [`Mark`] once its order was
//! changed, an element that was there before joined it or, in a list decided as a whole, anything in
//! it changed; the tree has one once an element that may close a loop of owners got another. A mark is a
//! digest of the mark before it and of what was done or, for a list decided as a whole, of everything
//! that is inside it now, so the same step on both branches gives the same mark and two different
//! steps give two. What an entry brings along from where it was before counts too: its changes there
//! were marked on a list that may be gone.
//!
//! What a list allows is the notation's to say ([`ListRules`]); the store places and marks at the
//! end of every command, in the same undo step ([`crate::Store`]).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use crate::id::Uuid;
use crate::meta::{ClassId, PropId};

/// What two branches may do to one list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListRule {
    /// Each may add to it, and both additions stay. Changing its order, or bringing in an element
    /// that was there before, is one branch's alone, unless both did the same. For a list that owns its
    /// entries, as the rank is the entry's own.
    Additions,
    /// Its order is nobody's to see: none is stored, and it reads back in the order of its entries'
    /// ids.
    NoOrder,
    /// Only one of them may change it, or anything held inside one of its entries, unless both made the
    /// same changes. The rank of an entry is its position. The rule of a list no rule is given for.
    Whole,
}

/// An element held somewhere else that counts as held by what names it, such as the data value a
/// value names: a change in it is a change of every list decided as a whole its namer is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inside {
    /// The property that names it.
    pub by: PropId,
    /// The list that holds it all the same.
    pub held_in: PropId,
}

/// The rules of the lists of a project's metamodels, given by the crates that own them.
#[derive(Debug, Clone, Default)]
pub struct ListRules {
    rules: HashMap<PropId, ListRule>,
    leaves: HashSet<ClassId>,
    inside: Vec<Inside>,
    /// The lists that have no mark of their own, each with the one whose mark they share.
    shared: Vec<(PropId, PropId)>,
}

impl ListRules {
    /// `lists`, each with its rule; `leaves`, the classes whose elements never stand, at any depth,
    /// inside an element of a class they may hold in a list, so that giving one another owner cannot
    /// help close a loop of owners; and what counts as inside what names it. What a single property
    /// holds stays with it and closes no loop. A list given two rules is decided as a whole.
    pub fn new(
        lists: impl IntoIterator<Item = (PropId, ListRule)>,
        leaves: impl IntoIterator<Item = ClassId>,
        inside: impl IntoIterator<Item = Inside>,
    ) -> ListRules {
        let mut rules: HashMap<PropId, ListRule> = HashMap::new();
        for (list, rule) in lists {
            rules.entry(list).and_modify(|has| *has = if *has == rule { rule } else { ListRule::Whole }).or_insert(rule);
        }
        ListRules { rules, leaves: leaves.into_iter().collect(), inside: inside.into_iter().collect(), shared: Vec::new() }
    }

    /// Lists of one owner that are one thing only together, each with the list whose mark it shares: a
    /// change in one of them and another change in another meet. Each is decided as a whole, whatever
    /// rule it was given.
    #[must_use]
    pub fn sharing(mut self, shared: impl IntoIterator<Item = (PropId, PropId)>) -> ListRules {
        self.shared.extend(shared);
        for list in self.shared.iter().flat_map(|(list, with)| [list, with]) {
            self.rules.insert(*list, ListRule::Whole);
        }
        self
    }

    /// The rule of `list`: decided as a whole unless it was given another.
    pub fn of(&self, list: PropId) -> ListRule {
        self.rules.get(&list).copied().unwrap_or(ListRule::Whole)
    }

    /// Whether `list` was given a rule.
    pub fn given(&self, list: PropId) -> bool {
        self.rules.contains_key(&list)
    }

    /// The list whose mark says what happened to `list`: itself, unless it shares another's.
    pub fn marked_as(&self, list: PropId) -> PropId {
        self.shared.iter().find(|(shares, _)| *shares == list).map_or(list, |(_, with)| *with)
    }

    /// The lists that have the mark of `list`, which shares no other's: itself, then the ones that
    /// share it.
    pub(crate) fn marked_with(&self, list: PropId) -> impl Iterator<Item = PropId> + '_ {
        std::iter::once(list).chain(self.shared.iter().filter(move |(_, with)| *with == list).map(|(shares, _)| *shares))
    }

    /// Whether no rule was given at all, as for a store made without a notation: it marks nothing.
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Whether an element of `class` can be in no loop of owners.
    pub fn is_leaf(&self, class: ClassId) -> bool {
        self.leaves.contains(&class)
    }

    /// The properties that name what `held_in` holds as inside what names it; every such property
    /// for an element nothing holds.
    pub(crate) fn named_inside(&self, held_in: Option<PropId>) -> impl Iterator<Item = PropId> + '_ {
        self.inside.iter().filter(move |i| held_in.is_none_or(|list| list == i.held_in)).map(|i| i.by)
    }
}

/// The longest a rank gets, in bytes: past it the whole list gets fresh ranks.
pub const MAX_RANK: usize = 4096;

/// The most bytes a rank keeps in place; a longer one is shared.
const SHORT: usize = 7;

/// An entry's place in its list, given by its bytes and, among equal ones, by the entry's id.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Rank(Held);

#[derive(Clone, PartialEq, Eq, Hash)]
enum Held {
    /// The bytes past the length are zero, so equal ranks are equal.
    Short(u8, [u8; SHORT]),
    Long(Arc<[u8]>),
}

impl Rank {
    /// The rank of these bytes; none when there are more than [`MAX_RANK`].
    pub fn new(bytes: &[u8]) -> Option<Rank> {
        let mut short = [0; SHORT];
        match (u8::try_from(bytes.len()), short.get_mut(..bytes.len())) {
            (Ok(length), Some(into)) => {
                into.copy_from_slice(bytes);
                Some(Rank(Held::Short(length, short)))
            }
            _ if bytes.len() <= MAX_RANK => Some(Rank(Held::Long(bytes.into()))),
            _ => None,
        }
    }

    /// The rank of every entry of a list without order.
    pub fn none() -> Rank {
        Rank(Held::Short(0, [0; SHORT]))
    }

    /// The rank of the entry at `index` of a list decided as a whole, or of one whose entries all get
    /// one afresh.
    pub fn at(index: usize) -> Rank {
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        Rank::from_first(FIRST.saturating_add(index))
    }

    fn from_first(first: u32) -> Rank {
        let mut short = [0; SHORT];
        for (into, byte) in short.iter_mut().zip(first.to_be_bytes()) {
            *into = byte;
        }
        Rank(Held::Short(4, short))
    }

    pub fn bytes(&self) -> &[u8] {
        match &self.0 {
            Held::Short(length, bytes) => bytes.get(..usize::from(*length)).unwrap_or(bytes),
            Held::Long(bytes) => bytes,
        }
    }

    /// The bytes it takes beside its own size.
    pub(crate) fn heap_bytes(&self) -> usize {
        match &self.0 {
            Held::Short(..) => 0,
            Held::Long(bytes) => bytes.len(),
        }
    }
}

impl fmt::Debug for Rank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.bytes().iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

/// Which of two entries stands before the other: their ranks, each joined with its entry's id,
/// compared byte by byte.
pub fn before((a, a_id): (&Rank, Uuid), (b, b_id): (&Rank, Uuid)) -> Ordering {
    let (a, b) = (a.bytes(), b.bytes());
    if a.len() == b.len() {
        return a.cmp(b).then_with(|| a_id.cmp(&b_id));
    }
    a.iter().chain(&a_id.0).cmp(b.iter().chain(&b_id.0))
}

/// What a list or the tree of owners went through, as one digest.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Mark(pub [u8; 16]);

impl fmt::Debug for Mark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

/// The first four bytes of the ranks a list's first entry gets; room before and after it for more
/// entries than a list holds.
const FIRST: u32 = 0x8000_0000;

/// A rank joined with its entry's id, as entries are compared.
fn key(rank: &Rank, id: Uuid) -> Vec<u8> {
    let mut key = Vec::with_capacity(rank.bytes().len() + id.0.len());
    key.extend_from_slice(rank.bytes());
    key.extend_from_slice(&id.0);
    key
}

/// The first four bytes of `key` as a number, zero where there are fewer.
fn first(key: &[u8]) -> u32 {
    let mut bytes = [0; 4];
    for (into, byte) in bytes.iter_mut().zip(key) {
        *into = *byte;
    }
    u32::from_be_bytes(bytes)
}

/// `low` cut after its first byte from `from` on that is not the highest, that byte raised half
/// way up; after its end when all of them are. With any id behind it, it stands after `low`, and it
/// shares `low`'s first `from` bytes.
fn above(low: &[u8], from: usize) -> Vec<u8> {
    match low.iter().enumerate().skip(from).find(|(_, b)| **b < u8::MAX) {
        Some((at, b)) => low.iter().take(at).copied().chain([b + (u8::MAX - b).div_ceil(2)]).collect(),
        None => low.iter().copied().chain([0x80]).collect(),
    }
}

/// `high` cut after its first byte from `from` on that is not zero, that byte halved. With any id
/// behind it, it stands before `high`, and it is longer than `from`, whose bytes it shares. None
/// when they are all zero: nothing stands between then.
fn below(high: &[u8], from: usize) -> Option<Vec<u8>> {
    let (at, b) = high.iter().enumerate().skip(from).find(|(_, b)| **b > 0)?;
    Some(high.iter().take(at).copied().chain([b / 2]).collect())
}

/// A rank that, whatever id is behind it, stands after the entry of the key `low` and before the one
/// of the key `high`, each none where there is no such entry. None where there is no such rank of
/// at most [`MAX_RANK`] bytes.
fn between(low: Option<&[u8]>, high: Option<&[u8]>) -> Option<Rank> {
    let bytes = match (low, high) {
        (None, None) => return Some(Rank::from_first(FIRST)),
        // At either end four bytes go on counting, so a list that only grows keeps short ranks.
        (Some(low), None) => match first(low).checked_add(1) {
            Some(next) => return Some(Rank::from_first(next)),
            None => above(low, 0),
        },
        (None, Some(high)) => match first(high).checked_sub(1) {
            Some(next) => return Some(Rank::from_first(next)),
            None => below(high, 0)?,
        },
        (Some(low), Some(high)) => {
            let at = low.iter().zip(high).take_while(|(a, b)| a == b).count();
            match (low.get(at), high.get(at)) {
                (None, Some(_)) => below(high, at)?,
                (Some(a), Some(b)) if a < b && b - a > 1 => low.iter().take(at).copied().chain([a + (b - a) / 2]).collect(),
                (Some(a), Some(b)) if a < b => above(low, at + 1),
                _ => return None,
            }
        }
    };
    Rank::new(&bytes)
}

/// The ranks of the entries `ids`, in this order, between the entries `low` and `high`, each none
/// where there is no such entry. None where one of them would be longer than [`MAX_RANK`], or the
/// two do not stand in this order.
pub(crate) fn spread(low: Option<(&Rank, Uuid)>, high: Option<(&Rank, Uuid)>, ids: &[Uuid]) -> Option<Vec<Rank>> {
    let of = |end: Option<(&Rank, Uuid)>| end.map(|(rank, id)| key(rank, id));
    let (mut low, mut high) = (of(low), of(high));
    if high.is_none() {
        // One after the other, so the ranks stay short.
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            let rank = between(low.as_deref(), None)?;
            low = Some(key(&rank, *id));
            out.push(rank);
        }
        return Some(out);
    }
    if low.is_none() {
        let mut out = Vec::with_capacity(ids.len());
        for id in ids.iter().rev() {
            let rank = between(None, high.as_deref())?;
            high = Some(key(&rank, *id));
            out.push(rank);
        }
        out.reverse();
        return Some(out);
    }
    // The middle one first, then each half between it and its end: the ranks grow with the number
    // of halvings alone.
    let mut out = vec![Rank::none(); ids.len()];
    let mut open = vec![(low, high, 0, ids.len())];
    while let Some((low, high, from, to)) = open.pop() {
        let at = from + (to - from) / 2;
        let (Some(id), Some(into)) = (ids.get(at).filter(|_| from < to), out.get_mut(at)) else { continue };
        let rank = between(low.as_deref(), high.as_deref())?;
        let own = key(&rank, *id);
        *into = rank;
        open.push((low, Some(own.clone()), from, at));
        open.push((Some(own), high, at + 1, to));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::digest::Digest;

    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }

        /// An id most of whose bytes are the lowest or the highest, where a rank is hardest to find.
        fn id(&mut self) -> Uuid {
            let mut id = [0; 16];
            for b in &mut id {
                *b = match self.below(4) {
                    0 => 0,
                    1 => u8::MAX,
                    2 => 1,
                    _ => self.next() as u8,
                };
            }
            Uuid(id)
        }
    }

    const LEAST: Uuid = Uuid([0; 16]);
    const MOST: Uuid = Uuid([u8::MAX; 16]);

    fn sorted(entries: &[(Rank, Uuid)]) -> bool {
        entries.windows(2).all(|w| before((&w[0].0, w[0].1), (&w[1].0, w[1].1)) == Ordering::Less)
    }

    /// Wherever entries are put into a list, in ones or many at once, each gets a rank that stands
    /// between its neighbours whatever id is behind it, and no other entry's rank changes.
    #[test]
    fn an_entry_always_finds_a_rank_between_its_neighbours() {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        for round in 0..300 {
            let mut list: Vec<(Rank, Uuid)> = Vec::new();
            for _ in 0..40 {
                // Two neighbours of one rank too, as two branches that each add at one place leave them.
                if !list.is_empty() && rng.below(4) == 0 {
                    let (rank, id) = (list[rng.below(list.len())].0.clone(), rng.id());
                    let at = list.partition_point(|(r, i)| before((r, *i), (&rank, id)) == Ordering::Less);
                    if list.get(at).is_none_or(|(r, i)| (r, *i) != (&rank, id)) {
                        list.insert(at, (rank, id));
                    }
                    continue;
                }
                let at = rng.below(list.len() + 1);
                let ids: Vec<Uuid> = (0..1 + rng.below(5)).map(|_| rng.id()).collect();
                let low = at.checked_sub(1).and_then(|i| list.get(i)).cloned();
                let high = list.get(at).cloned();
                let ends = |e: &Option<(Rank, Uuid)>| e.clone();
                let (l, h) = (ends(&low), ends(&high));
                let found = spread(l.as_ref().map(|(r, i)| (r, *i)), h.as_ref().map(|(r, i)| (r, *i)), &ids);
                let Some(ranks) = found else {
                    // Only where the ids themselves leave no room: the higher entry goes on from the
                    // lower with nothing but zeros.
                    let (l, h) = (l.unwrap(), h.unwrap());
                    let (l, h) = (key(&l.0, l.1), key(&h.0, h.1));
                    assert!(h.starts_with(&l) && h[l.len()..].iter().all(|b| *b == 0), "round {round}: {l:x?} {h:x?}");
                    continue;
                };
                for rank in &ranks {
                    for id in [LEAST, MOST] {
                        assert!(low.iter().all(|(r, i)| before((r, *i), (rank, id)) == Ordering::Less), "round {round}");
                        assert!(high.iter().all(|(r, i)| before((rank, id), (r, *i)) == Ordering::Less), "round {round}");
                    }
                }
                list.splice(at..at, ranks.into_iter().zip(ids));
                assert!(sorted(&list), "round {round}: {list:?}");
            }
        }
    }

    /// A list that only grows at its end or its start keeps ranks of four bytes, and one that is
    /// always filled in one place ranks that grow by a byte for several entries, until none is left
    /// within the limit.
    #[test]
    fn ranks_stay_short_and_end_at_the_limit() {
        let id = |n: u32| Digest::of("entry").with(&n.to_be_bytes()).id();
        let ids: Vec<Uuid> = (0..3000).map(id).collect();
        for ranks in [spread(None, None, &ids).unwrap(), spread(None, Some((&Rank::at(0), id(9999))), &ids).unwrap()] {
            assert!(ranks.iter().all(|r| r.bytes().len() == 4));
        }
        let (low, mut high) = ((Rank::at(0), id(1)), (Rank::at(1), id(2)));
        let mut put = 0;
        while let Some(ranks) = spread(Some((&low.0, low.1)), Some((&high.0, high.1)), &[id(3 + put)]) {
            put += 1;
            let length = ranks[0].bytes().len();
            assert!(length <= 24 + put as usize / 5, "{put}: {length}");
            high = (ranks[0].clone(), id(2 + put));
        }
        assert!(high.0.bytes().len() <= MAX_RANK && high.0.bytes().len() > MAX_RANK - 24, "{}", high.0.bytes().len());
        assert_eq!(Rank::new(&[1; MAX_RANK]).map(|r| r.bytes().len()), Some(MAX_RANK));
        assert_eq!(Rank::new(&[1; MAX_RANK + 1]), None);
    }

    /// Ranks of one content are one rank, short or long, and a list without a rule, or with two, is
    /// decided as a whole.
    #[test]
    fn ranks_and_rules_read_as_they_were_given() {
        for length in [0, 1, 4, 7, 8, 40] {
            let bytes: Vec<u8> = (0..length).map(|b| b + 1).collect();
            assert_eq!(Rank::new(&bytes).unwrap().bytes(), bytes);
            assert_eq!(Rank::new(&bytes), Rank::new(&bytes));
        }
        assert_eq!(Rank::none(), Rank::new(&[]).unwrap());
        let list = |n| PropId::new(1, n);
        let given = [(list(0), ListRule::Additions), (list(1), ListRule::NoOrder), (list(0), ListRule::NoOrder), (list(1), ListRule::NoOrder)];
        let rules = ListRules::new(given, [ClassId::new(1, 0)], [Inside { by: list(2), held_in: list(1) }]);
        assert_eq!([0, 1, 2].map(|n| rules.of(list(n))), [ListRule::Whole, ListRule::NoOrder, ListRule::Whole]);
        assert!(rules.given(list(0)) && !rules.given(list(2)) && !rules.is_empty() && ListRules::default().is_empty());
        assert!(rules.is_leaf(ClassId::new(1, 0)) && !rules.is_leaf(ClassId::new(1, 1)));
        let named = |held_in| rules.named_inside(held_in).collect::<Vec<_>>();
        assert_eq!((named(Some(list(1))), named(Some(list(0))), named(None)), (vec![list(2)], vec![], vec![list(2)]));
    }
}
