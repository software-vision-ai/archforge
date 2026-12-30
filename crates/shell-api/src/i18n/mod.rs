use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{LazyLock, PoisonError, RwLock};

pub mod check;

pub struct Language {
    pub code: &'static str,
    pub native_name: &'static str,
    pub plural: fn(u64) -> usize,
    pub complete: bool,
    pub group: &'static str,
    pub grouped_from: u64,
}

fn plural_one_other(n: u64) -> usize {
    usize::from(n != 1)
}

fn plural_french(n: u64) -> usize {
    usize::from(n > 1)
}

fn plural_none(_: u64) -> usize {
    0
}

const NO_BREAK_SPACE: &str = "\u{A0}";

#[rustfmt::skip]
pub static LANGUAGES: &[Language] = &[
    Language { code: "en", native_name: "English", plural: plural_one_other, complete: true, group: ",", grouped_from: 1000 },
    Language { code: "de", native_name: "Deutsch", plural: plural_one_other, complete: true, group: ".", grouped_from: 1000 },
    Language { code: "es", native_name: "Español", plural: plural_one_other, complete: true, group: ".", grouped_from: 10_000 },
    Language { code: "fr", native_name: "Français", plural: plural_french, complete: true, group: NO_BREAK_SPACE, grouped_from: 1000 },
    Language { code: "pt-PT", native_name: "Português (Portugal)", plural: plural_one_other, complete: true, group: NO_BREAK_SPACE, grouped_from: 10_000 },
    Language { code: "ja", native_name: "日本語", plural: plural_none, complete: true, group: ",", grouped_from: 1000 },
    Language { code: "zh-Hans", native_name: "简体中文", plural: plural_none, complete: true, group: ",", grouped_from: 1000 },
];

pub fn plural_forms(lang: &Language) -> usize {
    let counts = (0..=200u64).chain([1000, 1_000_000, u64::MAX]);
    counts.map(lang.plural).max().unwrap_or(0).saturating_add(1)
}

#[derive(Default)]
pub struct Catalogue {
    pub strings: HashMap<(String, String), String>,
    pub plurals: HashMap<String, Vec<String>>,
}

pub fn parse(text: &str) -> Catalogue {
    let mut c = Catalogue::default();
    for line in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut cols = line.split('\t');
        let (Some(kind), Some(context), Some(key), Some(value)) = (cols.next(), cols.next(), cols.next(), cols.next()) else { continue };
        match kind {
            "str" => {
                c.strings.insert((context.to_string(), key.to_string()), value.to_string());
            }
            "plural" => {
                c.plurals.insert(key.to_string(), value.split('|').map(str::to_string).collect());
            }
            _ => {}
        }
    }
    c
}

pub struct Rows {
    pub code: &'static str,
    pub catalogue: &'static str,
    pub text: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unregistered {
    pub catalogue: &'static str,
    pub code: &'static str,
}

impl std::fmt::Display for Unregistered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the catalogue {} is for {:?}, which no language is registered under (accepted: {})", self.catalogue, self.code, codes())
    }
}

impl std::error::Error for Unregistered {}

#[derive(Default)]
struct Registry {
    tables: Vec<&'static [Rows]>,
    catalogues: HashMap<&'static str, Catalogue>,
}

static REGISTRY: LazyLock<RwLock<Registry>> = LazyLock::new(RwLock::default);

pub fn register(table: &'static [Rows]) -> Result<(), Unregistered> {
    if let Some(rows) = table.iter().find(|rows| !LANGUAGES.iter().any(|l| l.code == rows.code)) {
        return Err(Unregistered { catalogue: rows.catalogue, code: rows.code });
    }
    let mut registry = REGISTRY.write().unwrap_or_else(PoisonError::into_inner);
    if registry.tables.iter().any(|t| std::ptr::eq(*t, table)) {
        return Ok(());
    }
    for rows in table {
        let parsed = parse(rows.text);
        let catalogue = registry.catalogues.entry(rows.code).or_default();
        catalogue.strings.extend(parsed.strings);
        catalogue.plurals.extend(parsed.plurals);
    }
    registry.tables.push(table);
    Ok(())
}

thread_local! {
    static CURRENT: RefCell<&'static str> = const { RefCell::new("en") };
}

pub fn codes() -> String {
    LANGUAGES.iter().map(|l| l.code).collect::<Vec<_>>().join(", ")
}

pub fn set_language(code: &str) -> bool {
    let Some(lang) = LANGUAGES.iter().find(|l| l.code == code) else { return false };
    CURRENT.with(|c| *c.borrow_mut() = lang.code);
    true
}

pub fn language() -> &'static str {
    CURRENT.with(|c| *c.borrow())
}

fn with_current<T>(f: impl FnOnce(Option<&Catalogue>, &Language) -> T) -> Option<T> {
    let code = language();
    let lang = LANGUAGES.iter().find(|l| l.code == code)?;
    let registry = REGISTRY.read().unwrap_or_else(PoisonError::into_inner);
    Some(f(registry.catalogues.get(code), lang))
}

pub static CATALOGUES: &[Rows] = &[
    Rows { code: "en", catalogue: "en.tsv", text: include_str!("en.tsv") },
    Rows { code: "de", catalogue: "de.tsv", text: include_str!("de.tsv") },
    Rows { code: "es", catalogue: "es.tsv", text: include_str!("es.tsv") },
    Rows { code: "fr", catalogue: "fr.tsv", text: include_str!("fr.tsv") },
    Rows { code: "pt-PT", catalogue: "pt-PT.tsv", text: include_str!("pt-PT.tsv") },
    Rows { code: "ja", catalogue: "ja.tsv", text: include_str!("ja.tsv") },
    Rows { code: "zh-Hans", catalogue: "zh-Hans.tsv", text: include_str!("zh-Hans.tsv") },
];

fn registered() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if let Err(e) = register(CATALOGUES) {
            log::warn!("{e}");
        }
    });
}

pub fn tr(s: &str) -> String {
    tr_ctx("", s)
}

pub fn tr_ctx(context: &str, s: &str) -> String {
    registered();
    with_current(|c, _| c.and_then(|c| c.strings.get(&(context.to_string(), s.to_string())).cloned())).flatten().unwrap_or_else(|| s.to_string())
}

pub fn trn(one: &str, other: &str, n: u64) -> String {
    registered();
    let form = with_current(|c, lang| c.and_then(|c| c.plurals.get(one)).and_then(|forms| forms.get((lang.plural)(n)).cloned())).flatten();
    let english = if n == 1 { one } else { other };
    form.unwrap_or_else(|| english.to_string()).replace("{n}", &n.to_string())
}

pub fn number(n: u64) -> String {
    let digits = n.to_string();
    let Some(lang) = LANGUAGES.iter().find(|l| l.code == language()).filter(|l| n >= l.grouped_from) else { return digits };
    let mut out = String::with_capacity(digits.len() * 2);
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(lang.group);
        }
        out.push(digit);
    }
    out
}

pub fn fmt(template: &str, args: &[(&str, &str)]) -> String {
    let (mut out, mut rest) = (String::with_capacity(template.len()), template);
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let found = after.split_once('}').and_then(|(key, tail)| Some((args.iter().find(|(k, _)| *k == key)?.1, tail)));
        let (value, tail) = found.unwrap_or(("{", after));
        out.push_str(value);
        rest = tail;
    }
    out + rest
}

#[cfg(test)]
mod tests;
