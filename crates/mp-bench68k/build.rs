//! PC build of the bench: compiles the whole C reference core (`out/ref` or `$MP_REF_DIR`), with the symbols of
//! `symbols.txt` renamed `ref_*`. The other modules keep their names: `laws.c` needs `cohab.c`, `regions.c` needs `sim.c`.
//! For the 68000 nothing is compiled here: the reference is built by the GCC of SGDK.

use std::path::{Path, PathBuf};

// The parser of `symbols.txt`, shared with the bench and its driver.
#[allow(dead_code)]
#[path = "src/report.rs"]
mod report;

fn c_files(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}; run `make ref` first", dir.display()));
    let mut files: Vec<PathBuf> = entries
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "c"))
        .collect();
    files.sort();
    files
}

fn main() {
    println!("cargo:rerun-if-env-changed=MP_REF_DIR");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=symbols.txt");
    println!("cargo:rerun-if-changed=src/report.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "none" {
        return;
    }
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let ref_dir = std::env::var("MP_REF_DIR").unwrap_or_else(|_| "out/ref".into());
    let src = root.join(ref_dir).join("src");
    let mut build = cc::Build::new();
    build.include(&src).std("c99").opt_level(1).warnings(false);
    for (_, s) in report::NAMES {
        build.define(s, format!("ref_{s}").as_str());
    }
    for dir in ["sim", "content"] {
        println!("cargo:rerun-if-changed={}", src.join(dir).display());
        for f in c_files(&src.join(dir)) {
            build.file(f);
        }
    }
    build.compile("mp_bench_reference_c");
}
