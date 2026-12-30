pub fn malformed_row(text: &str) -> Option<(usize, usize)> {
    text.lines().enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#')).find_map(|(n, line)| {
        let cols = line.split('\t').count();
        (cols != 4).then_some((n.saturating_add(1), cols))
    })
}
