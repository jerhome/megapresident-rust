//! ADR 0003: every `#[repr(C)]` structure of mp-core has its entry in the layout table
//! (tools/layout/layout.toml), so that its layout is checked for the 68000.

use std::fs;
use std::path::{Path, PathBuf};

/// Rust paths (`mp_core::module::Name`) of the `#[repr(C)]` structures of one mp-core file.
fn repr_c_structs(module: &str, src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut pending = false;
    for line in src.lines().map(str::trim) {
        if line.starts_with("#[repr(C") {
            pending = true;
        } else if pending && !line.starts_with("#[") && !line.starts_with("///") {
            let decl = line.strip_prefix("pub ").unwrap_or(line);
            if let Some(rest) = decl.strip_prefix("struct ") {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                let sep = if module.is_empty() { "" } else { "::" };
                out.push(format!("mp_core::{module}{sep}{name}"));
            }
            pending = false;
        }
    }
    out
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read src dir") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn every_repr_c_struct_is_in_the_table() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let table =
        fs::read_to_string(root.join("tools/layout/layout.toml")).expect("read layout.toml");
    let src = root.join("crates/mp-core/src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    let mut missing = Vec::new();
    let mut seen = 0;
    for path in files {
        let rel = path
            .strip_prefix(&src)
            .expect("under src")
            .with_extension("");
        let mut parts: Vec<_> = rel
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        if parts.last().is_some_and(|p| p == "mod" || p == "lib") {
            parts.pop();
        }
        let module = parts.join("::");
        for rust in repr_c_structs(&module, &fs::read_to_string(&path).expect("read source")) {
            seen += 1;
            if !table.contains(&format!("rust = \"{rust}\"")) {
                missing.push(rust);
            }
        }
    }
    assert!(
        seen >= 1,
        "no #[repr(C)] structure found in mp-core: is the scanner broken?"
    );
    assert!(
        missing.is_empty(),
        "missing from tools/layout/layout.toml (python3 tools/layout/layout.py --add NAME --rust PATH):\n{}",
        missing.join("\n")
    );
}

#[test]
fn scanner_finds_repr_c_structs() {
    let src = "/// Doc.\n#[repr(C)]\n#[derive(Clone)]\npub struct Rng {\n}\nstruct Plain;\n#[repr(C)]\nstruct Hidden(u8);\n";
    assert_eq!(
        repr_c_structs("rng", src),
        ["mp_core::rng::Rng", "mp_core::rng::Hidden"]
    );
}
