//! ADR 0003: no exported `extern "C"` function returns a pointer (LLVM returns it in a0,
//! GCC reads d0). Scans the sources of mp-ffi, since the return register is not observable
//! from a host test.

use std::fs;
use std::path::{Path, PathBuf};

/// Return types that come back in an address register on the 68000, or hide a pointer.
fn is_pointer_like(ret: &str) -> bool {
    let ret = ret.trim();
    [
        "*",
        "&",
        "Option<&",
        "Option<NonNull",
        "NonNull",
        "Option<fn",
        "fn(",
        "extern",
        "unsafe extern",
    ]
    .iter()
    .any(|p| ret.starts_with(p))
        || ret.contains("NonNull<")
}

/// `(name, return type)` of every `extern "C"` function defined in `src` (not imported).
fn extern_c_fns(src: &str) -> Vec<(String, String)> {
    let code = strip_comments(src);
    let mut out = Vec::new();
    let mut rest = code.as_str();
    while let Some(i) = rest.find("extern") {
        rest = &rest[i + "extern".len()..];
        let after = rest.trim_start();
        let Some(abi_end) = after.strip_prefix('"').and_then(|a| a.find('"')) else {
            continue;
        };
        let abi = &after[1..=abi_end];
        if !(abi == "C" || abi.starts_with("C-")) {
            continue;
        }
        let Some(sig) = after[abi_end + 2..].trim_start().strip_prefix("fn ") else {
            continue; // `extern "C" { ... }` imports, or a fn pointer type
        };
        let name: String = sig
            .trim_start()
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        let Some(open) = sig.find('(') else { continue };
        let mut depth = 0usize;
        let mut close = None;
        for (j, c) in sig[open..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(open + j);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(close) = close else { continue };
        let tail = &sig[close + 1..];
        let end = tail.find(['{', ';']).unwrap_or(tail.len());
        let head = tail[..end].split(" where ").next().unwrap_or("");
        let ret = head
            .trim()
            .strip_prefix("->")
            .map(str::trim)
            .unwrap_or("()");
        out.push((name, ret.to_owned()));
    }
    out
}

fn strip_comments(src: &str) -> String {
    src.lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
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
fn no_export_returns_a_pointer() {
    let mut files = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut seen = 0;
    let mut bad = Vec::new();
    for f in &files {
        for (name, ret) in extern_c_fns(&fs::read_to_string(f).expect("read source")) {
            seen += 1;
            if is_pointer_like(&ret) {
                bad.push(format!("{}: {name} -> {ret}", f.display()));
            }
        }
    }
    assert!(
        seen >= 4,
        "scanner found only {seen} extern \"C\" fns: is it broken?"
    );
    assert!(
        bad.is_empty(),
        "exports returning a pointer (ADR 0003):\n{}",
        bad.join("\n")
    );
}

#[test]
fn scanner_flags_pointer_returns() {
    let src = r#"
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn ok(r: *mut Rng, f: extern "C" fn(u8) -> u8) -> u16 { 0 }
        pub extern "C" fn unit(x: u8) {}
        pub unsafe extern "C" fn bad_raw(r: *mut Rng)
            -> *mut Rng { r }
        pub extern "C-unwind" fn bad_ref() -> &'static Rng { &R }
        pub extern "C" fn bad_opt() -> Option<NonNull<Rng>> { None }
        unsafe extern "C" { fn imported() -> *const u8; }
        // pub extern "C" fn commented() -> *const u8 {}
    "#;
    let fns = extern_c_fns(src);
    let names: Vec<_> = fns.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["ok", "unit", "bad_raw", "bad_ref", "bad_opt"]);
    let flagged: Vec<_> = fns
        .iter()
        .filter(|(_, r)| is_pointer_like(r))
        .map(|(n, _)| n.as_str())
        .collect();
    assert_eq!(flagged, ["bad_raw", "bad_ref", "bad_opt"]);
}
