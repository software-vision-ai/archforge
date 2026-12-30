pub use archforge_shell_api::i18n::*;

pub static CATALOGUES: &[Rows] = &[
    Rows { code: "en", catalogue: "en.tsv", text: include_str!("en.tsv") },
    Rows { code: "de", catalogue: "de.tsv", text: include_str!("de.tsv") },
    Rows { code: "es", catalogue: "es.tsv", text: include_str!("es.tsv") },
    Rows { code: "fr", catalogue: "fr.tsv", text: include_str!("fr.tsv") },
    Rows { code: "pt-PT", catalogue: "pt-PT.tsv", text: include_str!("pt-PT.tsv") },
    Rows { code: "ja", catalogue: "ja.tsv", text: include_str!("ja.tsv") },
    Rows { code: "zh-Hans", catalogue: "zh-Hans.tsv", text: include_str!("zh-Hans.tsv") },
];

pub(crate) fn tables(notations: impl IntoIterator<Item = &'static [Rows]>) -> impl Iterator<Item = &'static [Rows]> {
    std::iter::once(CATALOGUES).chain(notations)
}

pub(crate) fn registered() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if let Err(e) = register(CATALOGUES) {
            log::warn!("{e}");
        }
    });
}

pub(crate) fn register_notations(notations: impl IntoIterator<Item = &'static [Rows]>) {
    registered();
    for table in tables(notations) {
        if let Err(e) = register(table) {
            log::warn!("{e}");
        }
    }
}

pub fn tr(s: &str) -> String {
    registered();
    archforge_shell_api::i18n::tr(s)
}

pub fn tr_ctx(context: &str, s: &str) -> String {
    registered();
    archforge_shell_api::i18n::tr_ctx(context, s)
}

pub fn trn(one: &str, other: &str, n: u64) -> String {
    registered();
    archforge_shell_api::i18n::trn(one, other, n)
}

#[cfg(test)]
mod tests;
