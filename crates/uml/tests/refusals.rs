//! What UML's commands refuse carries its reason typed wherever a person can meet it in a screen, so
//! that the screen says it in the language chosen (AR-1052): every refusal of the crate's sources is
//! typed or named as one no screen meets, and what stands where Archforge would make a package or a
//! built-in type of its own is typed with its kind and its name. That each reason has its words is
//! held in the app's tests, which know the screens.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::path::{Path, PathBuf};

use archforge_diagram::ProjectView;
use archforge_engine::{EngineError, Options, Reason, Session};
use archforge_mof::{ClassId, CompositeSlabs, Obj, PropId, Store, Uuid, Value};
use archforge_uml::{ALONE, registry};
use serde_json::{Value as Json, json};

/// The `.rs` files under `dir` that people write, the generated metamodel aside.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
        let path = entry.path();
        if path.is_dir() {
            if !path.ends_with("generated") {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// `code` without its comments, and with what its string literals hold blanked, each byte in its place.
fn code_only(code: &str) -> String {
    let (bytes, mut out, mut i) = (code.as_bytes(), code.as_bytes().to_vec(), 0);
    let blank = |out: &mut Vec<u8>, from: usize, to: usize| {
        out[from..to].iter_mut().filter(|b| **b != b'\n').for_each(|b| *b = b' ');
    };
    while i < bytes.len() {
        let from = i;
        match bytes[i] {
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                i += code[i..].find('\n').unwrap_or(code.len() - i);
                blank(&mut out, from, i);
            }
            b'"' => {
                i += 1;
                while bytes[i] != b'"' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                blank(&mut out, from + 1, i);
                i += 1;
            }
            // A character, which may be a quote, a slash or a bracket; a lifetime has no closing quote.
            b'\'' => {
                let len = if bytes.get(i + 1) == Some(&b'\\') { 4 } else { 2 + code[i + 1..].chars().next().map_or(0, char::len_utf8) };
                if bytes.get(i + len - 1) == Some(&b'\'') {
                    blank(&mut out, from + 1, i + len - 1);
                    i += len;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    String::from_utf8(out).unwrap()
}

/// What follows the call whose opening bracket is at `open` in `code`.
fn after_call(code: &str, open: usize) -> &str {
    let mut depth = 0;
    for (at, b) in code.bytes().enumerate().skip(open) {
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return code[at + 1..].trim_start();
        }
    }
    ""
}

/// Every refusal the crate's commands make that says nothing about itself, by its file and line: one made
/// with `refuse`, or the engine's own constructors, and not typed with `because`.
fn untyped(file: &str, code: &str) -> Vec<String> {
    let code = code_only(code);
    let code = code.split("#[cfg(test)]\nmod ").next().unwrap();
    // The constructors themselves, each of which says when it is taken.
    let made = |at: usize| {
        let of = |maker: &str| code[..at].rfind(maker).is_some_and(|from| !code[from..at].contains("\n}\n"));
        file == "commands.rs" && ["fn refuse(", "fn refuse_unseen(", "fn fail(", "fn fault("].into_iter().any(of)
    };
    let mut out = Vec::new();
    for call in ["refuse(", "CommandError::new(", "CommandError::about("] {
        for (at, _) in code.match_indices(call) {
            let before = &code[..at];
            let another = before.chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') || before.ends_with("fn ");
            if !another && !made(at) && !after_call(code, at + call.len() - 1).starts_with(".because(") {
                out.push(format!("{file}:{}", before.matches('\n').count() + 1));
            }
        }
    }
    out
}

/// Every refusal of a UML command a screen can meet has its reason typed, so that it is said in the
/// language chosen (AR-1052): `refuse` and the engine's constructors are followed by `because`. A new
/// refusal either is typed, or says with `refuse_unseen` or `fault` that no screen meets it. The scan
/// finds the ones that say nothing.
#[test]
fn every_refusal_a_screen_can_meet_has_its_reason_typed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let (mut found, mut typed) = (Vec::new(), 0);
    for file in files {
        let code = std::fs::read_to_string(&file).unwrap();
        typed += code_only(&code).matches("refuse(").count();
        found.extend(untyped(&file.strip_prefix(&root).unwrap().display().to_string(), &code));
    }
    assert!(typed > 200, "the scan reads the commands: {typed} refusals");
    assert!(found.is_empty(), "type the reason with because(Reason::…), or say with refuse_unseen(…) that no screen meets it: {found:#?}");

    let sample = r#"
fn f() {
    // refuse("in a comment", "none")
    let typed = refuse("a", format!("({} \" .because(", 'x')).because(Reason::Gone);
    let also = CommandError::about("b", ")")
        .because(Reason::Gone);
    let said = refuse_unseen("c", "none");
    let bare = refuse("d", "bare).because(");
    let new = CommandError::new(format!("{}", '"'));
}
#[cfg(test)]
mod tests {
    fn g() { refuse("e", "a test's"); }
}
"#;
    assert_eq!(untyped("sample.rs", sample), ["sample.rs:8", "sample.rs:9"], "only what says nothing is found");
}

type S = Session<Store, ProjectView>;

/// A session over a model named Shop that `shape` fills in first.
fn session(shape: impl FnOnce(&mut Store, Obj)) -> S {
    let mut n = 0u64;
    let ids = Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    });
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = archforge_diagram::with_slabs(
        CompositeSlabs::new()
            .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
            .unwrap()
            .with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default()))
            .unwrap(),
    )
    .unwrap();
    let mut st = Store::new(universe, Box::new(slabs), ids);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Shop")).unwrap();
    shape(&mut st, model);
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// Something of `class` named `name`, held by `owner` in its list `list`.
fn held(st: &mut Store, (owner, list): (Obj, PropId), class: ClassId, name: &str) -> Obj {
    let made = st.create(class).unwrap();
    st.set(made, archforge_uml::named_element::NAME, Value::str(name)).unwrap();
    st.push(owner, list, Value::Ref(made)).unwrap();
    made
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

/// Where something else has the name of what Archforge would make, the step is refused with what it is,
/// its name and the parameter the step gave, typed (AR-1052, found by AR-998): a profile where the root
/// package or Types would be made, and a class where Types keeps the built-in types.
#[test]
fn what_stands_where_archforge_would_make_its_own_is_typed() {
    use archforge_core::model::MEMBER;
    use archforge_uml::package::PACKAGED_ELEMENT;
    let refused = |s: &mut S, cmd: &str, p: Json| match s.execute(cmd, &p) {
        Err(EngineError::Failed { error, .. }) => (error.key, error.reason),
        other => panic!("{cmd} {p}: {other:?}"),
    };
    let taken = |name: &str| Some(Reason::OwnPackageTaken { kind: "profile", name: name.into() });

    let mut s = session(|st, model| _ = held(st, (model, MEMBER), archforge_uml::PROFILE, "shop"));
    assert_eq!(refused(&mut s, "uml.package.add", json!({ "name": "Sales" })), (None, taken("shop")));

    let mut s = session(|_, _| {});
    run(&mut s, "uml.profile.add", json!({ "name": "types" }));
    let package = run(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let class = run(&mut s, "uml.class.add", json!({ "package": package, "name": "Order" }));
    let integer = json!({ "class": class, "name": "count", "type": "Integer" });
    assert_eq!(refused(&mut s, "uml.attribute.add", integer), (Some("type".into()), taken("types")));

    let mut order = None;
    let mut s = session(|st, model| {
        let root = held(st, (model, MEMBER), archforge_uml::PACKAGE, "Shop");
        let [types, sales] = ["Types", "Sales"].map(|name| held(st, (root, PACKAGED_ELEMENT), archforge_uml::PACKAGE, name));
        held(st, (types, PACKAGED_ELEMENT), archforge_uml::CLASS, "Integer");
        order = Some(held(st, (sales, PACKAGED_ELEMENT), archforge_uml::CLASS, "Order"));
    });
    let class = s.doc().uuid(order.unwrap()).unwrap().to_string();
    let refusal = refused(&mut s, "uml.attribute.add", json!({ "class": class, "name": "count", "type": "Integer" }));
    assert_eq!(refusal, (Some("type".into()), Some(Reason::BuiltInTaken { kind: "class", name: "Integer".into() })));
}
