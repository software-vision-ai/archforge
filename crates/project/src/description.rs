pub const DESCRIPTION_CHARS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescriptionProblem {
    Empty,
    NotOneLine,
    TooLong { chars: usize },
}

pub fn check_description(text: &str) -> Result<(), DescriptionProblem> {
    if text.trim().is_empty() {
        return Err(DescriptionProblem::Empty);
    }
    if text.chars().any(breaks_the_line) {
        return Err(DescriptionProblem::NotOneLine);
    }
    let chars = text.chars().count();
    if chars > DESCRIPTION_CHARS {
        return Err(DescriptionProblem::TooLong { chars });
    }
    Ok(())
}

pub(crate) fn breaks_the_line(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_description_is_one_line_of_at_most_two_hundred_characters() {
        assert_eq!(check_description("Renamed Customer to Client"), Ok(()));
        assert_eq!(check_description(&"é".repeat(DESCRIPTION_CHARS)), Ok(()), "characters, not bytes");
        assert_eq!(check_description(&"é".repeat(DESCRIPTION_CHARS + 1)), Err(DescriptionProblem::TooLong { chars: 201 }));
        for empty in ["", "   ", "\n", "\u{2003}"] {
            assert_eq!(check_description(empty), Err(DescriptionProblem::Empty), "{empty:?}");
        }
        for broken in ["a\nb", "a\rb", "a\tb", "a\0b", "a\u{85}b", "a\u{2028}b", "a\u{2029}b", "a\n"] {
            assert_eq!(check_description(broken), Err(DescriptionProblem::NotOneLine), "{broken:?}");
        }
    }
}
