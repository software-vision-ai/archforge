//! What stands beside a name in the search ([`Detail`]), cut to the room of its row so that rows of one
//! name are told apart (AR-1071).
//!
//! What is compared is what is drawn: a text given here fits its row, each `…` in it stands for what is left
//! out, and one that could be read as another row of the name ([`ux::may_be`]) is only taken where the room
//! holds none that could not.

use std::ops::Range;

use crate::home_search::joins;
use crate::notation_ui::Detail;
use crate::ux;

/// A letter of a name on the way with the marks that join it, or what stands between two names.
struct Unit<'a> {
    text: &'a str,
    /// The first and the last name it belongs to: one for a letter, two for what is between them.
    names: (usize, usize),
}

/// The way of a [`Detail`], letter by letter.
struct Way<'a> {
    detail: &'a Detail,
    units: Vec<Unit<'a>>,
    /// Where the letters of each name are.
    names: Vec<Range<usize>>,
}

/// `detail` as its row shows it: whole where it `fits`; else with the last names on its way, `… › Loans ›
/// East branch`; else, where rows of the same name (`others`) could be read so too, with the names in which it
/// differs from them, `… › East branch › … › Counter`; and where those are too long themselves, with the part
/// of them that differs, `…relationship North`. What it is goes last of all, as the row's icon says it.
pub(crate) fn shown<'a>(detail: &'a Detail, others: impl Iterator<Item = &'a Detail>, fits: impl Fn(&str) -> bool) -> String {
    let whole = detail.text();
    if detail.way.is_empty() || fits(&whole) {
        return whole;
    }
    let way = Way::new(detail);
    let mut others: Vec<Way<'_>> = others.filter(|other| other.text() != whole).map(Way::new).collect();
    // Told apart from no more of them than the text would be taken for, or in whose telling word it is cut,
    // so it says as much else as it can.
    let mut apart: Vec<Way<'_>> = Vec::new();
    let mut told = None;
    loop {
        let Some(Cut { text, kept }) = way.cut(&apart, &fits) else { return whole };
        let clear = !others.iter().chain(&apart).any(|other| other.may_be(&text));
        let next = others.iter().position(|other| other.may_be(&text) || way.cuts_into(&kept, &way.word(&way.differs(other))));
        match next {
            Some(next) => apart.push(others.swap_remove(next)),
            None => return if clear { text } else { told.unwrap_or(text) },
        }
        if clear {
            told.get_or_insert(text);
        }
    }
}

/// What a row shows of a [`Way`]: its text, and which of its units are in it.
struct Cut {
    text: String,
    kept: Vec<bool>,
}

/// The most of `count` steps that `fits`, with how many those are; none where not even the first, of no
/// step, does.
fn most(count: usize, cut: impl Fn(usize) -> Cut, fits: impl Fn(&str) -> bool) -> Option<(usize, Cut)> {
    // Doubled from the first, so nothing much longer than the room is ever laid out.
    let mut high = 1;
    while high <= count && fits(&cut(high).text) {
        high *= 2;
    }
    let mut low = high / 2;
    high = high.min(count + 1);
    while high - low > 1 {
        let middle = usize::midpoint(low, high);
        if fits(&cut(middle).text) { low = middle } else { high = middle }
    }
    Some((low, cut(low))).filter(|(_, cut)| fits(&cut.text))
}

impl<'a> Way<'a> {
    fn new(detail: &'a Detail) -> Self {
        let mut way = Self { detail, units: Vec::new(), names: Vec::new() };
        for (at, name) in detail.way.iter().enumerate() {
            if at > 0 {
                way.units.push(Unit { text: detail.sep, names: (at - 1, at) });
            }
            let start = way.units.len();
            let mut from = 0;
            let mut before = None;
            for (next, c) in name.char_indices() {
                if next > from && (c.is_ascii() || !joins(before, c)) {
                    way.units.extend(name.get(from..next).map(|text| Unit { text, names: (at, at) }));
                    from = next;
                }
                before = Some(c);
            }
            way.units.extend(name.get(from..).filter(|text| !text.is_empty()).map(|text| Unit { text, names: (at, at) }));
            way.names.push(start..way.units.len());
        }
        way
    }

    /// Whether `shown`, with or without the word for what it is, could be this one cut.
    fn may_be(&self, shown: &str) -> bool {
        ux::may_be(shown, &self.detail.text()) || ux::may_be(shown, &self.detail.way.join(self.detail.sep))
    }

    /// The letters by which it is told from `other`: in the last name that is not the same in both, the
    /// first letter that is not, or, where the one name is a part of the other, the place where that goes on
    /// and this does not. Where every name of it is the end of `other`, it starts where `other` does not.
    fn differs(&self, other: &Way<'_>) -> Range<usize> {
        let shared = self.detail.way.iter().rev().zip(other.detail.way.iter().rev()).take_while(|(mine, its)| mine == its).count();
        let name = |way: &Way<'_>| way.names.len().checked_sub(shared + 1).and_then(|at| way.names.get(at).cloned());
        let Some(mine) = name(self) else { return 0..self.units.len().min(1) };
        let its = name(other).unwrap_or(0..0);
        let same = |(a, b): &(&Unit<'_>, &Unit<'_>)| a.text == b.text;
        let (letters, others) = (&self.units[mine.clone()], &other.units[its]);
        let first = letters.iter().zip(others).take_while(same).count();
        let last = letters[first..].iter().rev().zip(others[first..].iter().rev()).take_while(same).count();
        let at = mine.start + first;
        if first + last < letters.len() { at..at + 1 } else { at.saturating_sub(1)..(at + 1).min(self.units.len()) }
    }

    /// The word a mark ([`Self::differs`]) stands in, or the mark where that is no letter.
    fn word(&self, mark: &Range<usize>) -> Range<usize> {
        let letter = |at: usize| self.units.get(at).is_some_and(|unit| unit.names.0 == unit.names.1 && unit.text.starts_with(char::is_alphanumeric));
        let start = (0..mark.start).rev().take_while(|at| letter(*at) && letter(at + 1)).last().unwrap_or(mark.start);
        let end = (mark.end..self.units.len()).take_while(|at| letter(*at) && letter(at - 1)).last().map_or(mark.end, |at| at + 1);
        start..end
    }

    /// Whether a cut that `kept` those units shows a part of `word` and not the rest.
    fn cuts_into(&self, kept: &[bool], word: &Range<usize>) -> bool {
        let shown = kept[word.clone()].iter().filter(|kept| **kept).count();
        shown > 0 && shown < word.len()
    }

    /// It with the units that are `kept`, a `…` for each run of the others, after what it is if `kind`.
    fn with(&self, kept: Vec<bool>, kind: bool) -> Cut {
        let (mut way, mut gap) = (String::new(), false);
        for (unit, kept) in self.units.iter().zip(&kept) {
            if *kept {
                way.push_str(unit.text);
            } else if !gap {
                way.push('…');
            }
            gap = !kept;
        }
        Cut { text: if kind { self.detail.with(&way) } else { way }, kept }
    }

    /// It with the names `kept` whole, and what is before and after each.
    fn with_names(&self, kept: impl Fn(usize) -> bool) -> Cut {
        self.with(self.units.iter().map(|unit| kept(unit.names.0) || kept(unit.names.1)).collect(), true)
    }

    /// The best text that `fits` and could be none of those it is to be told `apart` from; else the one that
    /// could be the fewest of them.
    fn cut(&self, apart: &[Way<'_>], fits: impl Fn(&str) -> bool) -> Option<Cut> {
        let last = self.names.len() - 1;
        let marks: Vec<Range<usize>> = apart.iter().map(|other| self.differs(other)).collect();
        let telling = |at: usize| marks.iter().any(|mark| mark.clone().any(|unit| self.units[unit].names == (at, at)));
        let whole = |cut: Cut| Some(cut).filter(|cut| fits(&cut.text));
        // As many units of `order` as there is room for, the first `least` of them at least.
        let units = |order: &[usize], least: usize, kind: bool| {
            let first = |n: usize| {
                let mut kept = vec![false; self.units.len()];
                order.iter().take(n).for_each(|at| kept[*at] = true);
                self.with(kept, kind)
            };
            most(order.len(), first, &fits).filter(|(n, _)| *n >= least).map(|(_, cut)| cut)
        };
        let (order, words) = self.order(&marks);
        // From its start as far as it differs from each, or from there to its end: nothing left out between.
        let same = |(a, b): &(&Unit<'_>, &Unit<'_>)| a.text == b.text;
        let start = apart.iter().map(|other| self.units.iter().zip(&other.units).take_while(same).count()).max().unwrap_or(0) + 1;
        let end = apart.iter().map(|other| self.units.iter().rev().zip(other.units.iter().rev()).take_while(same).count()).max().unwrap_or(0) + 1;
        let forwards: Vec<usize> = (0..self.units.len()).collect();
        let backwards: Vec<usize> = (0..self.units.len()).rev().collect();
        let ways: [&dyn Fn() -> Option<Cut>; 11] = [
            &|| most(last, |n| self.with_names(|at| at + n > last), &fits).filter(|(n, _)| *n > 0).map(|(_, cut)| cut),
            &|| whole(self.with_names(|at| at == last || telling(at))),
            &|| whole(self.with_names(telling)).filter(|_| !marks.is_empty()),
            &|| units(&order, words, true),
            &|| units(&backwards, end, true),
            &|| units(&forwards, start, true),
            &|| units(&order, words, false),
            &|| units(&backwards, end, false),
            &|| units(&forwards, start, false),
            &|| units(&order, 0, true),
            &|| units(&order, 0, false),
        ];
        let mut best: Option<(usize, Cut)> = None;
        for cut in ways.iter().filter_map(|way| way()) {
            let alike = apart.iter().filter(|other| other.may_be(&cut.text)).count();
            if best.as_ref().is_none_or(|(least, _)| alike < *least) {
                best = Some((alike, cut));
            }
            if alike == 0 {
                break;
            }
        }
        best.map(|(_, cut)| cut)
    }

    /// The units in the order in which a row takes them as far as it has room: the letters that tell it
    /// apart (`marks`), the words they stand in and the rest of their names; with nothing to tell, its last
    /// name from its start. With how many of them hold those words.
    fn order(&self, marks: &[Range<usize>]) -> (Vec<usize>, usize) {
        let mut order: Vec<usize> = Vec::with_capacity(self.units.len());
        let mut taken = vec![false; self.units.len()];
        // One unit of each run in turn, so no name takes the room of another.
        let mut take = |runs: Vec<Vec<usize>>| {
            for n in 0..runs.iter().map(Vec::len).max().unwrap_or(0) {
                for at in runs.iter().filter_map(|run| run.get(n).copied()) {
                    if !std::mem::replace(&mut taken[at], true) {
                        order.push(at);
                    }
                }
            }
            order.len()
        };
        let around = |of: &Range<usize>, all: Range<usize>| -> Vec<usize> { (of.end..all.end).chain((all.start..of.start).rev()).collect() };
        take(marks.iter().map(|mark| mark.clone().collect()).collect());
        let words: Vec<Range<usize>> = marks.iter().map(|mark| self.word(mark)).collect();
        let least = take(marks.iter().zip(&words).map(|(mark, word)| around(mark, word.clone())).collect());
        // A name with what is before it, so one shown from its start is seen to start there.
        let name = |at: usize| self.names[at].start.saturating_sub(1)..self.names[at].end;
        take(words.iter().map(|word| around(word, name(self.units.get(word.start).map_or(0, |unit| unit.names.1)))).collect());
        if marks.is_empty() {
            take(vec![name(self.names.len() - 1).collect()]);
        }
        (order, least)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(way: &str) -> Detail {
        Detail { kind: "Actor".into(), way: way.split(" › ").map(str::to_string).collect(), sep: " › " }
    }

    /// What each of `rows`, all of one name, shows in `room` characters.
    fn drawn(rows: &[Detail], room: usize) -> Vec<String> {
        rows.iter().map(|row| shown(row, rows.iter(), |text| text.chars().count() <= room)).collect()
    }

    /// A path that has no room is cut at its front, and where rows of one name would then read the same, each
    /// shows the names it differs in from the others, and only then.
    #[test]
    fn paths_cut_alike_show_the_names_they_differ_in() {
        let show = |ways: &[&str], room: usize| drawn(&ways.iter().map(|way| actor(way)).collect::<Vec<_>>(), room);
        let (east, west) = ("Shop › Services › East › Hall › Counter", "Shop › Services › West › Hall › Counter");
        assert_eq!(show(&[east, west], 80), [format!("Actor · {east}"), format!("Actor · {west}")]);
        assert_eq!(show(&[east, west], 34), ["Actor · … › East › Hall › Counter", "Actor · … › West › Hall › Counter"]);
        assert_eq!(show(&[east, west], 30), ["Actor · … › East › … › Counter", "Actor · … › West › … › Counter"]);
        assert_eq!(show(&[east, west], 22), ["Actor · … › East › …", "Actor · … › West › …"]);
        assert_eq!(show(&[east], 28), ["Actor · … › Hall › Counter"], "nothing to tell apart");
        assert_eq!(show(&[east, "Shop › Services › West › Hall › Desk"], 28), ["Actor · … › Hall › Counter", "Actor · … › Hall › Desk"]);
        // Three, one of which differs from the others in two names, and one path that ends another.
        let three = show(&[east, west, "Bank › Services › East › Hall › Counter"], 38);
        assert_eq!(three, ["Actor · Shop › … › East › … › Counter", "Actor · … › West › Hall › Counter", "Actor · Bank › … › Counter"]);
        let ends = show(&["Services › East › Hall › Counter", east], 32);
        assert_eq!(ends, ["Actor · Services › … › Counter", "Actor · Shop › … › Counter"]);
    }

    /// Names too long for the row are shown by the part in which they differ, at their end, their start or in
    /// their middle, or by where one goes on and the other does not. One that nothing is like is cut at its end.
    #[test]
    fn names_too_long_show_the_part_they_differ_in() {
        let show = |names: [&str; 2], after: &str, room: usize| drawn(&names.map(|name| actor(&format!("Shop › {name}{after}"))), room);
        let ends = ["Customer relationship North", "Customer relationship South"];
        assert_eq!(show(ends, "", 28), ["Actor · … relationship North", "Actor · … relationship South"]);
        assert_eq!(show(ends, " › Counter", 28), ["Actor · …relationship North…", "Actor · …relationship South…"]);
        let starts = ["North customer relationship management", "South customer relationship management"];
        assert_eq!(show(starts, "", 28), ["Actor · … › North customer …", "Actor · … › South customer …"]);
        let middles = ["Customer relationship North management office", "Customer relationship South management office"];
        assert_eq!(show(middles, "", 28), ["Actor · …North management o…", "Actor · …South management o…"]);
        // Cut at its end each would show the "N" and the "S" already; the row has room for the word.
        let later = ["Branch centre North for loans", "Branch centre South for loans"];
        assert_eq!(show(later, "", 28), ["Actor · …tre North for loans", "Actor · …tre South for loans"]);
        let longer = ["Customer relationship management", "Customer relationship management office"];
        assert_eq!(show(longer, "", 24), ["Actor · …ship management", "Actor · …nagement office"]);
        // The accent goes with its letter, though it is a character of its own.
        for text in show(["Customer relationship cafe", "Customer relationship cafe\u{301}"], "", 15) {
            assert!(text.contains("cafe") && !text.contains("…\u{301}"), "{text}");
        }
        assert_eq!(drawn(&[actor("Shop › Customer relationship North")], 28), ["Actor · … › Customer relati…"]);
        // What it is gives way to the part that differs, as its icon says it.
        let nested = ends.map(|name| Detail { kind: "Association class".into(), way: vec![name.into()], sep: "::" });
        assert_eq!(drawn(&nested, 20), ["…relationship North", "…relationship South"].map(|t| t.replace('…', "… ")));
        assert_eq!(drawn(&nested, 28), ["Association class · …p North", "Association class · …p South"]);
    }

    /// Over paths made at random of words used again and again, in rooms from narrow to wide: what a row shows
    /// fits it, and no two rows of different paths show the same.
    #[test]
    fn no_two_paths_made_at_random_read_the_same() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut roll = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            usize::try_from(seed % n as u64).unwrap()
        };
        let words = ["North", "South", "Customer", "relationship", "service", "centre", "for", "Hamburg", "office", "Loans", "a"];
        for _ in 0..1500 {
            let base: Vec<Vec<usize>> = (0..=roll(5)).map(|_| (0..=roll(6)).map(|_| roll(words.len())).collect()).collect();
            // Two rows down to the narrowest room there is, and more of them where there is more.
            let count = 2 + roll(5);
            let rows: Vec<Detail> = (0..count)
                .map(|_| {
                    let mut way = base.clone();
                    for _ in 0..=roll(2) {
                        let name = roll(way.len());
                        let word = roll(way[name].len());
                        way[name][word] = roll(words.len());
                    }
                    if roll(6) == 0 && way.len() > 1 {
                        way.remove(0);
                    }
                    let way = way.iter().map(|name| name.iter().map(|word| words[*word]).collect::<Vec<_>>().join(" ")).collect();
                    Detail { kind: ["Actor", "Enumeration"][roll(2)].into(), way, sep: " › " }
                })
                .collect();
            for (rows, room) in [(&rows[..2], 18), (&rows[..2], 24), (&rows[..], 34), (&rows[..], 45), (&rows[..], 60)] {
                let all = drawn(rows, room);
                for (n, text) in all.iter().enumerate() {
                    assert!(text.chars().count() <= room, "{room}: {text}");
                    let alike = (0..n).find(|other| all[*other] == *text && rows[*other] != rows[n]);
                    assert_eq!(alike.map(|other| rows[other].text()), None, "{room}: {text}, {}", rows[n].text());
                }
            }
        }
    }
}
