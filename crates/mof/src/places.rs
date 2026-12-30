use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use crate::id::Uuid;
use crate::meta::{ClassId, PropId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListRule {
    Additions,
    NoOrder,
    Whole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inside {
    pub by: PropId,
    pub held_in: PropId,
}

#[derive(Debug, Clone, Default)]
pub struct ListRules {
    rules: HashMap<PropId, ListRule>,
    leaves: HashSet<ClassId>,
    inside: Vec<Inside>,
    shared: Vec<(PropId, PropId)>,
}

impl ListRules {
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

    #[must_use]
    pub fn sharing(mut self, shared: impl IntoIterator<Item = (PropId, PropId)>) -> ListRules {
        self.shared.extend(shared);
        for list in self.shared.iter().flat_map(|(list, with)| [list, with]) {
            self.rules.insert(*list, ListRule::Whole);
        }
        self
    }

    pub fn of(&self, list: PropId) -> ListRule {
        self.rules.get(&list).copied().unwrap_or(ListRule::Whole)
    }

    pub fn given(&self, list: PropId) -> bool {
        self.rules.contains_key(&list)
    }

    pub fn marked_as(&self, list: PropId) -> PropId {
        self.shared.iter().find(|(shares, _)| *shares == list).map_or(list, |(_, with)| *with)
    }

    pub(crate) fn marked_with(&self, list: PropId) -> impl Iterator<Item = PropId> + '_ {
        std::iter::once(list).chain(self.shared.iter().filter(move |(_, with)| *with == list).map(|(shares, _)| *shares))
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn is_leaf(&self, class: ClassId) -> bool {
        self.leaves.contains(&class)
    }

    pub(crate) fn named_inside(&self, held_in: Option<PropId>) -> impl Iterator<Item = PropId> + '_ {
        self.inside.iter().filter(move |i| held_in.is_none_or(|list| list == i.held_in)).map(|i| i.by)
    }
}

pub const MAX_RANK: usize = 4096;

const SHORT: usize = 7;

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Rank(Held);

#[derive(Clone, PartialEq, Eq, Hash)]
enum Held {
    Short(u8, [u8; SHORT]),
    Long(Arc<[u8]>),
}

impl Rank {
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

    pub fn none() -> Rank {
        Rank(Held::Short(0, [0; SHORT]))
    }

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

pub fn before((a, a_id): (&Rank, Uuid), (b, b_id): (&Rank, Uuid)) -> Ordering {
    let (a, b) = (a.bytes(), b.bytes());
    if a.len() == b.len() {
        return a.cmp(b).then_with(|| a_id.cmp(&b_id));
    }
    a.iter().chain(&a_id.0).cmp(b.iter().chain(&b_id.0))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Mark(pub [u8; 16]);

impl fmt::Debug for Mark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

const FIRST: u32 = 0x8000_0000;

fn key(rank: &Rank, id: Uuid) -> Vec<u8> {
    let mut key = Vec::with_capacity(rank.bytes().len() + id.0.len());
    key.extend_from_slice(rank.bytes());
    key.extend_from_slice(&id.0);
    key
}

fn first(key: &[u8]) -> u32 {
    let mut bytes = [0; 4];
    for (into, byte) in bytes.iter_mut().zip(key) {
        *into = *byte;
    }
    u32::from_be_bytes(bytes)
}

fn above(low: &[u8], from: usize) -> Vec<u8> {
    match low.iter().enumerate().skip(from).find(|(_, b)| **b < u8::MAX) {
        Some((at, b)) => low.iter().take(at).copied().chain([b + (u8::MAX - b).div_ceil(2)]).collect(),
        None => low.iter().copied().chain([0x80]).collect(),
    }
}

fn below(high: &[u8], from: usize) -> Option<Vec<u8>> {
    let (at, b) = high.iter().enumerate().skip(from).find(|(_, b)| **b > 0)?;
    Some(high.iter().take(at).copied().chain([b / 2]).collect())
}

fn between(low: Option<&[u8]>, high: Option<&[u8]>) -> Option<Rank> {
    let bytes = match (low, high) {
        (None, None) => return Some(Rank::from_first(FIRST)),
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

pub(crate) fn spread(low: Option<(&Rank, Uuid)>, high: Option<(&Rank, Uuid)>, ids: &[Uuid]) -> Option<Vec<Rank>> {
    let of = |end: Option<(&Rank, Uuid)>| end.map(|(rank, id)| key(rank, id));
    let (mut low, mut high) = (of(low), of(high));
    if high.is_none() {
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

    #[test]
    fn an_entry_always_finds_a_rank_between_its_neighbours() {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        for round in 0..300 {
            let mut list: Vec<(Rank, Uuid)> = Vec::new();
            for _ in 0..40 {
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
