use std::collections::BTreeSet;

pub fn name_key(name: &str) -> String {
    name.to_lowercase()
}

pub fn same_name(a: &str, b: &str) -> bool {
    name_key(a) == name_key(b)
}

pub fn first_twice<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    names.into_iter().filter(|n| !n.is_empty()).find(|n| !seen.insert(name_key(n)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_differ_only_in_case_are_one_whatever_the_letter() {
        for (a, b) in [("Order", "ORDER"), ("É", "é"), ("Ж", "ж"), ("\u{212a}", "k")] {
            assert!(same_name(a, b), "{a} {b}");
            assert_eq!(first_twice([a, "other", b]), Some(b));
        }
        assert!(!same_name("e", "é"));
        assert_eq!(first_twice(["", "a", "", "b"]), None, "an empty name names nothing");
    }
}
