pub use craft_i18n::Folded;
use craft_i18n::Folder;

#[derive(Debug, Clone)]
pub struct Typed {
    words: Vec<String>,
}

impl Typed {
    pub fn words(query: &str) -> Typed {
        Typed { words: folder().key(query).split_whitespace().map(str::to_owned).collect() }
    }

    pub fn phrase(text: &str) -> Typed {
        Typed { words: Some(folder().key(text)).filter(|w| !w.is_empty()).into_iter().collect() }
    }

    pub fn trimmed(text: &str) -> Typed {
        Typed { words: Some(folder().key(text).trim()).filter(|w| !w.is_empty()).map(str::to_owned).into_iter().collect() }
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    pub fn first(&self) -> Option<&str> {
        self.words.first().map(String::as_str)
    }

    pub fn in_folded(&self, texts: &[&Folded]) -> bool {
        self.words.iter().all(|w| texts.iter().any(|t| starts(t, w).next().is_some()))
    }

    pub fn each(&self) -> impl Iterator<Item = &str> {
        self.words.iter().map(String::as_str)
    }

    pub fn in_any(&self, texts: &[&str]) -> bool {
        self.words.iter().all(|w| texts.iter().any(|t| starts(&fold(t), w).next().is_some()))
    }
}

fn folder() -> Folder {
    Folder::new(crate::i18n::language())
}

pub fn fold(text: &str) -> Folded {
    folder().fold(text)
}

pub fn joins(prev: Option<char>, next: char) -> bool {
    use icu_properties::props::{GraphemeExtend, HangulSyllableType as H};
    let hangul = icu_properties::CodePointMapData::<H>::new();
    let syllable = |p| matches!((hangul.get(p), hangul.get(next)), (H::LeadingJamo, H::VowelJamo) | (H::VowelJamo | H::LVSyllable, H::TrailingJamo));
    icu_properties::CodePointSetData::new::<GraphemeExtend>().contains(next) || prev.is_some_and(syllable)
}

pub fn starts<'a>(name: &'a Folded, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    let text = name.as_str();
    let edge = move |at: usize| {
        let Some(next) = text.get(at..).and_then(|t| t.chars().next()) else { return true };
        let span = |from: usize, c: char| name.source_range(from..from + c.len_utf8());
        let prev = text.get(..at).and_then(|t| t.chars().next_back()).filter(|p| span(at.saturating_sub(p.len_utf8()), *p) == span(at, next));
        !joins(prev, next)
    };
    let found = move |at: usize| text.get(at..).is_some_and(|t| t.starts_with(word));
    let carried = move |at: usize| text.get(..at).and_then(|t| t.chars().next_back()).is_none_or(char::is_whitespace);
    text.char_indices().map(|(at, _)| at).filter(move |&at| found(at) && (edge(at) || carried(at)) && edge(at + word.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invisible_words_are_dropped_and_a_ligature_gives_its_words() {
        assert!(Typed::phrase("\u{200B}").is_empty() && Typed::words("\u{AD} \u{200B}").is_empty());
        assert_eq!(Typed::words("\u{200B} Order").first(), Some("order"));
        assert!(Typed::words("\u{FDFB}").in_any(&["جل، جلاله"]) && !Typed::words("\u{FDFB}").in_any(&["جل"]));
        let marks = "क\u{94D}\u{200B}\u{93C}";
        assert!(Typed::trimmed(marks).in_any(&[marks]) && Typed::words(marks).in_any(&[marks]));
        assert!(Typed::words("Draft ゛").in_any(&["Draft ゛"]) && Typed::trimmed("゛").in_any(&["Draft ゛"]));
        assert!(!Typed::words("゛").in_any(&["バ"]));
    }
}
