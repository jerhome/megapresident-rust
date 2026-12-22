//! Exit codes of the `scan68k` binary: 0 clean, 1 findings, 2 unusable input.

use std::io::Write;
use std::process::{Command, Stdio};

fn run(args: &[&str], input: &str) -> (Option<i32>, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_scan68k"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn scan68k");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write stdin");
    let out = child.wait_with_output().expect("wait");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

const HEAD: &str = "In archive x.a:\n\nx.o:     file format elf32-m68k\n\nDisassembly of section .text.f:\n\n00000000 <f>:\n";

#[test]
fn real_listing_exits_zero() {
    let (code, out, _) = run(&[], include_str!("mpcore.objdump"));
    assert_eq!(code, Some(0));
    assert!(out.contains("clean"));
}

#[test]
fn finding_exits_one() {
    let body = "   0:\t9fc0           \tsubal %d0,%sp\n   2:\t4e71           \tsubb #24,%d0\n   4:\t2001           \tmovel %d1,%d0\n   6:\t6200 0010      \tbhiw 18 <f+0x18>\n";
    let (code, out, err) = run(&[], &format!("{HEAD}{body}"));
    assert_eq!(code, Some(1), "{out} {err}");
    assert!(out.contains("ccr-clobbered"));
}

#[test]
fn no_instruction_exits_two() {
    let (code, _, err) = run(&[], "x.o:     file format elf32-m68k\n");
    assert_eq!(code, Some(2));
    assert!(err.contains("no instruction"));
}

#[test]
fn not_a_listing_and_bad_argument_exit_two() {
    assert_eq!(run(&[], "hello\n").0, Some(2));
    assert_eq!(run(&["--bogus"], "").0, Some(2));
}
