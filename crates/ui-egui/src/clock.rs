#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn now() -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn the_shell_reads_the_wall_clock_only_here() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for (file, callers) in [("home.rs", 1), ("lib.rs", 2)] {
            let text = std::fs::read_to_string(src.join(file)).unwrap();
            assert_eq!(text.matches("crate::clock::now()").count(), callers, "{file} records the time through the clock");
            assert!(!text.contains("SystemTime"), "{file} reads the system's clock itself");
        }
    }
}
