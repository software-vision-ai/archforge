use std::collections::HashMap;
use std::path::{Path, PathBuf};

use archforge_shell_api::notation_ui::NotationUi;
use archforge_ui_egui::i18n::{CATALOGUES, Catalogue, LANGUAGES, Language, Rows, parse, set_language};
use archforge_ui_egui::{Services, Shell};

fn every_table() -> Vec<(Reader, &'static [Rows])> {
    let shell = std::iter::once(CATALOGUES)
        .chain(crate::SCREENS.catalogues())
        .enumerate()
        .map(|(index, table)| (index.checked_sub(1).map_or(Reader::Shell, Reader::Notation), table));
    std::iter::once((Reader::Interfaces, archforge_shell_api::i18n::CATALOGUES)).chain(shell).collect()
}

fn named(holder: Reader, rows: &Rows) -> String {
    if holder == Reader::Interfaces { format!("shell-api/{}", rows.catalogue) } else { rows.catalogue.to_string() }
}

fn catalogues_of(lang: &Language) -> Vec<(String, &'static str)> {
    let of =
        |(holder, table): (Reader, &'static [Rows])| table.iter().find(|rows| rows.code == lang.code).map(|rows| (named(holder, rows), rows.text));
    every_table().into_iter().map(|table| of(table).unwrap()).collect()
}

fn parsed(lang: &Language) -> Catalogue {
    let mut all = Catalogue::default();
    for (_, text) in catalogues_of(lang) {
        let one = parse(text);
        all.strings.extend(one.strings);
        all.plurals.extend(one.plurals);
    }
    all
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.map(Result::unwrap) {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn literal_args(text: &str, name: &str, index: usize) -> Vec<String> {
    let mut found = Vec::new();
    let needle = format!("{name}(\"");
    let mut rest = text;
    while let Some(at) = rest.find(&needle) {
        let before = rest[..at].chars().last();
        rest = &rest[at + name.len() + 1..];
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let mut args = Vec::new();
        let mut cursor = rest;
        while args.len() <= index {
            let Some(body) = cursor.strip_prefix('"') else { break };
            let mut end = None;
            let mut escaped = false;
            for (i, c) in body.char_indices() {
                match c {
                    '\\' if !escaped => escaped = true,
                    '"' if !escaped => {
                        end = Some(i);
                        break;
                    }
                    _ => escaped = false,
                }
            }
            let Some(end) = end else { break };
            args.push(body[..end].replace("\\\"", "\""));
            let after = body[end + 1..].trim_start();
            let Some(next) = after.strip_prefix(',') else { break };
            cursor = next.trim_start();
        }
        if let Some(arg) = args.get(index) {
            found.push(arg.clone());
        }
    }
    found
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reader {
    Shell,
    Interfaces,
    Notation(usize),
    Test,
}

type Key = (String, String, String);

fn key_of(kind: &str, context: &str, key: &str) -> Key {
    let context = if kind == "plural" { "" } else { context };
    (kind.to_string(), context.to_string(), key.to_string())
}

fn notation_crate(part: usize) -> String {
    let catalogue = crate::SCREENS.parts()[part].ui.catalogues()[0].catalogue;
    let (folder, _) = catalogue.split_once('/').expect("a notation's catalogues are in a folder of their own");
    format!("archforge_{folder}")
}

fn code_only(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let at = |i: usize| chars.get(i).copied();
    let ident = |i: Option<usize>| i.and_then(at).is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(c) = at(i) {
        let end = match (c, at(i + 1)) {
            ('/', Some('/')) => Some((i..).find(|j| at(*j).is_none_or(|c| c == '\n')).unwrap_or(chars.len())),
            ('/', Some('*')) => {
                let (mut j, mut depth) = (i + 2, 1);
                while depth > 0 && j < chars.len() {
                    match (at(j), at(j + 1)) {
                        (Some('/'), Some('*')) => (depth, j) = (depth + 1, j + 2),
                        (Some('*'), Some('/')) => (depth, j) = (depth - 1, j + 2),
                        _ => j += 1,
                    }
                }
                Some(j)
            }
            ('"', _) => {
                let mut j = i + 1;
                while let Some(c) = at(j) {
                    j += if c == '\\' { 2 } else { 1 };
                    if c == '"' {
                        break;
                    }
                }
                Some(j.min(chars.len()))
            }
            ('r', _) if !ident(i.checked_sub(1)) || (i >= 2 && at(i - 1) == Some('b') && !ident(i.checked_sub(2))) => {
                let hashes = (i + 1..).take_while(|j| at(*j) == Some('#')).count();
                (at(i + 1 + hashes) == Some('"')).then(|| {
                    let closing = |j: &usize| at(*j) == Some('"') && (1..=hashes).all(|h| at(j + h) == Some('#'));
                    (i + 2 + hashes..chars.len()).find(closing).map_or(chars.len(), |j| j + 1 + hashes)
                })
            }
            ('\'', Some('\\')) => Some((i + 3..).find(|j| at(*j).is_none_or(|c| c == '\'')).map_or(chars.len(), |j| (j + 1).min(chars.len()))),
            ('\'', Some(_)) if at(i + 2) == Some('\'') => Some(i + 3),
            _ => None,
        };
        match end {
            Some(end) => {
                for c in &chars[i..end] {
                    if *c == '\n' {
                        out.push('\n');
                    } else {
                        out.extend(std::iter::repeat_n(' ', c.len_utf8()));
                    }
                }
                i = end;
            }
            None => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

fn closing(code: &str, open: usize) -> usize {
    let (first, last) = match code.as_bytes()[open] {
        b'[' => (b'[', b']'),
        b'(' => (b'(', b')'),
        _ => (b'{', b'}'),
    };
    let mut depth = 0;
    for (at, byte) in code.bytes().enumerate().skip(open) {
        depth += i32::from(byte == first) - i32::from(byte == last);
        if depth == 0 {
            return at + 1;
        }
    }
    code.len()
}

fn names(code: &str, name: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    code.match_indices(name).any(|(at, _)| !word(code[..at].chars().last()) && !word(code[at + name.len()..].chars().next()))
}

fn reader_of(code: &str) -> Reader {
    let code = code_only(code);
    let named: Vec<usize> = (0..crate::SCREENS.parts().len()).filter(|part| names(&code, &notation_crate(*part))).collect();
    match named.as_slice() {
        [part] => Reader::Notation(*part),
        _ => Reader::Shell,
    }
}

const TEST_BUILDS: [&str; 2] = ["#[cfg(test)]", "#[cfg(any(test, feature = \"snapshot\"))]"];

struct TestModule {
    name: String,
    span: std::ops::Range<usize>,
    inline: bool,
}

fn test_modules(text: &str) -> Vec<TestModule> {
    let code = code_only(text);
    let mut found = Vec::new();
    for (at, _) in code.match_indices("#[cfg(") {
        let after_attribute = closing(&code, at + 1);
        if !TEST_BUILDS.contains(&&text[at..after_attribute]) {
            continue;
        }
        let mut cursor = after_attribute;
        loop {
            cursor += code[cursor..].len() - code[cursor..].trim_start().len();
            if !code[cursor..].starts_with("#[") {
                break;
            }
            cursor = closing(&code, cursor + 1);
        }
        if let Some(rest) = code[cursor..].strip_prefix("pub") {
            cursor = if rest.starts_with('(') { closing(&code, cursor + 3) } else { cursor + 3 };
            cursor += code[cursor..].len() - code[cursor..].trim_start().len();
        }
        let Some(rest) = code[cursor..].strip_prefix("mod ") else { continue };
        let name: String = rest.trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let after_name = cursor + 4 + (rest.len() - rest.trim_start().len()) + name.len();
        let body = after_name + code[after_name..].len() - code[after_name..].trim_start().len();
        let (end, inline) = match code.as_bytes().get(body) {
            Some(b'{') => (closing(&code, body), true),
            Some(b';') => (body + 1, false),
            _ => continue,
        };
        found.push(TestModule { name, span: at..end, inline });
    }
    found
}

fn test_only(file: &Path) -> bool {
    let (Some(dir), Some(stem)) = (file.parent(), file.file_stem().and_then(|s| s.to_str())) else { return false };
    let (dir, name) = match stem {
        "lib" | "main" => return false,
        "mod" => match (dir.parent(), dir.file_name().and_then(|s| s.to_str())) {
            (Some(up), Some(name)) => (up, name),
            _ => return false,
        },
        _ => (dir, stem),
    };
    let declaring = [dir.join("lib.rs"), dir.join("main.rs"), dir.join("mod.rs"), dir.with_extension("rs")];
    let Some(parent) = declaring.into_iter().find(|parent| parent.is_file()) else { return false };
    let text = std::fs::read_to_string(&parent).unwrap_or_default();
    test_modules(&text).iter().any(|module| !module.inline && module.name == name) || test_only(&parent)
}

fn split(file: &Path, text: &str) -> Vec<(Reader, String)> {
    if test_only(file) {
        return vec![(Reader::Test, text.to_string())];
    }
    let (mut code, mut tests, mut from) = (String::new(), String::new(), 0);
    for module in test_modules(text).iter().filter(|module| module.inline) {
        if module.span.start < from {
            continue;
        }
        code.push_str(&text[from..module.span.start]);
        tests.push_str(&text[module.span.clone()]);
        from = module.span.end;
    }
    code.push_str(&text[from..]);
    vec![(reader_of(&code), code), (Reader::Test, tests)]
}

fn reads() -> Vec<(Key, Reader)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let shell = root.join("../../crates/ui-egui/src");
    assert!(shell.is_dir(), "the shell's source is not at {}", shell.display());
    let mut files = Vec::new();
    sources(&shell, &mut files);
    let interfaces = root.join("../../crates/shell-api/src");
    assert!(interfaces.is_dir(), "the shell's interfaces' source is not at {}", interfaces.display());
    sources(&interfaces, &mut files);
    let er = root.join("../../crates/er-ui/src");
    assert!(er.is_dir(), "ER's screens' source is not at {}", er.display());
    sources(&er, &mut files);
    let uml = root.join("../../crates/uml-ui/src");
    assert!(uml.is_dir(), "UML's screens' source is not at {}", uml.display());
    sources(&uml, &mut files);
    sources(&root.join("src"), &mut files);
    let mut reads = Vec::new();
    let str_key = |key: &str| key_of("str", "", key);
    for file in files.iter().filter(|f| !f.ends_with("i18n/tests.rs")) {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        for (reader, text) in split(file, &text) {
            let reader = if reader == Reader::Shell && file.starts_with(&interfaces) { Reader::Interfaces } else { reader };
            reads.extend(literal_args(&text, "tr", 0).iter().map(|s| (str_key(s), reader)));
            let contexts = literal_args(&text, "tr_ctx", 0);
            let keys = literal_args(&text, "tr_ctx", 1);
            reads.extend(contexts.iter().zip(&keys).map(|(context, key)| (key_of("str", context, key), reader)));
            reads.extend(literal_args(&text, "trn", 0).iter().map(|s| (key_of("plural", "", s), reader)));
        }
    }
    let module_in = |src: &Path, name: &str| {
        let file = src.join(format!("{name}.rs"));
        let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        split(&file, &text)[0].0
    };
    let module = |name: &str| module_in(&shell, name);
    let lists = archforge_ui_egui::testing::word_lists().into_iter().map(|(name, texts)| (module(name), texts));
    let er_lists = archforge_er_ui::snapshot::word_lists().into_iter().map(|(name, texts)| (module_in(&er, name), texts));
    let uml_lists = archforge_uml_ui::snapshot::word_lists().into_iter().map(|(name, texts)| (module_in(&uml, name), texts));
    for (reader, texts) in lists.chain(er_lists).chain(uml_lists) {
        reads.extend(texts.into_iter().map(|s| (str_key(s), reader)));
    }
    for (part, screens) in crate::SCREENS.parts().iter().enumerate() {
        let tools = screens.kinds.iter().flat_map(|k| k.tools());
        reads
            .extend(tools.flat_map(|t| std::iter::once(t.hint).chain(t.chevron.map(|(_, hint)| hint))).map(|s| (str_key(s), Reader::Notation(part))));
    }
    let uis = crate::SCREENS.notation_uis();
    let of_metamodel = |index: u16| uis.iter().position(|ui| ui.metamodel() == index).map_or(Reader::Shell, Reader::Notation);
    reads.extend(
        archforge_ui_egui::testing::model_words(&archforge_notations::NOTATIONS, uis)
            .into_iter()
            .map(|(index, s)| (str_key(&s), of_metamodel(index))),
    );
    let row_keys = |part: &archforge_shell_api::screens::ScreensPart| -> Vec<&'static str> {
        part.kinds.iter().flat_map(|k| k.menu_rows().iter().flat_map(|section| section.iter().map(|row| row.key))).collect()
    };
    let notation_rows: Vec<(&str, Reader)> = crate::SCREENS
        .parts()
        .iter()
        .enumerate()
        .flat_map(|(part, screens)| row_keys(screens).into_iter().map(move |key| (key, Reader::Notation(part))))
        .collect();
    reads.extend(archforge_ui_egui::testing::access_keys(crate::SCREENS.kinds()).into_iter().map(|key| {
        let reader = notation_rows.iter().find(|(row, _)| *row == key).map_or_else(|| module("menu_bar"), |(_, reader)| *reader);
        (key_of("str", "access", &key), reader)
    }));
    let plurals = [("archforge_er", archforge_er::figures::PLURALS), ("archforge_uml", archforge_uml::PLURALS)];
    for (owner, keys) in plurals {
        reads.extend(keys.iter().map(|s| (key_of("plural", "", s), reader_of(owner))));
    }
    reads
}

fn required() -> (Vec<(String, String)>, Vec<String>) {
    let (mut strings, mut plurals) = (Vec::new(), Vec::new());
    for ((kind, context, key), _) in reads() {
        if kind == "plural" {
            plurals.push(key);
        } else {
            strings.push((context, key));
        }
    }
    strings.sort();
    strings.dedup();
    plurals.sort();
    plurals.dedup();
    (strings, plurals)
}

fn duplicates(catalogue: &str, text: &str) -> Vec<String> {
    let mut first_line = HashMap::new();
    let mut found = Vec::new();
    for (n, line) in text.lines().enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
        let cols: Vec<&str> = line.split('\t').collect();
        let [kind, context, key, _] = cols.as_slice() else { continue };
        let context = if *kind == "plural" { "" } else { context };
        let first = *first_line.entry((kind.to_string(), context.to_string(), key.to_string())).or_insert(n + 1);
        if first != n + 1 {
            let within = if context.is_empty() { String::new() } else { format!(" in context {context:?}") };
            found.push(format!("{catalogue} lines {first} and {}: {kind} {key:?}{within}", n + 1));
        }
    }
    found
}

fn in_two(catalogues: &[(&str, &str)]) -> Vec<String> {
    let mut first = HashMap::new();
    let mut found = Vec::new();
    for (catalogue, text) in catalogues {
        for line in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let cols: Vec<&str> = line.split('\t').collect();
            let [kind, context, key, _] = cols.as_slice() else { continue };
            let context = if *kind == "plural" { "" } else { context };
            let holder = *first.entry((kind.to_string(), context.to_string(), key.to_string())).or_insert(*catalogue);
            if holder != *catalogue {
                let within = if context.is_empty() { String::new() } else { format!(" in context {context:?}") };
                found.push(format!("{holder} and {catalogue}: {kind} {key:?}{within}"));
            }
        }
    }
    found
}

#[test]
fn a_key_in_two_catalogues_is_named_with_both() {
    let shell = "# A header\nstr\t\tFile\tDatei\nplural\t\t{n} day ago\ta|b\nstr\tmacOS\tFile\tAblage\n";
    let er = "str\t\tTable\tTabelle\nstr\tmenu\tFile\tDatei\nplural\tx\t{n} day ago\ta|b\n";
    let uml = "str\t\tFile\tDatei\nstr\tmacOS\tFile\tAblage\nstr\t\tTable\tTabelle\n";
    let found = in_two(&[("de.tsv", shell), ("er/de.tsv", er), ("uml/de.tsv", uml)]);
    assert_eq!(
        found,
        [
            "de.tsv and er/de.tsv: plural \"{n} day ago\"",
            "de.tsv and uml/de.tsv: str \"File\"",
            "de.tsv and uml/de.tsv: str \"File\" in context \"macOS\"",
            "er/de.tsv and uml/de.tsv: str \"Table\""
        ]
    );
    assert!(in_two(&[("de.tsv", shell), ("er/de.tsv", "str\t\tTable\tTabelle\n")]).is_empty(), "keys of their own are no duplicates");
}

#[test]
fn a_key_twice_in_a_catalogue_is_named_with_both_lines() {
    let text = "# A header\nstr\t\tFile\tFile\nstr\tmacOS\tFile\tFile\nplural\t\t{n} day ago\ta|b\nstr\t\tFile\tDatei\nplural\tx\t{n} day ago\ta|b\nplural\t\tFile\ta|b\nstr\tmacOS\tFile\tAblage\n";
    let found = duplicates("xx.tsv", text);
    assert_eq!(
        found,
        [
            "xx.tsv lines 2 and 5: str \"File\"",
            "xx.tsv lines 4 and 6: plural \"{n} day ago\"",
            "xx.tsv lines 3 and 8: str \"File\" in context \"macOS\""
        ]
    );
}

#[test]
fn every_complete_catalogue_has_every_row() {
    let (strings, plurals) = required();
    assert!(!strings.is_empty(), "the scan found nothing; the scanner is broken");
    let twice: Vec<String> = LANGUAGES.iter().flat_map(catalogues_of).flat_map(|(name, text)| duplicates(&name, text)).collect();
    assert!(twice.is_empty(), "{} key(s) are in a catalogue twice; keep one row of each:\n{}", twice.len(), twice.join("\n"));
    let shared: Vec<String> = LANGUAGES
        .iter()
        .flat_map(|lang| in_two(&catalogues_of(lang).iter().map(|(name, text)| (name.as_str(), *text)).collect::<Vec<_>>()))
        .collect();
    assert!(shared.is_empty(), "{} key(s) are in two catalogues of a language; keep the row where it is read:\n{}", shared.len(), shared.join("\n"));
    for lang in LANGUAGES {
        let c = parsed(lang);
        assert!(!c.strings.is_empty(), "{} unpacked empty", lang.code);
        let mut missing = Vec::new();
        missing.extend(strings.iter().filter(|k| !c.strings.contains_key(*k)).map(|(ctx, s)| format!("str\t{ctx}\t{s}")));
        missing.extend(plurals.iter().filter(|k| !c.plurals.contains_key(*k)).map(|k| format!("plural\t\t{k}")));
        if lang.complete {
            assert!(missing.is_empty(), "{} is complete but lacks {} row(s):\n{}", lang.code, missing.len(), missing.join("\n"));
        } else if !missing.is_empty() {
            println!("{}: {} gap(s), reported, not failed", lang.code, missing.len());
        }
    }
}

#[test]
fn every_catalogue_row_is_read() {
    let (strings, plurals) = required();
    for (catalogue, text) in LANGUAGES.iter().flat_map(catalogues_of) {
        let unread: Vec<&str> = text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter(|line| {
                let cols: Vec<&str> = line.split('\t').collect();
                match cols.as_slice() {
                    ["str", ctx, key, _] => !strings.contains(&(ctx.to_string(), key.to_string())),
                    ["plural", _, key, _] => !plurals.iter().any(|p| p == key),
                    _ => true,
                }
            })
            .collect();
        assert!(unread.is_empty(), "{catalogue} has {} row(s) nothing reads:\n{}", unread.len(), unread.join("\n"));
    }
}

#[test]
fn every_row_is_in_the_catalogue_of_the_code_that_reads_it() {
    let mut readers: HashMap<Key, std::collections::BTreeSet<Reader>> = HashMap::new();
    for (key, reader) in reads().into_iter().filter(|(_, reader)| *reader != Reader::Test) {
        readers.entry(key).or_default().insert(reader);
    }
    let parts = crate::SCREENS.parts();
    let found = |reader: Reader| readers.values().any(|by| by.contains(&reader));
    assert!(
        found(Reader::Interfaces) && (0..parts.len()).all(|part| found(Reader::Notation(part))),
        "the scan found no reader in the interfaces' or some notation's code; the scanner is broken"
    );
    let name = |reader: &Reader| match reader {
        Reader::Notation(part) => parts[*part].ui.catalogues()[0].catalogue.split('/').next().unwrap_or_default().to_string(),
        Reader::Interfaces => "shell-api".to_string(),
        _ => "the shell".to_string(),
    };
    let mut wrong = Vec::new();
    for (holder, table) in every_table() {
        for rows in table {
            for line in rows.text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
                let cols: Vec<&str> = line.split('\t').collect();
                let [kind, context, key, _] = cols.as_slice() else { continue };
                let by: Vec<&Reader> = readers.get(&key_of(kind, context, key)).into_iter().flatten().collect();
                let home = match by.as_slice() {
                    [Reader::Notation(part)] => Reader::Notation(*part),
                    [Reader::Interfaces] => Reader::Interfaces,
                    _ => Reader::Shell,
                };
                if home != holder {
                    let names: Vec<String> = by.iter().map(|reader| name(reader)).collect();
                    let read = if names.is_empty() { "no code but a test".to_string() } else { names.join(" and ") };
                    wrong.push(format!("{}: {kind} {key:?} is read by {read}; it belongs in {}'s catalogue", named(holder, rows), name(&home)));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} row(s) are not in the catalogue of the code that reads them:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn a_files_code_is_whose_crate_it_names_and_its_tests_are_a_tests() {
    let (er, uml) = (reader_of("archforge_er"), reader_of("archforge_uml"));
    assert!(matches!(er, Reader::Notation(_)) && matches!(uml, Reader::Notation(_)) && er != uml, "{er:?} and {uml:?}");
    assert_eq!(reader_of("use archforge_er::ENTITY;\nuse archforge_uml::CLASS;"), Reader::Shell, "both notations' crates");
    assert_eq!(reader_of("use archforge_core::LINK;"), Reader::Shell, "no notation's crate");
    assert_eq!(reader_of("archforge_ers::X; my_archforge_er::X"), Reader::Shell, "a longer name is another crate's");
    let commented = "use archforge_er::ENTITY;\n// as archforge_uml::CLASS does\n/* outer /* archforge_uml */ archforge_uml */\nfn f() {}\n";
    assert_eq!(reader_of(commented), er, "another notation's crate only in comments");
    let quoted =
        "use archforge_er::ENTITY;\nconst S: &str = \"\\\" archforge_uml\";\nconst R: &str = r#\"\" archforge_uml\"#;\nconst C: char = '\"';\n";
    assert_eq!(reader_of(quoted), er, "another notation's crate only in literals");
    assert_eq!(reader_of("fn f<'a>(x: &'a str) -> &'a str { x }\nuse archforge_er::ENTITY;\n"), er, "a lifetime is no literal");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/ui-egui/src");
    let code = "use archforge_core::LINK;\nfn f() { tr(\"Open\"); }\n\n";
    let tests = "#[cfg(test)]\n/// The tests.\n#[allow(clippy::unwrap_used)]\nmod tests {\n    use archforge_er::ENTITY;\n    fn g() -> (char, &'static str) { ('}', \"}\") }\n}";
    let after = "\n\nfn h() { tr(\"Close\"); }\n";
    let text = format!("{code}{tests}{after}");
    assert_eq!(split(&root.join("canvas.rs"), &text), [(Reader::Shell, format!("{code}{after}")), (Reader::Test, tests.to_string())]);
    for file in [
        "tests.rs",
        "tests/edit_menu.rs",
        "../../../apps/archforge/src/offscreen.rs",
        "../../../apps/archforge/src/offscreen/versions.rs",
        "../../../apps/archforge/src/acceptance.rs",
    ] {
        assert!(test_only(&root.join(file)), "{file} is built for the tests alone");
    }
    for file in
        ["canvas.rs", "lib.rs", "change_view/summary.rs", "../../../apps/archforge/src/agents/mod.rs", "../../../apps/archforge/src/macos_menu.rs"]
    {
        assert!(!test_only(&root.join(file)), "{file} is built for the app");
    }
}

#[test]
fn model_words_are_the_catalogues_rows_in_the_language_shown() {
    let _shell = Shell::new(Services::default(), &archforge_notations::NOTATIONS, &crate::SCREENS);
    use archforge_mof::{DataId, DataKind, TypeRef};
    use archforge_ui_egui::model_words::{kind_label, literal_label, property_label};
    let universe = archforge_notations::NOTATIONS.universe().unwrap();
    let row = |lang: &str, context: &str, key: &str| {
        let language = LANGUAGES.iter().find(|l| l.code == lang).unwrap();
        parsed(language).strings[&(context.to_string(), key.to_string())].clone()
    };
    let data = |prop| match universe.prop(prop).unwrap().ty {
        TypeRef::Data(ty) => ty,
        other => panic!("{other:?} is no data type"),
    };
    let visibility: DataId = data(archforge_uml::named_element::VISIBILITY);
    let DataKind::Enumeration(literals) = &universe.data_type(visibility).unwrap().kind else { panic!("VisibilityKind is an enumeration") };
    let package = u32::try_from(literals.iter().position(|l| &**l == "package").unwrap()).unwrap();
    set_language("de");
    let german = |key: &str| row("de", "", key);
    let uis = crate::SCREENS.notation_uis();
    assert_eq!(property_label(uis, &universe, archforge_uml::classifier::IS_ABSTRACT), Some(german("Is abstract")));
    assert_ne!(german("Is abstract"), "Is abstract", "the row checked is really a translation");
    assert_eq!(property_label(uis, &universe, archforge_er::foreign_key::ON_DELETE), Some(german("On delete")));
    assert_eq!(literal_label(uis, &universe, visibility, package), Some(german("Package")));
    assert_eq!(kind_label(uis, &universe, archforge_uml::INTERFACE_REALIZATION), german("Interface realization"));
    assert_eq!(kind_label(uis, &universe, archforge_er::ENTITY), german("Table"));
    for (class, word) in [
        (archforge_er::ATTRIBUTE, "Column"),
        (archforge_er::GENERALIZATION, "Subtype"),
        (archforge_uml::PROPERTY, "Attribute"),
        (archforge_uml::ENUMERATION_LITERAL, "Literal"),
    ] {
        assert_eq!(kind_label(uis, &universe, class), german(word), "{word}");
    }
    assert_eq!(kind_label(uis, &universe, archforge_uml::GENERALIZATION), german("Generalization"), "UML's keeps its name");
    assert_eq!(kind_label(uis, &universe, archforge_diagram::DEFAULT_DIAGRAM_BINDING), german("Default diagram"));
    assert_eq!(kind_label(uis, &universe, archforge_uml::ACTOR), german("Actor"));
    assert_eq!(kind_label(uis, &universe, archforge_uml::USE_CASE), german("Use case"));
    assert_eq!(kind_label(uis, &universe, archforge_uml::COMPONENT), german("Component"));
    assert_eq!(kind_label(uis, &universe, archforge_uml::ARTIFACT), german("Element"));
    assert_eq!(kind_label(uis, &universe, archforge_diagram::NODE), german("Element"));
    assert_eq!(literal_label(uis, &universe, visibility, u32::MAX), None);
    assert_eq!(literal_label(uis, &universe, data(archforge_uml::comment::BODY), 0), None, "a string is no enumeration");
    assert_eq!(property_label(uis, &universe, archforge_diagram::style::FILL), None);
    assert_eq!(literal_label(uis, &universe, data(archforge_diagram::style::ROUTING), 0), None);
    set_language("ja");
    assert_eq!(kind_label(uis, &universe, archforge_uml::PROFILE), row("ja", "uml", "Profile"));
    assert_ne!(row("ja", "uml", "Profile"), row("ja", "", "Profile"), "the two rows differ here, so the check can tell them apart");
    set_language("en");
}

#[test]
fn model_words_are_said_for_the_core_and_the_notations_given() {
    let _shell = Shell::new(Services::default(), &archforge_notations::NOTATIONS, &crate::SCREENS);
    use archforge_mof::{DataKind, TypeRef};
    use archforge_ui_egui::model_words::{literal_label, property_label, words};
    let universe = archforge_notations::NOTATIONS.universe().unwrap();
    let german = |key: &str| parsed(LANGUAGES.iter().find(|l| l.code == "de").unwrap()).strings[&(String::new(), key.to_string())].clone();
    let first_literal = |prop| {
        let TypeRef::Data(ty) = universe.prop(prop).unwrap().ty else { panic!("{prop:?} is no data") };
        let DataKind::Enumeration(literals) = &universe.data_type(ty).unwrap().kind else { panic!("{prop:?} is no enumeration") };
        (ty, words(&literals[0]))
    };
    let er_only: &[&'static dyn NotationUi] = &[archforge_er_ui::ER.ui];
    let (on_delete, no_action) = first_literal(archforge_er::foreign_key::ON_DELETE);
    let (visibility, _) = first_literal(archforge_uml::named_element::VISIBILITY);
    let (link_kind, trace) = first_literal(archforge_core::link::KIND);
    set_language("de");
    assert_eq!(property_label(er_only, &universe, archforge_er::foreign_key::ON_DELETE), Some(german("On delete")));
    assert_eq!(literal_label(er_only, &universe, on_delete, 0), Some(german(&no_action)));
    assert_eq!(property_label(er_only, &universe, archforge_core::link::KIND), Some(german("Kind")));
    assert_eq!(literal_label(er_only, &universe, link_kind, 0), Some(german(&trace)));
    assert_eq!(property_label(er_only, &universe, archforge_uml::classifier::IS_ABSTRACT), None);
    assert_eq!(literal_label(er_only, &universe, visibility, 0), None);
    assert_eq!(property_label(&[], &universe, archforge_er::foreign_key::ON_DELETE), None);
    assert_eq!(property_label(&[], &universe, archforge_core::link::KIND), Some(german("Kind")));
    set_language("en");
}

#[test]
fn every_class_the_notations_create_has_a_kind_word() {
    let universe = archforge_notations::NOTATIONS.universe().unwrap();
    let word = |constant: &str| {
        let mut parts = constant.split('_').map(|p| p.to_lowercase());
        let first = parts.next().unwrap_or_default();
        std::iter::once(first[..1].to_uppercase() + &first[1..]).chain(parts).collect::<Vec<_>>().join(" ")
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for dir in ["crates/uml/src", "crates/er/src", "crates/core/src"] {
        sources(&root.join(dir), &mut files);
    }
    let mut created = std::collections::BTreeSet::new();
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        for (at, _) in text.match_indices(".create(") {
            let argument: String = text[at + ".create(".len()..].chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':').collect();
            let constant = argument.rsplit("::").next().unwrap_or_default();
            if !constant.is_empty() && constant.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
                created.insert(word(constant));
            }
        }
    }
    assert!(created.contains("Interface realization"), "the scan found {created:?}; the scanner is broken");
    let kinds: Vec<String> = archforge_ui_egui::testing::kind_classes(crate::SCREENS.notation_uis())
        .iter()
        .map(|c| archforge_ui_egui::model_words::words(&universe.class(*c).unwrap().name))
        .collect();
    for class in created.iter().filter(|c| !["Node", "Edge", "Label", "Default diagram binding"].contains(&c.as_str())) {
        assert!(kinds.contains(class), "the notations create {class}, which has no kind word; add it to its notation's created_classes");
    }
    for class in &archforge_ui_egui::testing::kind_classes(crate::SCREENS.notation_uis()) {
        let known = universe.class(*class).unwrap();
        assert!(!known.is_abstract && class.metamodel() != archforge_diagram::INDEX, "{} cannot be an element's kind", known.name);
    }
}

#[test]
fn every_reason_a_command_is_not_available_has_its_row() {
    let ids = || {
        let mut n: u128 = 0;
        Box::new(move || {
            n += 1;
            archforge_mof::Uuid(n.to_le_bytes())
        })
    };
    let options = archforge_engine::Options::default();
    let rootless = archforge_notations::NOTATIONS.store(ids()).unwrap();
    let rootless = archforge_engine::Session::with_view(
        archforge_notations::NOTATIONS.registry().unwrap(),
        rootless,
        1,
        options,
        archforge_notations::NOTATIONS.view(),
    );
    let new = archforge_notations::NOTATIONS.new_project_session("Shop", ids()).unwrap();
    set_language("en");
    let mut reasons = std::collections::BTreeSet::new();
    for session in [&rootless, &new] {
        reasons.extend(session.registry().infos(&session.facts()).into_iter().filter_map(|i| i.disabled_reason));
    }
    for reason in &reasons {
        assert_eq!(
            archforge_shell_api::engine_said::disabled(crate::SCREENS.notation_uis(), reason).as_deref(),
            Some(*reason),
            "no row keyed by {reason:?}"
        );
    }
    assert_eq!(reasons.len(), 28, "the reasons found: {reasons:?}");
}
