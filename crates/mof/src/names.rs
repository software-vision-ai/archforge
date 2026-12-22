//! When two names are one: the one rule the store's index, the check of a model as it opens, what a
//! project claims, and every command that asks whether a name is taken ask. Case is ignored for every letter, not
//! only for A to Z, so `É` and `é` are one name.

use std::collections::BTreeSet;

/// What `name` is told apart by: two names with one key are one name.
pub fn name_key(name: &str) -> String {
    name.to_lowercase()
}

/// Whether `a` and `b` are one name.
pub fn same_name(a: &str, b: &str) -> bool {
    name_key(a) == name_key(b)
}

/// The first of `names` that an earlier one has already, as the later one is written; an empty name
/// names nothing. For names given together, before any of them is in a store
/// ([`Store::name_clash`](crate::Store::name_clash) asks of one name what is there).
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
