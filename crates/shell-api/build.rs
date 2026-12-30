use std::path::Path;

#[path = "src/i18n/check.rs"]
mod check;

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let i18n = Path::new(&manifest).join("src").join("i18n");
    println!("cargo:rerun-if-changed={}", i18n.display());
    let entries = match std::fs::read_dir(&i18n) {
        Ok(entries) => entries,
        Err(e) => listing_failed(&i18n, &e),
    };
    for entry in entries {
        let path = match entry {
            Ok(entry) => entry.path(),
            Err(e) => listing_failed(&i18n, &e),
        };
        if path.extension().is_none_or(|e| e != "tsv") {
            continue;
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) => {
                println!("cargo:warning={}: the catalogue could not be read, so it cannot be checked: {e}", path.display());
                std::process::exit(1);
            }
        };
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
