use std::fmt;

use crate::chat::is_commit;
use crate::description::breaks_the_line;

pub const BRANCH_NAME_CHARS: usize = 60;
const STORED_BYTES: usize = 512;
const MARKER: &str = "af-text-";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchNameProblem {
    Empty,
    NotOneLine,
    EdgeSpace,
    TooLong { chars: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsafeBranch {
    Empty,
    TooLong { bytes: usize },
    Character(char),
    LooksLikeCommit,
    NotABranchName,
}

impl fmt::Display for BranchNameProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BranchNameProblem::Empty => f.write_str("a branch name cannot be empty"),
            BranchNameProblem::NotOneLine => f.write_str("a branch name has to be one line"),
            BranchNameProblem::EdgeSpace => f.write_str("a branch name cannot start or end with white space"),
            BranchNameProblem::TooLong { chars } => write!(f, "a branch name of {chars} characters is longer than the {BRANCH_NAME_CHARS} allowed"),
        }
    }
}

impl std::error::Error for BranchNameProblem {}

impl fmt::Display for UnsafeBranch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UnsafeBranch::Empty => f.write_str("the branch has no name"),
            UnsafeBranch::TooLong { bytes } => write!(f, "a branch name of {bytes} bytes is longer than the {STORED_BYTES} allowed"),
            UnsafeBranch::Character(c) => write!(f, "a branch name cannot hold the character {c:?}"),
            UnsafeBranch::LooksLikeCommit => f.write_str("a branch name cannot have the shape of a commit hash"),
            UnsafeBranch::NotABranchName => f.write_str("a branch name cannot have dots in these places, start with `-`, or be `head`"),
        }
    }
}

impl std::error::Error for UnsafeBranch {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeBranch(String);

impl Default for SafeBranch {
    fn default() -> SafeBranch {
        SafeBranch::main()
    }
}

impl SafeBranch {
    pub fn typed(text: &str) -> Result<SafeBranch, BranchNameProblem> {
        if text.trim().is_empty() {
            return Err(BranchNameProblem::Empty);
        }
        if text.chars().any(breaks_the_line) {
            return Err(BranchNameProblem::NotOneLine);
        }
        if text.trim() != text {
            return Err(BranchNameProblem::EdgeSpace);
        }
        let chars = text.chars().count();
        if chars > BRANCH_NAME_CHARS {
            return Err(BranchNameProblem::TooLong { chars });
        }
        if stays_as_typed(text) {
            return Ok(SafeBranch(text.to_string()));
        }
        let hex: String = text.bytes().map(|b| format!("{b:02x}")).collect();
        Ok(SafeBranch(format!("{MARKER}{hex}")))
    }

    pub fn found(stored: &str) -> Result<SafeBranch, UnsafeBranch> {
        if stored.is_empty() {
            return Err(UnsafeBranch::Empty);
        }
        if stored.len() > STORED_BYTES {
            return Err(UnsafeBranch::TooLong { bytes: stored.len() });
        }
        if let Some(c) = stored.chars().find(|c| !c.is_ascii_alphanumeric() && !matches!(c, '-' | '_' | '.')) {
            return Err(UnsafeBranch::Character(c));
        }
        if is_commit(&stored.to_ascii_lowercase()) {
            return Err(UnsafeBranch::LooksLikeCommit);
        }
        let misplaced = stored.starts_with(['.', '-']) || stored.ends_with('.') || stored.contains("..") || stored.ends_with(".lock");
        if misplaced || stored.eq_ignore_ascii_case("head") {
            return Err(UnsafeBranch::NotABranchName);
        }
        Ok(SafeBranch(stored.to_string()))
    }

    pub(crate) fn main() -> SafeBranch {
        SafeBranch("main".to_string())
    }

    pub fn same_branch(&self, other: &SafeBranch) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }

    pub fn stored(&self) -> &str {
        &self.0
    }

    pub fn shown(&self) -> String {
        self.0
            .strip_prefix(MARKER)
            .and_then(text_of_hex)
            .filter(|text| SafeBranch::typed(text).is_ok_and(|again| again == *self))
            .unwrap_or_else(|| self.0.clone())
    }
}

fn stays_as_typed(text: &str) -> bool {
    let plain = text.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
    plain && !text.starts_with('-') && !text.starts_with(MARKER) && text != "head" && !is_commit(text)
}

fn text_of_hex(hex: &str) -> Option<String> {
    if !hex.is_ascii() || !hex.len().is_multiple_of(2) {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok()).collect();
    String::from_utf8(bytes?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_name_is_refused_for_its_own_reason() {
        use BranchNameProblem::*;
        let long = "é".repeat(BRANCH_NAME_CHARS + 1);
        for (text, problem) in [
            ("", Empty),
            ("   ", Empty),
            ("a\nb", NotOneLine),
            ("a\tb", NotOneLine),
            ("a\u{2028}b", NotOneLine),
            (" a", EdgeSpace),
            ("a ", EdgeSpace),
            (long.as_str(), TooLong { chars: 61 }),
        ] {
            assert_eq!(SafeBranch::typed(text), Err(problem), "{text:?}");
        }
        assert!(SafeBranch::typed(&"é".repeat(BRANCH_NAME_CHARS)).is_ok(), "characters, not bytes");
    }

    #[test]
    fn a_found_name_outside_the_safe_set_is_refused_for_its_own_reason() {
        use UnsafeBranch::*;
        let long = "a".repeat(STORED_BYTES + 1);
        for (name, problem) in [
            ("", Empty),
            (long.as_str(), TooLong { bytes: 513 }),
            ("a`; DROP DATABASE project; `", Character('`')),
            ("a'b", Character('\'')),
            ("a\"b", Character('"')),
            ("a;b", Character(';')),
            ("feature/x", Character('/')),
            ("a b", Character(' ')),
            ("é", Character('é')),
            ("0123456789abcdefghijklmnopqrstuv", LooksLikeCommit),
            ("0123456789ABCDEFGHIJKLMNOPQRSTUV", LooksLikeCommit),
            (".", NotABranchName),
            ("..", NotABranchName),
            (".a", NotABranchName),
            ("a.", NotABranchName),
            ("a..b", NotABranchName),
            ("a.lock", NotABranchName),
            ("-D", NotABranchName),
            ("HEAD", NotABranchName),
        ] {
            assert_eq!(SafeBranch::found(name), Err(problem), "{name:?}");
        }
        for name in ["main", "Feature-1.2_x", "af-text-zz", "af-text-616263"] {
            assert_eq!(SafeBranch::found(name).unwrap().stored(), name);
        }
    }

    #[test]
    fn a_typed_name_round_trips_and_only_plain_text_stays_as_it_is() {
        let emoji = "😀".repeat(BRANCH_NAME_CHARS);
        for text in [
            "Release 1",
            "李雷 Ü",
            "a'b`c;d/e",
            "a.b",
            "..",
            "-D",
            "--amend",
            "HEAD",
            "head",
            "Foo",
            "af-text-616263",
            "af-text-466f6f",
            emoji.as_str(),
        ] {
            let name = SafeBranch::typed(text).unwrap();
            assert!(name.stored().starts_with(MARKER), "{text:?} is encoded");
            assert_eq!(SafeBranch::found(name.stored()).as_ref(), Ok(&name), "{text:?} passes its own check");
            assert_eq!(name.shown(), text);
        }
        let hash = "0123456789abcdefghijklmnopqrstuv";
        assert_eq!(SafeBranch::typed(hash).unwrap().shown(), hash);
        assert_ne!(SafeBranch::typed(hash).unwrap().stored(), hash);
        for text in ["main", "release-1_x"] {
            assert_eq!(SafeBranch::typed(text).unwrap().stored(), text);
            assert_eq!(SafeBranch::typed(text).unwrap().shown(), text);
        }
    }

    #[test]
    fn two_names_never_encode_to_the_same_result() {
        let texts = [
            "foo",
            "Foo",
            "FOO",
            "a b",
            "a_b",
            "a-b",
            "a.b",
            "ab",
            "af-text-6162",
            "af-text-616263",
            "af-text-466f6f",
            "abc",
            "é",
            "e\u{301}",
            "head",
            "HEAD",
        ];
        let mut stored: Vec<String> = texts.iter().map(|t| SafeBranch::typed(t).unwrap().stored().to_ascii_lowercase()).collect();
        stored.sort();
        stored.dedup();
        assert_eq!(stored.len(), texts.len(), "{stored:?}");
    }

    #[test]
    fn a_refused_name_is_a_standard_error_with_its_own_words() {
        let typed = |text: &str| -> Result<(), Box<dyn std::error::Error>> {
            SafeBranch::typed(text)?;
            Ok(())
        };
        let found = |name: &str| -> Result<(), Box<dyn std::error::Error>> {
            SafeBranch::found(name)?;
            Ok(())
        };
        let long = "a".repeat(BRANCH_NAME_CHARS + 1);
        let huge = "a".repeat(STORED_BYTES + 1);
        for (text, words) in [
            ("", "a branch name cannot be empty"),
            ("a\nb", "a branch name has to be one line"),
            (" a", "a branch name cannot start or end with white space"),
            (long.as_str(), "a branch name of 61 characters is longer than the 60 allowed"),
        ] {
            assert_eq!(typed(text).unwrap_err().to_string(), words);
        }
        for (name, words) in [
            ("", "the branch has no name"),
            (huge.as_str(), "a branch name of 513 bytes is longer than the 512 allowed"),
            ("a`b", "a branch name cannot hold the character '`'"),
            ("0123456789abcdefghijklmnopqrstuv", "a branch name cannot have the shape of a commit hash"),
            ("-D", "a branch name cannot have dots in these places, start with `-`, or be `head`"),
        ] {
            assert_eq!(found(name).unwrap_err().to_string(), words);
        }
    }

    #[test]
    fn a_name_from_elsewhere_shows_as_it_is() {
        for name in ["af-text-zz", "af-text-616", "af-text-ff", "af-text-C3A9", "af-text-616263", "Feature-1"] {
            assert_eq!(SafeBranch::found(name).unwrap().shown(), name);
        }
    }
}
