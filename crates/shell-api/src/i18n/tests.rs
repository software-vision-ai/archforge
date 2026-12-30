use super::*;

#[test]
fn plural_forms_hold_at_edge_numbers() {
    set_language("en");
    assert_eq!(trn("{n} shape", "{n} shapes", 0), "0 shapes");
    assert_eq!(trn("{n} shape", "{n} shapes", 1), "1 shape");
    assert_eq!(trn("{n} shape", "{n} shapes", 2), "2 shapes");
    assert_eq!(trn("{n} shape", "{n} shapes", u64::MAX), format!("{} shapes", u64::MAX));
}

const EDGES: [u64; 8] = [0, 1, 2, 5, 11, 21, 100, 1000];

#[test]
fn every_languages_plural_rule_picks_the_cldr_form_at_the_edge_numbers() {
    let expected: &[(&str, [usize; 8])] = &[
        ("en", [1, 0, 1, 1, 1, 1, 1, 1]),
        ("de", [1, 0, 1, 1, 1, 1, 1, 1]),
        ("es", [1, 0, 1, 1, 1, 1, 1, 1]),
        ("pt-PT", [1, 0, 1, 1, 1, 1, 1, 1]),
        ("fr", [0, 0, 1, 1, 1, 1, 1, 1]),
        ("ja", [0; 8]),
        ("zh-Hans", [0; 8]),
    ];
    assert_eq!(expected.len(), LANGUAGES.len(), "every registered language has its expected forms");
    for (code, forms) in expected {
        let lang = LANGUAGES.iter().find(|l| l.code == *code).unwrap();
        let got: Vec<usize> = EDGES.iter().map(|n| (lang.plural)(*n)).collect();
        assert_eq!(got, forms, "{code}");
        assert_eq!(plural_forms(lang), if forms.contains(&1) { 2 } else { 1 }, "{code}");
    }
}

#[test]
fn every_language_groups_a_numbers_digits_its_own_way() {
    let nbsp = "\u{A0}";
    let expected: &[(&str, [&str; 4])] = &[
        ("en", ["256", "5,000", "50,001", "18,446,744,073,709,551,615"]),
        ("de", ["256", "5.000", "50.001", "18.446.744.073.709.551.615"]),
        ("es", ["256", "5000", "50.001", "18.446.744.073.709.551.615"]),
        ("fr", ["256", &format!("5{nbsp}000"), &format!("50{nbsp}001"), &["18", "446", "744", "073", "709", "551", "615"].join(nbsp)]),
        ("pt-PT", ["256", "5000", &format!("50{nbsp}001"), &["18", "446", "744", "073", "709", "551", "615"].join(nbsp)]),
        ("ja", ["256", "5,000", "50,001", "18,446,744,073,709,551,615"]),
        ("zh-Hans", ["256", "5,000", "50,001", "18,446,744,073,709,551,615"]),
    ];
    assert_eq!(expected.len(), LANGUAGES.len(), "every registered language has its expected numbers");
    for (code, written) in expected {
        set_language(code);
        assert_eq!([256, 5000, 50_001, u64::MAX].map(number), *written, "{code}");
    }
    set_language("en");
}

#[test]
fn placeholders_can_be_reordered() {
    assert_eq!(fmt("{b} before {a}", &[("a", "1"), ("b", "2")]), "2 before 1");
    assert_eq!(fmt("On {branch} · {status} {x} {", &[("branch", "fix {status}"), ("status", "Saved")]), "On fix {status} · Saved {x} {");
}

static GERMAN: &[Rows] = &[Rows {
    code: "de",
    catalogue: "de.tsv",
    text: "# A header\nstr\t\tRegistered save\tSpeichern\nstr\tmenu\tRegistered view\tAnsicht\nplural\t\t{n} registered day\tvor {n} Tag|vor {n} Tagen\n",
}];

#[test]
fn registered_rows_are_found_in_their_language() {
    set_language("de");
    assert_eq!(tr("Registered save"), "Registered save", "before its table is registered");
    assert_eq!(register(GERMAN), Ok(()));
    assert_eq!(tr("Registered save"), "Speichern");
    assert_eq!(tr_ctx("menu", "Registered view"), "Ansicht");
    assert_eq!(tr("Registered view"), "Registered view", "the row is under its context alone");
    assert_eq!(trn("{n} registered day", "{n} registered days", 1), "vor 1 Tag");
    assert_eq!(trn("{n} registered day", "{n} registered days", 2), "vor 2 Tagen");
    set_language("fr");
    assert_eq!(tr("Registered save"), "Registered save", "no row in French");
    assert_eq!(trn("{n} registered day", "{n} registered days", 2), "2 registered days");
}

static EARLIER: &[Rows] = &[Rows { code: "es", catalogue: "earlier.tsv", text: "str\t\tReplaced word\tPrimera\nstr\t\tEarlier word\tAntes\n" }];
static LATER: &[Rows] = &[Rows { code: "es", catalogue: "later.tsv", text: "str\t\tReplaced word\tSegunda\n" }];

#[test]
fn a_later_table_adds_to_a_language_and_a_table_counts_once() {
    set_language("es");
    assert_eq!(register(EARLIER), Ok(()));
    assert_eq!(register(LATER), Ok(()));
    assert_eq!((tr("Replaced word"), tr("Earlier word")), ("Segunda".to_string(), "Antes".to_string()));
    assert_eq!(register(EARLIER), Ok(()));
    assert_eq!(tr("Replaced word"), "Segunda", "the earlier table, registered again, replaces nothing");
}

static UNKNOWN: &[Rows] = &[
    Rows { code: "pt-PT", catalogue: "pt-PT.tsv", text: "str\t\tNever registered\tNunca\n" },
    Rows { code: "xx", catalogue: "xx.tsv", text: "str\t\tNever registered\tNie\n" },
];

#[test]
fn a_table_for_an_unknown_language_is_refused_whole() {
    let refused = register(UNKNOWN).unwrap_err();
    assert_eq!(refused, Unregistered { catalogue: "xx.tsv", code: "xx" });
    assert_eq!(
        refused.to_string(),
        "the catalogue xx.tsv is for \"xx\", which no language is registered under (accepted: en, de, es, fr, pt-PT, ja, zh-Hans)"
    );
    set_language("pt-PT");
    assert_eq!(tr("Never registered"), "Never registered", "the known language's rows were not taken either");
}

#[test]
fn every_catalogue_in_the_folder_is_registered() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("i18n");
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".tsv"))
        .collect();
    files.sort();
    let mut registered: Vec<&str> = CATALOGUES.iter().map(|rows| rows.catalogue).collect();
    registered.sort_unstable();
    assert_eq!(files, registered, "a catalogue the build checks is a registered one, and the other way round");
    let codes: Vec<&str> = CATALOGUES.iter().map(|rows| rows.code).collect();
    assert_eq!(codes, LANGUAGES.iter().map(|l| l.code).collect::<Vec<_>>(), "one catalogue for each language, in the languages' order");
    assert_eq!(register(CATALOGUES), Ok(()), "the machinery takes the interfaces' catalogues");
}

#[test]
fn the_row_check_names_the_first_row_without_four_columns() {
    use check::malformed_row;
    assert_eq!(malformed_row("# a\tcomment\n\nstr\t\tSave\tSpeichern\nplural\t\t{n} day\ta|b\n"), None);
    assert_eq!(malformed_row(""), None);
    assert_eq!(malformed_row("# header\nstr\t\tSave\tSpeichern\nstr\tSave\tSpeichern\nstr\t\tA\tB\tC\n"), Some((3, 3)));
    assert_eq!(malformed_row("str\t\tSave\tSpeichern\tmore\n"), Some((1, 5)));
    assert_eq!(malformed_row("str\t\tSave\tSpeichern\n\nSpeichern\n"), Some((3, 1)));
    assert_eq!(malformed_row(" # not a comment\t\t\n"), Some((1, 3)), "a comment starts the line");
}
