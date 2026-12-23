//! Native builds embed the assets; the web client fetches them from
//! `FISHING_URL_*`, tagged with a hash of their bytes so a browser never
//! pairs a new wasm with a stale cached file.

use std::path::Path;

fn main() {
    let dir = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets");
    for (name, file) in [("FIGURES", "figures.bin"), ("MODELS", "models.bin")] {
        let path = dir.join(file);
        println!("cargo::rerun-if-changed={}", path.display());
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        println!(
            "cargo::rustc-env=FISHING_URL_{name}=assets/{file}?v={:016x}",
            fnv1a(&bytes)
        );
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}
