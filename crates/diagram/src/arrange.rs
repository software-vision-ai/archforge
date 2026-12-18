//! Arrange a diagram: boxes in layers along their lines, the box a line starts at above the box it
//! ends at, each layer ordered so lines cross little; groups of boxes with no line between them
//! side by side, and boxes with no line at all in rows below. A diagram whose lines rank nothing,
//! a snapshot of objects and their links, is arranged as a graph instead ([`graph`]); its notation
//! says which ([`Layout`]). Pure geometry over sizes and lines; the command moves the nodes.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

mod graph;

pub use graph::graph;

/// How `diagram.arrange` places a diagram's boxes: its kind's notation says, by the diagram's type
/// ([`crate::Notation::layout`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    /// In layers along the lines ([`arrange`]), for lines that rank what they join.
    #[default]
    Layers,
    /// In a grid, the boxes a line joins near each other ([`graph`]), for lines that rank nothing,
    /// as the links between objects.
    Graph,
}

impl Layout {
    /// The top-left place of each box, by its index in `sizes`, laid out this way.
    pub fn arrange(self, sizes: &[(f64, f64)], lines: &[(usize, usize)]) -> Vec<(f64, f64)> {
        match self {
            Self::Layers => arrange(sizes, lines),
            Self::Graph => graph(sizes, lines),
        }
    }
}

/// The space between boxes in a layer, and between layers, where the lines run.
const GAP_X: f64 = 80.0;
const GAP_Y: f64 = 120.0;
/// The space between groups, and how wide a row of groups or lone boxes grows before it wraps.
const GAP_GROUP: f64 = 160.0;
const ROW: f64 = 2400.0;
/// Every place lands on this grid.
const SNAP: f64 = 20.0;
/// The ordering sweeps: enough to settle a diagram's layers, few enough to stay quick.
const SWEEPS: usize = 8;

/// The top-left place of each box, by its index in `sizes`, for boxes of `sizes` (width, height)
/// and lines `lines` between them (from, to); a line naming a box not there is left out. The
/// arrangement starts at (0, 0).
pub fn arrange(sizes: &[(f64, f64)], lines: &[(usize, usize)]) -> Vec<(f64, f64)> {
    arrange_until(sizes, lines, || false).unwrap_or_default()
}

/// [`arrange`], telling `stop` each unit of work just before it is done: a unit for each box, line
/// or entry a pass visits, puts in a list or moves, the sorts' included (`sorted`); none as soon
/// as `stop` says to stop. No pass is told in bulk before it runs, so a stop is heard before the
/// next unit of any of them.
pub fn arrange_until(sizes: &[(f64, f64)], lines: &[(usize, usize)], mut stop: impl FnMut() -> bool) -> Option<Vec<(f64, f64)>> {
    let stop = &mut stop;
    let n = sizes.len();
    let size = |i: usize| {
        let (w, h) = sizes[i];
        (if w.is_finite() { w.max(0.0) } else { 0.0 }, if h.is_finite() { h.max(0.0) } else { 0.0 })
    };
    let mut kept = BTreeSet::new();
    for &(a, b) in lines {
        tell(stop)?;
        if a != b && a < n && b < n {
            kept.insert((a, b));
        }
    }
    let lines = kept;
    let (mut near, mut seen): (Vec<BTreeSet<usize>>, Vec<bool>) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for _ in 0..n {
        tell(stop)?;
        near.push(BTreeSet::new());
        seen.push(false);
    }
    for (a, b) in &lines {
        tell(stop)?;
        near[*a].insert(*b);
        near[*b].insert(*a);
    }
    // The groups: boxes joined by lines, largest first; lone boxes apart.
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut lone: Vec<usize> = Vec::new();
    for start in 0..n {
        tell(stop)?;
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut group = vec![start];
        let mut queue = VecDeque::from([start]);
        while let Some(i) = queue.pop_front() {
            for &j in &near[i] {
                tell(stop)?;
                if !seen[j] {
                    seen[j] = true;
                    group.push(j);
                    queue.push_back(j);
                }
            }
        }
        if group.len() == 1 {
            lone.push(start);
        } else {
            groups.push(group);
        }
    }
    let groups = sorted(stop, groups, |g, h| h.len().cmp(&g.len()))?;
    // Each group's lines, sorted out once: a line joins two boxes of one group.
    let (mut group_of, mut out) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for _ in 0..n {
        tell(stop)?;
        group_of.push(usize::MAX);
        out.push((0.0, 0.0));
    }
    let mut inner: Vec<Vec<(usize, usize)>> = Vec::with_capacity(groups.len());
    for (g, group) in groups.iter().enumerate() {
        inner.push(Vec::new());
        for i in group {
            tell(stop)?;
            group_of[*i] = g;
        }
    }
    for (a, b) in &lines {
        tell(stop)?;
        if let Some(bucket) = inner.get_mut(group_of[*a]) {
            bucket.push((*a, *b));
        }
    }
    // Groups in rows, left to right; each laid out in layers.
    let (mut x, mut y, mut row_height) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (group, inner) in groups.iter().zip(&inner) {
        let (places, width, height) = layered(group, inner, &size, stop)?;
        if x > 0.0 && x + width > ROW {
            (x, y, row_height) = (0.0, y + row_height + GAP_GROUP, 0.0);
        }
        for (i, (px, py)) in places {
            tell(stop)?;
            out[i] = (x + px, y + py);
        }
        x += width + GAP_GROUP;
        row_height = row_height.max(height);
    }
    // Lone boxes in rows under the groups.
    let mut lx = 0.0_f64;
    let mut ly = if groups.is_empty() { 0.0 } else { y + row_height + GAP_GROUP };
    let mut lh = 0.0_f64;
    for i in lone {
        tell(stop)?;
        let (w, h) = size(i);
        if lx > 0.0 && lx + w > ROW {
            (lx, ly, lh) = (0.0, ly + lh + GAP_Y, 0.0);
        }
        out[i] = (lx, ly);
        lx += w + GAP_X;
        lh = lh.max(h);
    }
    let mut snapped = Vec::with_capacity(n);
    for (x, y) in out {
        tell(stop)?;
        snapped.push(((x / SNAP).round() * SNAP, (y / SNAP).round() * SNAP));
    }
    Some(snapped)
}

/// One group in layers: places relative to its top-left, and its width and height; none when
/// `stop` says to stop.
fn layered(
    group: &[usize],
    inner: &[(usize, usize)],
    size: &impl Fn(usize) -> (f64, f64),
    stop: &mut impl FnMut() -> bool,
) -> Option<(Vec<(usize, (f64, f64))>, f64, f64)> {
    // A line that closes a circle is read backwards, so the lines run one way.
    let acyclic = break_cycles(group, inner, stop)?;
    let mut into: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut out_of: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (a, b) in &acyclic {
        tell(stop)?;
        out_of.entry(*a).or_default().push(*b);
        into.entry(*b).or_default().push(*a);
    }
    // Layers: the longest way down from a box nothing points at.
    let mut layer: BTreeMap<usize, usize> = BTreeMap::new();
    let mut waiting: BTreeMap<usize, usize> = BTreeMap::new();
    let mut ready: VecDeque<usize> = VecDeque::new();
    for &i in group {
        tell(stop)?;
        let lines_in = lines_of(&into, i).len();
        waiting.insert(i, lines_in);
        if lines_in == 0 {
            ready.push_back(i);
        }
    }
    while let Some(i) = ready.pop_front() {
        tell(stop)?;
        let mut here = 0;
        for f in lines_of(&into, i) {
            tell(stop)?;
            if let Some(l) = layer.get(f) {
                here = here.max(l + 1);
            }
        }
        layer.insert(i, here);
        for j in lines_of(&out_of, i) {
            tell(stop)?;
            if let Some(w) = waiting.get_mut(j) {
                *w = w.saturating_sub(1);
                if *w == 0 {
                    ready.push_back(*j);
                }
            }
        }
    }
    let mut depth = 0;
    for i in group {
        tell(stop)?;
        depth = depth.max(layer.get(i).map_or(0, |l| l + 1));
    }
    let mut layers: Vec<Vec<usize>> = Vec::with_capacity(depth);
    for _ in 0..depth {
        tell(stop)?;
        layers.push(Vec::new());
    }
    for i in group {
        tell(stop)?;
        if let Some(row) = layers.get_mut(layer.get(i).copied().unwrap_or(0)) {
            row.push(*i);
        }
    }
    // Order each layer by where its neighbours stand in the layer above, then below, and again.
    let mut at: BTreeMap<usize, f64> = BTreeMap::new();
    for row in &layers {
        for (k, i) in row.iter().enumerate() {
            tell(stop)?;
            at.insert(*i, k as f64);
        }
    }
    for sweep in 0..SWEEPS {
        let down = sweep % 2 == 0;
        let them = if down { &into } else { &out_of };
        for step in 0..depth.saturating_sub(1) {
            let l = if down { step + 1 } else { depth - 2 - step };
            let mut keyed: Vec<(f64, usize)> = Vec::with_capacity(layers[l].len());
            for &i in &layers[l] {
                let (mut sum, mut marks) = (0.0, 0usize);
                for j in lines_of(them, i) {
                    tell(stop)?;
                    if let Some(mark) = at.get(j) {
                        (sum, marks) = (sum + mark, marks + 1);
                    }
                }
                tell(stop)?;
                keyed.push((if marks == 0 { at[&i] } else { sum / marks as f64 }, i));
            }
            let keyed = sorted(stop, keyed, |p, q| p.0.total_cmp(&q.0).then(at[&p.1].total_cmp(&at[&q.1])))?;
            layers[l].clear();
            for (k, (_, i)) in keyed.into_iter().enumerate() {
                tell(stop)?;
                layers[l].push(i);
                at.insert(i, k as f64);
            }
        }
    }
    // Places: each layer centred under the widest, layers one under the other.
    let (mut widths, mut width) = (Vec::with_capacity(depth), 0.0_f64);
    for row in &layers {
        let mut row_width = 0.0;
        for i in row {
            tell(stop)?;
            row_width += size(*i).0;
        }
        let row_width = row_width + GAP_X * row.len().saturating_sub(1) as f64;
        width = width.max(row_width);
        widths.push(row_width);
    }
    let mut places = Vec::with_capacity(group.len());
    let mut y = 0.0;
    for (row, row_width) in layers.iter().zip(&widths) {
        let mut x = (width - row_width) / 2.0;
        let mut tallest = 0.0_f64;
        for i in row {
            tell(stop)?;
            let (w, h) = size(*i);
            places.push((*i, (x, y)));
            x += w + GAP_X;
            tallest = tallest.max(h);
        }
        y += tallest + GAP_Y;
    }
    Some((places, width, (y - GAP_Y).max(0.0)))
}

/// The lines with those that close a circle turned round: a depth-first walk from each box in
/// turn, a line back to a box still being walked is the one that closes it; none when `stop` says
/// to stop.
fn break_cycles(group: &[usize], lines: &[(usize, usize)], stop: &mut impl FnMut() -> bool) -> Option<Vec<(usize, usize)>> {
    let mut out_of: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (a, b) in lines {
        tell(stop)?;
        out_of.entry(*a).or_default().push(*b);
    }
    // 0 not walked, 1 being walked, 2 done.
    let mut state: BTreeMap<usize, u8> = BTreeMap::new();
    for &i in group {
        tell(stop)?;
        state.insert(i, 0);
    }
    let mut back: BTreeSet<(usize, usize)> = BTreeSet::new();
    for &start in group {
        tell(stop)?;
        if state[&start] != 0 {
            continue;
        }
        // An explicit stack, so a long chain never overflows the call stack.
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        state.insert(start, 1);
        while let Some((i, k)) = stack.pop() {
            tell(stop)?;
            let next = out_of.get(&i).and_then(|v| v.get(k)).copied();
            match next {
                Some(j) => {
                    stack.push((i, k + 1));
                    match state.get(&j).copied().unwrap_or(2) {
                        0 => {
                            state.insert(j, 1);
                            stack.push((j, 0));
                        }
                        1 => {
                            back.insert((i, j));
                        }
                        _ => {}
                    }
                }
                None => {
                    state.insert(i, 2);
                }
            }
        }
    }
    let mut turned = Vec::with_capacity(lines.len());
    for &(a, b) in lines {
        tell(stop)?;
        turned.push(if back.contains(&(a, b)) { (b, a) } else { (a, b) });
    }
    Some(turned)
}

/// The boxes box `i` has lines to in `lines`, by its lines' other ends; none when it has none.
fn lines_of(lines: &BTreeMap<usize, Vec<usize>>, i: usize) -> &[usize] {
    lines.get(&i).map_or(&[], Vec::as_slice)
}

/// Tells `stop` a unit of work about to be done; none when it says to stop.
fn tell(stop: &mut impl FnMut() -> bool) -> Option<()> {
    (!stop()).then_some(())
}

/// `items` in `order`, stably, as a slice's stable sort gives them, sorted a unit at a time: a
/// merge sort of their places, its runs doubled each pass, a unit for each place it moves, and for
/// each item taken in and given out; none as soon as `stop` says to stop.
fn sorted<T>(stop: &mut impl FnMut() -> bool, items: Vec<T>, order: impl Fn(&T, &T) -> Ordering) -> Option<Vec<T>> {
    let n = items.len();
    let mut from: Vec<usize> = Vec::with_capacity(n);
    let mut slots: Vec<Option<T>> = Vec::with_capacity(n);
    for (k, item) in items.into_iter().enumerate() {
        tell(stop)?;
        from.push(k);
        slots.push(Some(item));
    }
    let item = |k: usize| slots[k].as_ref();
    let mut width = 1;
    while width < n {
        let mut into = Vec::with_capacity(n);
        for lo in (0..n).step_by(width.saturating_mul(2)) {
            let (mid, hi) = (lo.saturating_add(width).min(n), lo.saturating_add(width.saturating_mul(2)).min(n));
            let (mut i, mut j) = (lo, mid);
            while i < mid || j < hi {
                tell(stop)?;
                // The left run's first goes first unless the right run's is strictly before it.
                let right = j < hi && (i >= mid || item(from[j]).zip(item(from[i])).is_some_and(|(b, a)| order(b, a) == Ordering::Less));
                if right {
                    into.push(from[j]);
                    j += 1;
                } else {
                    into.push(from[i]);
                    i += 1;
                }
            }
        }
        from = into;
        width = width.saturating_mul(2);
    }
    let mut out = Vec::with_capacity(n);
    for k in from {
        tell(stop)?;
        out.extend(slots[k].take());
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlap(a: (f64, f64), sa: (f64, f64), b: (f64, f64), sb: (f64, f64)) -> bool {
        a.0 < b.0 + sb.0 && b.0 < a.0 + sa.0 && a.1 < b.1 + sb.1 && b.1 < a.1 + sa.1
    }

    #[test]
    fn a_line_runs_down_from_the_box_it_starts_at_and_nothing_overlaps() {
        // Customer → Order → Line, Customer → Invoice, Product → Line; Note alone.
        let sizes = vec![(240.0, 160.0); 6];
        let lines = [(0, 1), (1, 2), (0, 3), (4, 2)];
        let at = arrange(&sizes, &lines);
        for (a, b) in lines {
            assert!(at[a].1 < at[b].1, "{a} above {b}: {at:?}");
        }
        for i in 0..6 {
            for j in i + 1..6 {
                assert!(!overlap(at[i], sizes[i], at[j], sizes[j]), "{i} and {j} overlap: {at:?}");
            }
        }
        assert!(at[5].1 > at[2].1, "the lone box goes under the group");
        assert!(at.iter().all(|(x, y)| x % SNAP == 0.0 && y % SNAP == 0.0), "on the grid");
    }

    #[test]
    fn circles_long_chains_and_odd_input_never_break_it() {
        let sizes = vec![(100.0, 50.0); 3];
        let at = arrange(&sizes, &[(0, 1), (1, 2), (2, 0), (0, 0), (7, 1)]);
        assert_eq!(at.len(), 3);
        let chain: Vec<(usize, usize)> = (0..5000).map(|i| (i, i + 1)).collect();
        let at = arrange(&vec![(10.0, 10.0); 5001], &chain);
        assert!(at[5000].1 > at[0].1);
        assert_eq!(arrange(&[(f64::NAN, f64::INFINITY)], &[]), vec![(0.0, 0.0)]);
        assert!(arrange(&[], &[]).is_empty());
    }

    #[test]
    fn many_groups_are_arranged_quickly() {
        // Thirty thousand pairs: each group's lines are sorted out once, not looked for in all.
        let pairs: Vec<(usize, usize)> = (0..30_000).map(|i| (2 * i, 2 * i + 1)).collect();
        let started = std::time::Instant::now();
        let at = arrange(&vec![(100.0, 50.0); 60_000], &pairs);
        assert_eq!(at.len(), 60_000);
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
    }

    /// The units `arrange_until` tells arranging `sizes` and `lines`, and the places it gives.
    fn told(sizes: &[(f64, f64)], lines: &[(usize, usize)]) -> (usize, Option<Vec<(f64, f64)>>) {
        let mut units = 0;
        let places = arrange_until(sizes, lines, || {
            units += 1;
            false
        });
        (units, places)
    }

    /// A box with thousands of lines out and none in is paid for a unit at a time as each pass walks
    /// its lines, the bulk passes too (the lists filled, the groups and layers sorted), so a stop is
    /// heard before the next unit of any: every pass tells each line it walks, and stopped at any
    /// unit it stops there; never stopped, it gives `arrange`'s places.
    #[test]
    fn a_wide_fan_out_is_told_a_unit_at_a_time() {
        let k = 3000;
        let (sizes, lines): (Vec<(f64, f64)>, Vec<(usize, usize)>) = (vec![(100.0, 60.0); k + 1], (1..=k).map(|j| (0, j)).collect());
        let (units, whole) = told(&sizes, &lines);
        assert_eq!(whole.as_deref(), Some(&*arrange(&sizes, &lines)), "the places arrange gives");
        // Keeping, listing and grouping each line from both ends, sorting it into its group,
        // breaking circles twice, layering it twice, and each sweep once more.
        assert!(units >= (1 + 1 + 2 + 1 + 2 + 3 + SWEEPS) * k, "{units} units for {k} lines");
        for at in [1, units / 3, units / 2, units - 1, units] {
            let mut seen = 0;
            let stopped = arrange_until(&sizes, &lines, || {
                seen += 1;
                seen == at
            });
            assert_eq!((stopped, seen), (None, at), "stopped at unit {at} of {units}");
        }
    }

    /// A sort gives what a slice's stable sort does, ties in their order, telling a unit for each
    /// item taken in, each place moved in each of its passes and each item given out; stopped at
    /// any unit, it stops there.
    #[test]
    fn a_sort_is_stable_and_told_each_entry_it_moves() {
        for n in [0_usize, 1, 2, 3, 255, 256, 257, 1000] {
            let items: Vec<(usize, usize)> = (0..n).map(|i| ((i * 7919) % 13, i)).collect();
            let mut expected = items.clone();
            expected.sort_by_key(|a| a.0);
            let mut units = 0;
            let given = sorted(
                &mut || {
                    units += 1;
                    false
                },
                items.clone(),
                |a, b| a.0.cmp(&b.0),
            );
            assert_eq!(given, Some(expected), "{n} items");
            let passes = usize::try_from(n.next_power_of_two().trailing_zeros()).unwrap();
            assert_eq!(units, 2 * n + passes * n, "{n} items: in, {passes} passes, out");
            for at in [1, units / 2, units].into_iter().filter(|&at| at > 0 && at <= units) {
                let mut seen = 0;
                let stopped = sorted(
                    &mut || {
                        seen += 1;
                        seen == at
                    },
                    items.clone(),
                    |a, b| a.0.cmp(&b.0),
                );
                assert_eq!((stopped, seen), (None, at), "{n} items stopped at unit {at}");
            }
        }
    }

    /// Asked to stop at its k-th unit it stops there, with no places; never asked, it gives
    /// `arrange`'s places, having told at least a unit per box and line given.
    #[test]
    fn arranging_stops_at_the_unit_it_is_told_to() {
        let n = 2000;
        let sizes: Vec<(f64, f64)> = (0..n).map(|i| (100.0 + (i % 7) as f64 * 20.0, 60.0 + (i % 5) as f64 * 40.0)).collect();
        let lines: Vec<(usize, usize)> = (0..3 * n).map(|i| ((i * 7919) % n, (i * 104_729 + 13) % n)).collect();
        let (units, whole) = told(&sizes, &lines);
        assert_eq!(whole.as_deref(), Some(&*arrange(&sizes, &lines)), "the places arrange gives");
        assert!(units >= n + lines.len(), "{units} units");
        for k in [1, 2, units / 3, units / 2, units - 1, units] {
            let mut seen = 0;
            let stopped = arrange_until(&sizes, &lines, || {
                seen += 1;
                seen == k
            });
            assert_eq!((stopped, seen), (None, k), "stopped at unit {k} of {units}");
        }
    }
}
