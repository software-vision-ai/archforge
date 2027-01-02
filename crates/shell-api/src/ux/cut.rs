use std::cell::OnceCell;
use std::ops::Range;

use crate::search::joins;

const DOTS: &str = "…";
const TRIES: usize = 12;

type Runs = Vec<Range<usize>>;

struct Name<'a> {
    said: &'a str,
    letters: Runs,
    upto: Vec<f32>,
    dots: f32,
    beside: &'a [&'a str],
    least: OnceCell<Runs>,
}

fn letters(said: &str) -> Runs {
    let mut starts: Vec<usize> = Vec::new();
    let mut before = None;
    for (at, letter) in said.char_indices() {
        if at == 0 || !joins(before, letter) {
            starts.push(at);
        }
        before = Some(letter);
    }
    starts.iter().zip(starts.iter().skip(1).chain([&said.len()])).map(|(start, end)| *start..*end).collect()
}

fn joined(mut runs: Runs) -> Runs {
    runs.sort_by_key(|run| run.start);
    let mut joined: Runs = Vec::with_capacity(runs.len());
    for run in runs {
        match joined.last_mut().filter(|last| last.end >= run.start) {
            Some(last) => last.end = last.end.max(run.end),
            None => joined.push(run),
        }
    }
    joined
}

fn with(runs: &[Range<usize>], more: Range<usize>) -> Runs {
    joined(runs.iter().cloned().chain([more]).collect())
}

fn gaps(runs: &[Range<usize>]) -> Runs {
    runs.iter().zip(runs.iter().skip(1)).map(|(before, after)| before.end..after.start).collect()
}

fn reads_like(shown: &[&str], other: &str) -> bool {
    let [first, between @ .., last] = shown else { return shown == [other] };
    let inner = other.as_bytes().strip_prefix(first.as_bytes()).and_then(|rest| rest.strip_suffix(last.as_bytes()));
    let after = |left: &mut &[u8], run: &&str| {
        let at = left.windows(run.len()).position(|there| there == run.as_bytes())?;
        *left = left.get(at + run.len()..)?;
        Some(())
    };
    inner.is_some_and(|mut left| between.iter().all(|run| after(&mut left, run).is_some()))
}

impl<'a> Name<'a> {
    fn new(said: &'a str, beside: &'a [&'a str], dots: f32, width: impl Fn(&str) -> f32) -> Name<'a> {
        let letters = letters(said);
        let mut upto = vec![0.0];
        let mut so_far = 0.0;
        for letter in &letters {
            so_far += said.get(letter.clone()).map_or(0.0, &width);
            upto.push(so_far);
        }
        Name { said, letters, upto, dots, beside, least: OnceCell::new() }
    }

    fn size(&self, runs: &[Range<usize>]) -> f32 {
        let at = |i: usize| self.upto.get(i).copied().unwrap_or_default();
        runs.iter().map(|run| at(run.end) - at(run.start)).sum::<f32>() + self.dots * runs.len().saturating_sub(1) as f32
    }

    fn shown(&self, runs: &[Range<usize>]) -> Vec<&'a str> {
        let at = |i: usize| self.letters.get(i).map_or(self.said.len(), |letter| letter.start);
        runs.iter().filter_map(|run| self.said.get(at(run.start)..at(run.end))).collect()
    }

    fn ends(&self) -> Runs {
        let count = self.letters.len();
        joined(vec![0..count.min(1), count.saturating_sub(1)..count])
    }

    fn differs(&self, other: &str) -> [usize; 2] {
        let (own, theirs) = (self.said.as_bytes(), other.as_bytes());
        let same = |pairs: &mut dyn Iterator<Item = (&u8, &u8)>| pairs.take_while(|(own, theirs)| own == theirs).count();
        let from_start = same(&mut own.iter().zip(theirs));
        let to_end = own.len() - same(&mut own.iter().rev().zip(theirs.iter().rev()));
        let first = self.letters.partition_point(|letter| letter.end <= from_start).min(self.letters.len().saturating_sub(1));
        [first, self.letters.partition_point(|letter| letter.start < to_end).saturating_sub(1)]
    }

    fn least(&self) -> &Runs {
        self.least.get_or_init(|| {
            let count = self.letters.len();
            let mut runs = self.ends();
            let shown = self.shown(&runs);
            let mut alike: Vec<([usize; 2], &str)> =
                self.beside.iter().filter(|other| reads_like(&shown, other)).map(|other| (self.differs(other), *other)).collect();
            while !alike.is_empty() {
                let mut asked = vec![0_usize; count];
                let hidden = gaps(&runs);
                for ([first, last], _) in &alike {
                    let near = |by: usize| [first.checked_sub(by), first.checked_add(by), last.checked_sub(by), last.checked_add(by)];
                    let next = (0..count).flat_map(near).flatten().find(|at| hidden.iter().any(|gap| gap.contains(at)));
                    next.and_then(|at| asked.get_mut(at)).into_iter().for_each(|n| *n += 1);
                }
                let most = asked.iter().copied().max().unwrap_or_default();
                let Some(at) = asked.iter().position(|n| *n == most && most > 0) else { break };
                runs = with(&runs, at..at + 1);
                let shown = self.shown(&runs);
                alike.retain(|(_, other)| reads_like(&shown, other));
            }
            runs
        })
    }

    fn grown(&self, mut runs: Runs, room: f32) -> Runs {
        let wide = |gap: &Range<usize>| self.size(std::slice::from_ref(gap));
        while let hidden = gaps(&runs)
            && hidden.len() > 1
            && let Some(least) = hidden.into_iter().min_by(|one, other| wide(one).total_cmp(&wide(other)))
            && let more = with(&runs, least)
            && self.size(&more) <= room * 0.75
        {
            runs = more;
        }
        let last = runs.len().saturating_sub(1);
        let wider = |by: usize| {
            let wider = |(i, run): (usize, &Range<usize>)| {
                let start = if i > 0 { run.start.saturating_sub(by) } else { run.start };
                start..if i < last { (run.end + by).min(self.letters.len()) } else { run.end }
            };
            joined(runs.iter().enumerate().map(wider).collect())
        };
        let (mut by, mut over) = (0, self.letters.len());
        while by + 1 < over {
            let half = by.midpoint(over);
            if self.size(&wider(half)) <= room { by = half } else { over = half }
        }
        let mut wide = wider(by);
        for at in gaps(&wide).into_iter().flat_map(|gap| [gap.start, gap.end.saturating_sub(1)]) {
            let more = with(&wide, at..at + 1);
            if self.size(&more) <= room {
                wide = more;
            }
        }
        wide
    }

    fn within(&self, room: f32) -> String {
        let plain = self.grown(self.ends(), room);
        let told = Some(self.least()).filter(|least| self.size(least) <= room).map(|least| self.grown(least.clone(), room));
        let shown = self.shown(&plain);
        let alike = || self.beside.iter().any(|other| reads_like(&shown, other));
        match told.filter(|told| told.len() <= 2 || alike()) {
            Some(told) => self.shown(&told).join(DOTS),
            None => shown.join(DOTS),
        }
    }
}

fn shared(sizes: &[(f32, f32)], room: f32) -> Vec<f32> {
    let each = |most: f32, (least, whole): (f32, f32)| most.max(least).min(whole);
    let taken = |most: f32| sizes.iter().map(|size| each(most, *size)).sum::<f32>();
    let (mut low, mut high) = (0.0, sizes.iter().map(|(_, whole)| *whole).fold(0.0, f32::max));
    for _ in 0..24 {
        let most = (low + high) / 2.0;
        if taken(most) <= room { low = most } else { high = most }
    }
    sizes.iter().map(|size| each(low, *size)).collect()
}

pub fn cut_around<'a, S: AsRef<str>>(
    parts: &'a [S],
    sep: &str,
    telling: impl FnOnce() -> Vec<usize>,
    beside: impl Fn(usize) -> Vec<&'a str>,
    room: f32,
    readable: f32,
    width: impl Fn(&str) -> f32,
) -> (String, bool) {
    let parts: Vec<&str> = parts.iter().map(AsRef::as_ref).collect();
    let Some(last) = parts.len().checked_sub(1) else { return (String::new(), false) };
    let (between, dots) = (width(sep), width(DOTS));
    let wide: Vec<f32> = parts.iter().map(|part| width(part)).collect();
    let whole = parts.join(sep);
    if wide.iter().sum::<f32>() + between * last as f32 <= room && width(&whole) <= room {
        return (whole, false);
    }
    let others: Vec<OnceCell<Vec<&str>>> = vec![OnceCell::new(); parts.len()];
    let cuts: Vec<OnceCell<Name>> = parts.iter().map(|_| OnceCell::new()).collect();
    let name = |i: usize| {
        let (cut, part, others) = (cuts.get(i)?, parts.get(i)?, others.get(i)?);
        Some(cut.get_or_init(|| Name::new(part, others.get_or_init(|| beside(i)), dots, &width)))
    };
    let wide = |i: usize| wide.get(i).copied().unwrap_or_default();
    let least = |i: usize| name(i).map_or(0.0, |name| name.size(name.least())).min(wide(i));
    let eased = |i: usize| if wide(i) <= readable { wide(i) } else { least(i).max(readable) };
    let around = |shown: &[usize]| {
        let hidden = (0..last).filter(|i| !shown.contains(i) && (*i == 0 || shown.contains(&(i - 1)))).count();
        hidden as f32 * dots + between * (shown.len() + hidden).saturating_sub(1) as f32
    };

    let telling = telling();
    let (mut shown, quiet): (Vec<usize>, Vec<usize>) = (0..parts.len()).partition(|i| *i == last || telling.contains(i));
    let taken = |shown: &[usize], each: &dyn Fn(usize) -> f32| around(shown) + shown.iter().map(|i| each(*i)).sum::<f32>();
    let mut cut = None;
    if taken(&shown, &wide) <= room {
        for i in quiet.into_iter().rev() {
            let more = [shown.as_slice(), &[i]].concat();
            if taken(&more, &wide) <= room {
                shown = more;
                continue;
            }
            if taken(&more, &|at| if at == i { eased(at) } else { wide(at) }) <= room {
                (shown, cut) = (more, Some(i));
            }
            break;
        }
    }
    shown.sort_unstable();
    let owner_cut = |i: usize| if cut == Some(i) { eased(i) } else { wide(i) };
    let owners_cut = |i: usize| if i == last { wide(i) } else { eased(i) };
    let ways: [&dyn Fn(usize) -> f32; 3] = [&owner_cut, &owners_cut, &least];
    let way = ways.into_iter().find(|way| taken(&shown, *way) <= room);
    let bounds: Vec<(f32, f32)> = shown.iter().map(|i| (way.map_or(0.0, |way| way(*i)), wide(*i))).collect();

    let mut left = room - around(&shown);
    let mut text = String::new();
    for _ in 0..TRIES {
        let mut each = shared(&bounds, left).into_iter();
        let mut said: Vec<String> = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            if shown.contains(&i) {
                let most = each.next().unwrap_or_default();
                let cut = name(i).filter(|_| most < wide(i)).map(|name| name.within(most));
                said.push(cut.unwrap_or_else(|| (*part).to_string()));
            } else if i == 0 || shown.contains(&(i - 1)) {
                said.push(DOTS.to_string());
            }
        }
        text = said.join(sep);
        let over = width(&text) - room;
        if over <= 0.0 {
            break;
        }
        left -= over.max(0.5);
    }
    (text, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(text: &str) -> f32 {
        text.chars().count() as f32
    }

    fn beside<'a>(rows: &'a [Vec<&'a str>], row: usize, part: usize) -> Vec<&'a str> {
        let (own, below) = (rows[row][part], &rows[row][part + 1..]);
        let there = |other: &'a Vec<&'a str>| {
            let at = other.len().checked_sub(below.len())?;
            (other[at..] == *below).then(|| at.checked_sub(1).map_or("", |at| other[at]))
        };
        rows.iter().filter_map(there).filter(|name| *name != own).collect()
    }

    fn cut(rows: &[Vec<&str>], row: usize, room: usize, readable: usize) -> String {
        let beside = |part: usize| beside(rows, row, part);
        let telling = || (0..rows[row].len()).filter(|part| !beside(*part).is_empty()).collect();
        let (shown, cut) = cut_around(&rows[row], "/", telling, beside, room as f32, readable as f32, wide);
        assert!(cut == (shown != rows[row].join("/")) || wide(&shown) > room as f32, "{shown} in {room}");
        shown
    }

    fn paths<'a>(rows: &[&'a str]) -> Vec<Vec<&'a str>> {
        rows.iter().map(|row| row.split('/').collect()).collect()
    }

    #[test]
    fn a_path_keeps_its_end_and_as_much_of_its_owners_as_can_be_read() {
        let rows = paths(&["Shop/North/Services/Front/Kiosk"]);
        for (room, shown) in [
            (31, "Shop/North/Services/Front/Kiosk"),
            (30, "…/North/Services/Front/Kiosk"),
            (24, "…/Services/Front/Kiosk"),
            (21, "…/Ser…ces/Front/Kiosk"),
            (17, "…/Front/Kiosk"),
            (12, "…/Kiosk"),
            (5, "…/K…k"),
            (0, "…/K…k"),
        ] {
            assert_eq!(cut(&rows, 0, room, 7), shown, "{room}");
        }
        let rows = paths(&["Returns and reservations of the town/Desk"]);
        for (room, shown) in [(40, "Returns and reser…tions of the town/Desk"), (24, "Returns a… the town/Desk"), (12, "…/Desk")] {
            assert_eq!(cut(&rows, 0, room, 10), shown, "{room}");
        }
        assert_eq!(cut_around(&["Kiosk"], "/", Vec::new, |_| Vec::new(), 4.0, 9.0, wide), ("Ki…k".into(), true));
        assert_eq!(cut_around::<&str>(&[], "/", Vec::new, |_| Vec::new(), 0.0, 9.0, wide), (String::new(), false));
        let joins = |t: &str| wide(t) + if t.contains('/') { 1.0 } else { 0.0 };
        assert_eq!(
            cut_around(&["Shop", "Kiosk"], "/", || vec![0], |_| vec!["Inn"], 10.0, 9.0, joins),
            ("Shop/Ki…k".into(), true),
            "measured as a whole"
        );
        let marks = "か\u{3099}か\u{3099}か\u{3099}か\u{3099}";
        assert_eq!(cut(&paths(&[marks]), 0, 6, 9), "か\u{3099}…か\u{3099}", "no letter is cut from its mark");
    }

    #[test]
    fn what_tells_a_path_from_another_stays() {
        let rows = paths(&["Shop/North/Services/Front/Kiosk", "Shop/South/Services/Front/Kiosk"]);
        for (room, shown) in
            [(30, "…/North/Services/Front/Kiosk"), (27, "…/North/Ser…ces/Front/Kiosk"), (21, "…/North/…/Front/Kiosk"), (13, "…/No…h/…/Ki…k")]
        {
            assert_eq!(cut(&rows, 0, room, 7), shown, "{room}");
        }
        let kiosks: Vec<String> = (1..=12).map(|n| format!("Self-service kiosk {n} for returning books")).collect();
        let kiosks: Vec<Vec<&str>> = kiosks.iter().map(|name| vec![name.as_str()]).collect();
        assert_eq!(cut(&kiosks, 0, 24, 9), "Self-s…iosk 1 for …books");
        assert_eq!(cut(&kiosks, 10, 24, 9), "Self-s…iosk 11 for…books");
        assert_eq!(cut(&kiosks, 10, 30, 9), "Self-se…kiosk 11 for r…g books");
        let wings = paths(&["Registration of visitors, north wing", "Registration of visitors, south wing", "Registration of visitors"]);
        assert_eq!(cut(&wings, 0, 20, 9), "Regis…rs, north wing");
        assert_eq!(cut(&wings, 2, 20, 9), "Registrati… visitors");
    }

    struct Numbers(u64);

    impl Numbers {
        fn under(&mut self, n: usize) -> usize {
            self.0 = self.0.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
            (self.0 >> 33) as usize % n
        }

        fn one<'a>(&mut self, of: &[&'a str]) -> &'a str {
            of[self.under(of.len())]
        }

        fn name(&mut self) -> String {
            const PIECES: [&str; 10] = ["Self-service kiosk", "Returns desk", "a", "b", "ab", "1", "11", "12", "north", "south"];
            (0..=self.under(4)).map(|_| self.one(&PIECES)).collect::<Vec<&str>>().join(self.one(&["", " "]))
        }
    }

    fn needs(rows: &[Vec<&str>], row: usize) -> f32 {
        let last = rows[row].len() - 1;
        let (mut needs, mut hidden) = (0.0, false);
        for (i, part) in rows[row].iter().enumerate() {
            let others = beside(rows, row, i);
            if i == last || !others.is_empty() {
                let name = Name::new(part, &others, 1.0, wide);
                needs += name.size(name.least()) + 1.0;
                hidden = false;
            } else if !std::mem::replace(&mut hidden, true) {
                needs += 2.0;
            }
        }
        needs - 1.0
    }

    #[test]
    fn no_two_paths_read_the_same_where_what_tells_them_apart_has_room() {
        let mut told = 0;
        for seed in 0..4_000 {
            let mut n = Numbers(seed);
            let names: Vec<String> = (0..6).map(|_| n.name()).collect();
            let mut rows: Vec<Vec<&str>> = (0..10).map(|_| (0..=n.under(4)).map(|_| names[n.under(6)].as_str()).collect()).collect();
            rows.sort();
            rows.dedup();
            let (room, readable) = (4 + n.under(60), 2 + n.under(14));
            let shown: Vec<String> = (0..rows.len()).map(|row| cut(&rows, row, room, readable)).collect();
            let fits: Vec<bool> = (0..rows.len()).map(|row| needs(&rows, row) <= room as f32).collect();
            for (one, text) in shown.iter().enumerate() {
                assert!(!fits[one] || wide(text) <= room as f32, "{seed}: {text} is wider than {room}");
                for other in 0..one {
                    let same = shown[other] == *text;
                    assert!(!(same && fits[one] && fits[other]), "{seed}: {:?} and {:?} read {text} in {room}", rows[one], rows[other]);
                    told += usize::from(fits[one] && fits[other] && text.contains('…'));
                }
            }
        }
        assert!(told > 20_000, "{told} told apart");
    }
}
