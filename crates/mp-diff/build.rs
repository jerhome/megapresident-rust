//! Builds the C reference of the translated modules so that it can live next to the Rust code.
//!
//! The reference tree is `out/ref` (made by `make ref`) or `$MP_REF_DIR`. Every exported symbol of the listed
//! modules is renamed with a `-D` option (`rng_next` -> `ref_rng_next`) when compiling:
//!
//! - it needs no tool beyond the C compiler (`objcopy --prefix-symbols` would also rename the references to
//!   libc and to the modules that are not in the list, and is not on every host);
//! - the renaming applies to every file of the list, so a translated module that calls another translated
//!   module reaches the reference version of that module, never the Rust one.
//!
//! To add a module: add its file and its exported symbols (the functions of its header) to `MODULES`, then write
//! its comparisons in `tests/<module>.rs` (see `tests/rng.rs`).

use std::path::{Path, PathBuf};

/// (file under `src/sim/`, exported symbols).
const MODULES: &[(&str, &[&str])] =
    &[("rng.c", &["rng_seed", "rng_next", "rng_below", "rng_range"])];

const PREFIX: &str = "ref_";

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rerun-if-env-changed=MP_REF_DIR");
    println!("cargo:rerun-if-changed=build.rs");
    let ref_dir = match std::env::var("MP_REF_DIR") {
        Ok(d) => manifest.join("../..").join(d),
        Err(_) => manifest.join("../../out/ref"),
    };
    let src = ref_dir.join("src");
    if !src.join("sim").is_dir() {
        panic!(
            "reference C tree not found at {}: run `make ref` first (it extracts tag v4.1 of mega-president \
             into out/ref); lancer make ref",
            ref_dir.display()
        );
    }
    let mut build = cc::Build::new();
    build
        .include(&src)
        .std("c99")
        .opt_level(1)
        .warnings(true)
        .extra_warnings(true)
        .flag_if_supported("-Wno-unused-parameter");
    for (_, symbols) in MODULES {
        for s in *symbols {
            build.define(s, format!("{PREFIX}{s}").as_str());
        }
    }
    for (file, _) in MODULES {
        let path: PathBuf = Path::new(&src).join("sim").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        build.file(path);
    }
    build.compile("mp_reference_c");
}
