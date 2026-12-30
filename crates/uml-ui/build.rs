use std::path::Path;

#[path = "../shell-api/src/i18n/check.rs"]
mod check;

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let i18n = Path::new(&manifest).join("src").join("i18n");
    println!("cargo:rerun-if-changed={}", i18n.display());
    catalogues(&i18n);
}

fn catalogues(dir: &Path) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => listing_failed(dir, &e),
    };
    for entry in entries {
        let (path, folder) = match entry.and_then(|entry| Ok((entry.path(), entry.file_type()?.is_dir()))) {
            Ok(found) => found,
            Err(e) => listing_failed(dir, &e),
        };
        if folder {
            catalogues(&path);
            continue;
        }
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
