use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[path = "../shell-api/src/i18n/check.rs"]
mod check;

const FACES: &[(&str, &str)] = &[("Inter", "Regular"), ("Inter", "SemiBold")];

fn main() {
    faces();
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let i18n = Path::new(&manifest).join("src").join("i18n");
    println!("cargo:rerun-if-changed={}", i18n.display());
    let Ok(entries) = std::fs::read_dir(&i18n) else { return };
    catalogues(&i18n, entries);
}

fn catalogues(dir: &Path, entries: std::fs::ReadDir) {
    for entry in entries {
        let (path, folder) = match entry.and_then(|entry| Ok((entry.path(), entry.file_type()?.is_dir()))) {
            Ok(found) => found,
            Err(e) => listing_failed(dir, &e),
        };
        if folder {
            match std::fs::read_dir(&path) {
                Ok(entries) => catalogues(&path, entries),
                Err(e) => listing_failed(&path, &e),
            }
            continue;
        }
        if path.extension().is_none_or(|e| e != "tsv") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        if let Some((line, cols)) = check::malformed_row(&text) {
            println!("cargo:warning={}:{line}: a catalogue row has 4 tab-separated columns, found {cols}", path.display());
            std::process::exit(1);
        }
    }
}

fn listing_failed(dir: &Path, e: &std::io::Error) -> ! {
    println!("cargo:warning={}: the catalogues were not all listed, so they cannot all be checked: {e}", dir.display());
    std::process::exit(1);
}

fn faces() {
    println!("cargo:rerun-if-env-changed=CRAFT_FONTS_DIR");
    println!("cargo:rerun-if-env-changed=CRAFT_FONTS_REQUIRED");
    let mut src = String::from("pub static FACES: &[Face] = &[\n");
    if let Some(dir) = std::env::var_os("CRAFT_FONTS_DIR").map(PathBuf::from) {
        match listed_faces(&dir) {
            Ok(entries) => src.push_str(&entries),
            Err(e) if std::env::var_os("CRAFT_FONTS_REQUIRED").is_some() => {
                println!("cargo:warning=CRAFT_FONTS_DIR={}: {e}", dir.display());
                std::process::exit(1);
            }
            Err(e) => println!("cargo:warning=building without the fonts input: CRAFT_FONTS_DIR={}: {e}", dir.display()),
        }
    }
    src.push_str("];\n");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("faces.rs");
    if let Err(e) = std::fs::write(&out, src) {
        println!("cargo:warning=could not write the faces: {e}");
        std::process::exit(1);
    }
}

const MANIFESTS: &[&str] = &["manifest.txt", "latin-manifest.txt"];

fn listed_faces(dir: &Path) -> Result<String, String> {
    let mut text = String::new();
    for name in MANIFESTS {
        let manifest = dir.join("fonts").join(name);
        println!("cargo:rerun-if-changed={}", manifest.display());
        match std::fs::read_to_string(&manifest) {
            Ok(t) => text.push_str(&t),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", manifest.display())),
        }
        text.push('\n');
    }
    let mut out = String::new();
    let mut found = 0;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let fields: Vec<&str> = line.split(" | ").map(str::trim).collect();
        let [family, style, file, ..] = fields.as_slice() else {
            return Err(format!("malformed manifest line: {line}"));
        };
        if !FACES.contains(&(*family, *style)) {
            continue;
        }
        let path = dir.join(file).canonicalize().map_err(|e| format!("{file}: {e}"))?;
        println!("cargo:rerun-if-changed={}", path.display());
        let _ = writeln!(out, "    Face {{ family: {family:?}, style: {style:?}, bytes: include_bytes!({:?}) }},", path.display().to_string());
        found += 1;
    }
    if found < FACES.len() {
        return Err(format!("the manifest lists {found} of the faces {FACES:?}"));
    }
    Ok(out)
}
