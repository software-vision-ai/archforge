use super::{GAP_GROUP, GAP_X, GAP_Y, SNAP};

const MOST_ROUNDS: usize = 300;
const PAIR_EVALUATIONS_BUDGET: usize = 150_000_000;
const COOLEST: f64 = 0.01;

#[derive(Debug, Clone, Copy)]
struct Cell {
    box_index: usize,
    row: usize,
    col: usize,
}

#[derive(Debug, Clone, Copy)]
struct Place {
    box_index: usize,
    x: f64,
    y: f64,
}

struct GroupPlaces {
    places: Vec<Place>,
    width: f64,
    height: f64,
}

/// The top-left place of each box, by its index in `sizes`, for boxes of `sizes` (width, height)
/// and lines `lines` between them, read either way round; a line naming a box not there, or a box
/// and itself, is left out. The arrangement starts at (0, 0), each place on the grid.
pub fn graph(sizes: &[(f64, f64)], lines: &[(usize, usize)]) -> Vec<(f64, f64)> {
    let sizes: Vec<(f64, f64)> = sizes.iter().map(|&(w, h)| (non_negative(w), non_negative(h))).collect();
    let near = neighbours(sizes.len(), lines);
    let (groups, lone) = groups(&near);
    let in_group = index_in_group(&groups, sizes.len());
    let rounds = force_rounds(&groups);
    let laid: Vec<GroupPlaces> = groups
        .iter()
        .map(|group| {
            let cols = columns(group, &sizes);
            let (mut x, mut y) = snake(group, &near, &in_group, cols);
            fruchterman_reingold(&mut x, &mut y, &group_lines(group, &near, &in_group), rounds);
            grid_places(&by_rank(group, &x, &y, cols), &sizes)
        })
        .collect();
    let row_width = row_width(&laid, &lone, &sizes);
    let mut out = vec![(0.0, 0.0); sizes.len()];
    let (mut x, mut y, mut tallest) = (0.0_f64, 0.0_f64, 0.0_f64);
    for group in &laid {
        if x > 0.0 && x + group.width > row_width {
            (x, y, tallest) = (0.0, y + tallest + GAP_GROUP, 0.0);
        }
        for p in &group.places {
            out[p.box_index] = (x + p.x, y + p.y);
        }
        x += group.width + GAP_GROUP;
        tallest = tallest.max(group.height);
    }
    let (mut x, mut y, mut tallest) = (0.0_f64, if laid.is_empty() { 0.0 } else { y + tallest + GAP_GROUP }, 0.0_f64);
    for i in lone {
        let (w, h) = sizes[i];
        if x > 0.0 && x + w > row_width {
            (x, y, tallest) = (0.0, y + tallest + GAP_Y, 0.0);
        }
        out[i] = (x, y);
        x += w + GAP_X;
        tallest = tallest.max(h);
    }
    out.into_iter().map(|(x, y)| ((x / SNAP).round() * SNAP, (y / SNAP).round() * SNAP)).collect()
}

fn non_negative(v: f64) -> f64 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

fn neighbours(n: usize, lines: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut near = vec![Vec::new(); n];
    for &(a, b) in lines {
        if a != b && a < n && b < n {
            near[a].push(b);
            near[b].push(a);
        }
    }
    for list in &mut near {
        list.sort_unstable();
        list.dedup();
    }
    near
}

fn groups(near: &[Vec<usize>]) -> (Vec<Vec<usize>>, Vec<usize>) {
    let mut seen = vec![false; near.len()];
    let (mut groups, mut lone) = (Vec::new(), Vec::new());
    for start in 0..near.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut group = vec![start];
        let mut next = 0;
        while let Some(&i) = group.get(next) {
            next += 1;
            for &j in &near[i] {
                if !seen[j] {
                    seen[j] = true;
                    group.push(j);
                }
            }
        }
        if group.len() == 1 {
            lone.push(start);
        } else {
            groups.push(group);
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.len()));
    (groups, lone)
}

fn index_in_group(groups: &[Vec<usize>], boxes: usize) -> Vec<usize> {
    let mut in_group = vec![0; boxes];
    for group in groups {
        for (k, &i) in group.iter().enumerate() {
            in_group[i] = k;
        }
    }
    in_group
}

fn force_rounds(groups: &[Vec<usize>]) -> usize {
    let pairs = groups.iter().map(|g| g.len() * g.len().saturating_sub(1) / 2).sum::<usize>().max(1);
    MOST_ROUNDS.min(PAIR_EVALUATIONS_BUDGET / pairs)
}

fn row_width(laid: &[GroupPlaces], lone: &[usize], sizes: &[(f64, f64)]) -> f64 {
    let area = laid.iter().map(|g| (g.width + GAP_GROUP) * (g.height + GAP_GROUP)).sum::<f64>()
        + lone.iter().map(|&i| (sizes[i].0 + GAP_X) * (sizes[i].1 + GAP_Y)).sum::<f64>();
    laid.iter().map(|g| g.width).fold(area.sqrt(), f64::max)
}

fn breadth_first_in_group(group: &[usize], near: &[Vec<usize>], in_group: &[usize], start: usize) -> Vec<usize> {
    let mut seen = vec![false; group.len()];
    seen[start] = true;
    let mut order = vec![start];
    let mut next = 0;
    while let Some(&k) = order.get(next) {
        next += 1;
        for &j in &near[group[k]] {
            if !seen[in_group[j]] {
                seen[in_group[j]] = true;
                order.push(in_group[j]);
            }
        }
    }
    order
}

fn columns(group: &[usize], sizes: &[(f64, f64)]) -> usize {
    let k = group.len() as f64;
    let (w, h) = group.iter().fold((0.0, 0.0), |(w, h), &i| (w + sizes[i].0, h + sizes[i].1));
    let (across, down) = (w / k + GAP_X, h / k + GAP_Y);
    ((k * down / across).sqrt().round() as usize).clamp(1, group.len())
}

fn snake(group: &[usize], near: &[Vec<usize>], in_group: &[usize], cols: usize) -> (Vec<f64>, Vec<f64>) {
    let far = breadth_first_in_group(group, near, in_group, 0).last().copied().unwrap_or(0);
    let (mut x, mut y) = (vec![0.0; group.len()], vec![0.0; group.len()]);
    for (n, &k) in breadth_first_in_group(group, near, in_group, far).iter().enumerate() {
        let (row, col) = (n / cols, n % cols);
        x[k] = (if row % 2 == 1 { cols - 1 - col } else { col }) as f64;
        y[k] = row as f64;
    }
    (x, y)
}

fn group_lines(group: &[usize], near: &[Vec<usize>], in_group: &[usize]) -> Vec<(usize, usize)> {
    let mut lines = Vec::new();
    for (a, &i) in group.iter().enumerate() {
        lines.extend(near[i].iter().map(|&j| in_group[j]).filter(|&b| a < b).map(|b| (a, b)));
    }
    lines
}

fn temperature(hottest: f64, round: usize, rounds: usize) -> f64 {
    hottest * (1.0 - round as f64 / rounds as f64) + COOLEST
}

fn fruchterman_reingold(x: &mut [f64], y: &mut [f64], lines: &[(usize, usize)], rounds: usize) {
    let k = x.len();
    let hottest = (k as f64).sqrt() / 4.0;
    let (mut dx, mut dy) = (vec![0.0; k], vec![0.0; k]);
    for round in 0..rounds {
        dx.fill(0.0);
        dy.fill(0.0);
        for i in 0..k {
            let (xi, yi, mut fx, mut fy) = (x[i], y[i], 0.0, 0.0);
            for j in i + 1..k {
                let (ux, uy) = (xi - x[j], yi - y[j]);
                let d2 = (ux * ux + uy * uy).max(1e-6);
                let (px, py) = (ux / d2, uy / d2);
                (fx, fy) = (fx + px, fy + py);
                dx[j] -= px;
                dy[j] -= py;
            }
            dx[i] += fx;
            dy[i] += fy;
        }
        for &(a, b) in lines {
            let (ux, uy) = (x[a] - x[b], y[a] - y[b]);
            let d = (ux * ux + uy * uy).sqrt();
            (dx[a], dy[a]) = (dx[a] - ux * d, dy[a] - uy * d);
            (dx[b], dy[b]) = (dx[b] + ux * d, dy[b] + uy * d);
        }
        let t = temperature(hottest, round, rounds);
        for i in 0..k {
            let l = (dx[i] * dx[i] + dy[i] * dy[i]).sqrt();
            if l > 0.0 {
                let s = l.min(t) / l;
                x[i] += dx[i] * s;
                y[i] += dy[i] * s;
            }
        }
    }
}

fn by_rank(group: &[usize], x: &[f64], y: &[f64], cols: usize) -> Vec<Cell> {
    let mut by_height: Vec<usize> = (0..group.len()).collect();
    by_height.sort_by(|a, b| y[*a].total_cmp(&y[*b]).then(x[*a].total_cmp(&x[*b])).then(a.cmp(b)));
    let mut cells = Vec::with_capacity(group.len());
    for (row, chunk) in by_height.chunks_mut(cols).enumerate() {
        chunk.sort_by(|a, b| x[*a].total_cmp(&x[*b]).then(a.cmp(b)));
        cells.extend(chunk.iter().enumerate().map(|(col, &k)| Cell { box_index: group[k], row, col }));
    }
    cells
}

fn grid_places(cells: &[Cell], sizes: &[(f64, f64)]) -> GroupPlaces {
    let rows = cells.iter().map(|c| c.row + 1).max().unwrap_or(0);
    let cols = cells.iter().map(|c| c.col + 1).max().unwrap_or(0);
    let (mut widths, mut heights) = (vec![0.0_f64; cols], vec![0.0_f64; rows]);
    for c in cells {
        widths[c.col] = widths[c.col].max(sizes[c.box_index].0);
        heights[c.row] = heights[c.row].max(sizes[c.box_index].1);
    }
    let starts = |sizes: &[f64], gap: f64| -> Vec<f64> {
        let mut at = 0.0;
        sizes
            .iter()
            .map(|s| {
                let here = at;
                at += s + gap;
                here
            })
            .collect()
    };
    let (lefts, tops) = (starts(&widths, GAP_X), starts(&heights, GAP_Y));
    let places = cells
        .iter()
        .map(|c| Place { box_index: c.box_index, x: lefts[c.col] + (widths[c.col] - sizes[c.box_index].0) / 2.0, y: tops[c.row] })
        .collect();
    let span = |sizes: &[f64], gap: f64| sizes.iter().sum::<f64>() + gap * sizes.len().saturating_sub(1) as f64;
    GroupPlaces { places, width: span(&widths, GAP_X), height: span(&heights, GAP_Y) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> (Vec<(f64, f64)>, Vec<(usize, usize)>) {
        let n = 500;
        (vec![(260.0, 146.0); n], (0..n).flat_map(|i| [(i, (i + 1) % n), (i, (i + 25) % n)]).collect())
    }

    fn overlap(a: (f64, f64), sa: (f64, f64), b: (f64, f64), sb: (f64, f64)) -> bool {
        a.0 < b.0 + sb.0 && b.0 < a.0 + sa.0 && a.1 < b.1 + sb.1 && b.1 < a.1 + sa.1
    }

    struct Extent {
        width: f64,
        height: f64,
        mean_line: f64,
    }

    fn measured(at: &[(f64, f64)], sizes: &[(f64, f64)], lines: &[(usize, usize)]) -> Extent {
        let width = at.iter().zip(sizes).map(|(p, s)| p.0 + s.0).fold(0.0, f64::max);
        let height = at.iter().zip(sizes).map(|(p, s)| p.1 + s.1).fold(0.0, f64::max);
        let centre = |i: usize| (at[i].0 + sizes[i].0 / 2.0, at[i].1 + sizes[i].1 / 2.0);
        let total: f64 = lines.iter().map(|&(a, b)| ((centre(a).0 - centre(b).0).powi(2) + (centre(a).1 - centre(b).1).powi(2)).sqrt()).sum();
        Extent { width, height, mean_line: total / lines.len() as f64 }
    }

    fn apart(at: &[(f64, f64)], sizes: &[(f64, f64)]) -> bool {
        (0..at.len()).all(|i| (i + 1..at.len()).all(|j| !overlap(at[i], sizes[i], at[j], sizes[j])))
    }

    #[test]
    fn five_hundred_cards_arrange_no_taller_than_three_times_their_width() {
        let (sizes, lines) = snapshot();
        let at = graph(&sizes, &lines);
        let Extent { width, height, mean_line } = measured(&at, &sizes, &lines);
        assert!(height <= 3.0 * width, "{width} wide, {height} tall");
        assert_eq!(at.iter().fold((f64::MAX, f64::MAX), |m, p| (m.0.min(p.0), m.1.min(p.1))), (0.0, 0.0), "from the top left");
        assert!(at.iter().all(|(x, y)| x % SNAP == 0.0 && y % SNAP == 0.0), "on the grid");
        assert!(apart(&at, &sizes), "no card over another");
        assert!(mean_line <= 3.0 * (260.0 + GAP_X), "lines {mean_line} long on average");
        let layered = measured(&super::super::arrange(&sizes, &lines), &sizes, &lines).height;
        assert!(layered > 100_000.0, "in layers, one column {layered} tall");
    }

    #[test]
    fn a_long_chain_folds_into_a_square() {
        let sizes = vec![(260.0, 146.0); 500];
        let lines: Vec<(usize, usize)> = (0..499).map(|i| (i, i + 1)).collect();
        let at = graph(&sizes, &lines);
        let Extent { width, height, mean_line } = measured(&at, &sizes, &lines);
        assert!(height <= 3.0 * width && width <= 3.0 * height, "{width} wide, {height} tall");
        assert!(apart(&at, &sizes), "no card over another");
        assert!(mean_line <= 2.0 * (260.0 + GAP_X), "lines {mean_line} long on average");
    }

    #[test]
    fn groups_go_side_by_side_and_lone_boxes_below() {
        let sizes: Vec<(f64, f64)> = (0..40).map(|i| (100.0 + (i % 7) as f64 * 30.0, 60.0 + (i % 5) as f64 * 40.0)).collect();
        let mut lines: Vec<(usize, usize)> = (0..14).map(|i| (i, (i + 1) % 15)).collect();
        lines.extend((15..24).map(|i| (i, i + 1)));
        lines.extend([(25, 26), (26, 25), (25, 26), (27, 28)]);
        let at = graph(&sizes, &lines);
        assert!(apart(&at, &sizes), "{at:?}");
        let lowest_joined = (0..29).map(|i| at[i].1 + sizes[i].1).fold(0.0, f64::max);
        assert!((29..40).all(|i| at[i].1 > lowest_joined), "lone boxes below: {at:?}");
        assert_eq!(graph(&sizes, &lines), at, "the same every time");
    }

    #[test]
    fn odd_input_never_breaks_it() {
        assert!(graph(&[], &[]).is_empty());
        assert_eq!(graph(&[(f64::NAN, f64::INFINITY)], &[(0, 0), (0, 9)]), vec![(0.0, 0.0)]);
        let at = graph(&[(-5.0, 10.0), (20.0, f64::NEG_INFINITY)], &[(0, 1), (1, 0), (1, 1)]);
        assert_eq!(at.len(), 2);
        assert!(at.iter().all(|(x, y)| x.is_finite() && y.is_finite()));
    }

    #[test]
    fn many_groups_and_ten_thousand_joined_boxes_are_arranged_quickly() {
        let pairs: Vec<(usize, usize)> = (0..30_000).map(|i| (2 * i, 2 * i + 1)).collect();
        let started = std::time::Instant::now();
        assert_eq!(graph(&vec![(100.0, 50.0); 60_000], &pairs).len(), 60_000);
        let in_ten = |i: usize, j: usize| (i, i / 1000 * 1000 + j % 1000);
        let lines: Vec<(usize, usize)> = (0..10_000).flat_map(|i| [in_ten(i, i + 1), in_ten(i, i * 7919 + 13)]).collect();
        let sizes = vec![(200.0, 100.0); 10_000];
        let at = graph(&sizes, &lines);
        assert!(apart(&at, &sizes));
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "{:?}", started.elapsed());
    }
}
