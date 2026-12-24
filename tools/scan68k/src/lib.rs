//! Static checks on the objdump listing of a 68000 object or archive.
//!
//! 1. **Long branches and undecodable words**: opcode `0x6xFF` (Bcc/BRA/BSR with a 32-bit displacement) exists on the
//!    68020+ only, and anything `objdump -m68000` prints as `.short`/`.word`/`.long` in code is not 68000 code.
//! 2. **CCR clobbered between a flag setter and its reader** (LLVM bug #152816, "COPY and copyPhysReg() do not respect
//!    live CCR"): on the 68000 every `MOVE`/`MOVEQ`/`CLR` to a data register or memory rewrites N, Z, V, C, so
//!    `sub; move; bcc` branches on the move. Heuristic, within a basic block: a copy-class instruction (the only kind
//!    LLVM inserts on its own) follows a non-copy flag setter and precedes a reader (Bcc, Scc, DBcc). Instructions
//!    that leave CCR alone (MOVEA, MOVEM, LEA, PEA, ADDA, SUBA, ADDQ/SUBQ to An, JSR, LINK...) are transparent.
//!    A basic block ends at a label, a branch target, an unconditional transfer or a return.
//!
//! LLVM's fix wraps the copy in a save/restore of the codes (`move %sr,<ea>` ... `move <ea>,%ccr`): copies between
//! a save and the matching restore are accepted; an unbalanced restore counts as a plain flag setter.
//!
//! The check can report a legitimate sequence (a copy whose flags the program really wants); it cannot know the
//! intent.
//!
//! Known limits (not covered: LLVM does not emit them for this code base, and a wrong guess would flood the report):
//! - readers other than Bcc/Scc/DBcc: the X bit read by ADDX/SUBX/NEGX/ROXL/ROXR/ABCD/SBCD, TRAPV, and
//!   `move %ccr,<ea>` (taken as a save, never as a reader);
//! - a copy that is itself the flag setter the reader wants: only a non-copy setter opens a window, so
//!   `move; bcc` with no earlier setter is never reported;
//! - flags that cross a basic block boundary (label or branch target): the window is closed there;
//! - only the first reader after a window is reported (see `one_setter_two_readers_reports_once`).

use std::collections::HashSet;
use std::fmt;

/// Which checks to run.
#[derive(Clone, Copy, Debug)]
pub struct Checks {
    pub long_branches: bool,
    pub ccr_clobber: bool,
}

/// One finding, formatted as a single line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub function: String,
    pub kind: Kind,
    /// The offending listing lines (setter, copies, reader for `CcrClobbered`).
    pub lines: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    LongBranchOrUndecodable,
    CcrClobbered,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tag = match self.kind {
            Kind::LongBranchOrUndecodable => "long-branch",
            Kind::CcrClobbered => "ccr-clobbered",
        };
        write!(f, "{tag} {}: {}", self.function, self.lines.join(" | "))
    }
}

/// One decoded line of the listing.
#[derive(Clone, Debug)]
struct Insn {
    addr: u64,
    bytes: String,
    mnemonic: String,
    operands: String,
    text: String,
}

const CONDITIONS: [&str; 14] = [
    "hi", "ls", "cc", "cs", "ne", "eq", "vc", "vs", "pl", "mi", "ge", "lt", "gt", "le",
];

/// True for `Bcc`, `Scc`, `DBcc` with a real condition (not BRA, BSR, ST, SF, DBT, DBF, DBRA).
fn reads_conditions(m: &str) -> bool {
    let tail = |prefix: &str| m.strip_prefix(prefix);
    if let Some(rest) = tail("db") {
        return CONDITIONS.contains(&rest);
    }
    if let Some(rest) = tail("b") {
        let cc = rest.get(..2).unwrap_or("");
        let suffix = rest.get(2..).unwrap_or("");
        return CONDITIONS.contains(&cc) && matches!(suffix, "" | "s" | "w" | "l");
    }
    if let Some(rest) = tail("s") {
        return CONDITIONS.contains(&rest);
    }
    false
}

/// Strips an operand-size suffix (`b`, `w`, `l`) when what is left is a known base, else returns `m`.
fn base<'a>(m: &'a str, known: &[&'a str]) -> Option<&'a str> {
    if let Some(&k) = known.iter().find(|&&k| k == m) {
        return Some(k);
    }
    let stem = m.strip_suffix(['b', 'w', 'l'])?;
    known.iter().copied().find(|&k| k == stem)
}

/// Last operand of an instruction (parentheses protect the commas of indexed modes).
fn destination(ops: &str) -> &str {
    let mut depth = 0i32;
    let mut cut = 0;
    for (i, c) in ops.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => cut = i + 1,
            _ => {}
        }
    }
    ops[cut..].trim()
}

/// First operand (parentheses protect the commas of indexed modes).
fn source(ops: &str) -> &str {
    let mut depth = 0i32;
    for (i, c) in ops.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => return ops[..i].trim(),
            _ => {}
        }
    }
    ops.trim()
}

fn is_move(i: &Insn) -> bool {
    base(&i.mnemonic, &["move"]).is_some()
}

/// `move %sr,<ea>`: reads the codes, leaves them alone.
fn is_save(i: &Insn) -> bool {
    is_move(i) && matches!(source(&i.operands), "%sr" | "%ccr")
}

/// `move <ea>,%ccr`: loads the codes.
fn is_restore(i: &Insn) -> bool {
    is_move(i) && matches!(destination(&i.operands), "%ccr" | "%sr")
}

/// True for a bare address register operand (`%a0`..`%a7`, `%sp`, `%fp`): MOVEA, ADDA... leave CCR alone there.
/// A memory operand built on one (`%sp@-`, `%a0@+`, `%a0@(4)`, `%fp@(-4)`) is not bare.
fn is_bare_address_register(op: &str) -> bool {
    matches!(
        op,
        "%a0" | "%a1" | "%a2" | "%a3" | "%a4" | "%a5" | "%a6" | "%a7" | "%sp" | "%fp"
    )
}

/// Copy-class: the instructions LLVM emits as register copies or constants, which rewrite N Z V C.
fn is_copy(i: &Insn) -> bool {
    let m = i.mnemonic.as_str();
    if m == "moveq" {
        return true;
    }
    if base(m, &["clr"]).is_some() {
        return true;
    }
    if base(m, &["move"]).is_some() {
        if is_save(i) || is_restore(i) {
            return false;
        }
        let d = destination(&i.operands);
        // MOVE to a bare An is MOVEA (spelled movea by objdump, but stay safe); to SR/CCR/USP is not a data move.
        // A memory destination (`%sp@-`, `%a0@+`) is a real MOVE and rewrites the codes.
        return !(is_bare_address_register(d) || matches!(d, "%sr" | "%ccr" | "%usp"));
    }
    false
}

/// Other instructions that set the condition codes.
fn is_other_setter(i: &Insn) -> bool {
    const SETTERS: [&str; 33] = [
        "add", "addi", "addx", "sub", "subi", "subx", "cmp", "cmpi", "cmpa", "cmpm", "and", "andi",
        "or", "ori", "eor", "eori", "neg", "negx", "not", "tst", "lsl", "lsr", "asl", "asr", "rol",
        "ror", "roxl", "roxr", "btst", "bchg", "bclr", "bset", "ext",
    ];
    const MORE: [&str; 8] = [
        "swap", "mulu", "muls", "divu", "divs", "tas", "abcd", "sbcd",
    ];
    let m = i.mnemonic.as_str();
    if base(m, &["addq", "subq"]).is_some() {
        // ADDQ/SUBQ to a bare An leaves the codes alone; to memory (`addql #1,%a0@`) they set them.
        return !is_bare_address_register(destination(&i.operands));
    }
    base(m, &SETTERS).is_some() || base(m, &MORE).is_some()
}

fn parse_insn(line: &str) -> Option<Insn> {
    let mut parts = line.splitn(3, '\t');
    let addr = parts.next()?.trim().strip_suffix(':')?;
    let addr = u64::from_str_radix(addr, 16).ok()?;
    let bytes = parts.next()?.trim().to_string();
    let asm = parts.next().unwrap_or("").trim();
    if asm.is_empty() {
        return None; // continuation line of a long instruction
    }
    let asm = asm.split(" <").next().unwrap_or(asm);
    let asm = asm.split(';').next().unwrap_or(asm).trim();
    let (mnemonic, operands) = asm.split_once(char::is_whitespace).unwrap_or((asm, ""));
    Some(Insn {
        addr,
        bytes,
        mnemonic: mnemonic.to_string(),
        operands: operands.trim().to_string(),
        text: format!("{addr:x}: {asm}"),
    })
}

/// Branch target of a branch/jump line (`bhis 4e <sym+0x4e>`), absolute inside the section.
fn branch_target(i: &Insn) -> Option<u64> {
    let m = i.mnemonic.as_str();
    let is_branch = m.starts_with('b')
        && (reads_conditions(m) || m.starts_with("bra") || m.starts_with("bsr"))
        || m.starts_with("db");
    if !is_branch {
        return None;
    }
    let last = i.operands.split(',').next_back()?.trim();
    u64::from_str_radix(last.split_whitespace().next()?, 16).ok()
}

/// True if control does not continue to the next instruction.
fn ends_block(i: &Insn) -> bool {
    let m = i.mnemonic.as_str();
    m.starts_with("bra")
        || m.starts_with("jmp")
        || m == "rts"
        || m == "rte"
        || m == "rtr"
        || m.starts_with("trap")
}

struct Section {
    function: Vec<String>, // function name in effect for each instruction
    insns: Vec<Insn>,
    labels: HashSet<u64>, // addresses where a block starts
}

fn split_sections(text: &str) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    let mut current: Option<Section> = None;
    let mut function = String::new();
    for line in text.lines() {
        if line.starts_with("Disassembly of section") {
            out.extend(current.take());
            current = Some(Section {
                function: Vec::new(),
                insns: Vec::new(),
                labels: HashSet::new(),
            });
            continue;
        }
        // Function header: `00000000 <name>:`
        if let Some((addr, rest)) = line.split_once(' ')
            && let Some(name) = rest.strip_prefix('<').and_then(|r| r.strip_suffix(">:"))
            && let Ok(addr) = u64::from_str_radix(addr, 16)
        {
            function = name.to_string();
            if let Some(s) = current.as_mut() {
                s.labels.insert(addr);
            }
            continue;
        }
        if let (Some(s), Some(i)) = (current.as_mut(), parse_insn(line)) {
            s.function.push(function.clone());
            if let Some(t) = branch_target(&i) {
                s.labels.insert(t);
            }
            s.insns.push(i);
        }
    }
    out.extend(current);
    out
}

/// Number of instructions decoded in a listing (0 means the input was not a disassembly: nothing was checked).
pub fn count_instructions(text: &str) -> usize {
    split_sections(text).iter().map(|s| s.insns.len()).sum()
}

/// [`scan`] preceded by the guards against a silent success: fails on an input that is not an objdump listing, or
/// with no decoded instruction.
pub fn check_listing(text: &str, checks: Checks) -> Result<Vec<Finding>, &'static str> {
    if !text.contains("file format") {
        return Err("input is not an objdump listing");
    }
    if count_instructions(text) == 0 {
        return Err(
            "no instruction decoded in the listing (empty library or wrong objdump format)",
        );
    }
    Ok(scan(text, checks))
}

/// Runs the requested checks over a whole listing.
pub fn scan(text: &str, checks: Checks) -> Vec<Finding> {
    let mut findings = Vec::new();
    for s in split_sections(text) {
        if checks.long_branches {
            for (i, f) in s.insns.iter().zip(&s.function) {
                let first = i.bytes.split_whitespace().next().unwrap_or("");
                let long_branch = first.len() == 4
                    && first.starts_with('6')
                    && first.ends_with("ff")
                    && first.is_char_boundary(1);
                let undecodable = matches!(i.mnemonic.as_str(), ".short" | ".word" | ".long");
                if long_branch || undecodable {
                    findings.push(Finding {
                        function: f.clone(),
                        kind: Kind::LongBranchOrUndecodable,
                        lines: vec![i.text.clone()],
                    });
                }
            }
        }
        if checks.ccr_clobber {
            scan_ccr(&s, &mut findings);
        }
    }
    findings
}

/// Where a save puts the codes and where the matching restore finds them: a push and its pop name the same place.
fn save_place(op: &str) -> &str {
    if op == "%sp@+" { "%sp@-" } else { op }
}

/// True if `i` writes the place `place` of a save (a push elsewhere on the stack does not).
fn overwrites(i: &Insn, place: &str) -> bool {
    let written = destination(&i.operands);
    if base(&i.mnemonic, &["movem"]).is_some() {
        return written.split('/').any(|part| match part.split_once('-') {
            // Names of one kind compare in register order (%d0-%d7); a save is never in %fp or %sp.
            Some((first, last)) => place.len() == 3 && (first..=last).contains(&place),
            None => part == place,
        });
    }
    if i.mnemonic == "exg" && source(&i.operands) == place {
        return true;
    }
    written == place && place != "%sp@-"
}

fn scan_ccr(s: &Section, findings: &mut Vec<Finding>) {
    let mut setter: Option<&Insn> = None; // last non-copy flag setter of the block
    let mut copies: Vec<&Insn> = Vec::new(); // copies since that setter that clobbered its codes
    let mut saves: Vec<(&str, usize)> = Vec::new(); // place of each valid save, and number of copies before it
    let mut saved = false; // a save was made since that setter, valid or not
    for (i, f) in s.insns.iter().zip(&s.function) {
        if s.labels.contains(&i.addr) {
            setter = None;
            copies.clear();
            saves.clear();
            saved = false;
        }
        if reads_conditions(&i.mnemonic) {
            if let (Some(x), false) = (setter, copies.is_empty()) {
                let mut lines = vec![x.text.clone()];
                lines.extend(copies.iter().map(|c| c.text.clone()));
                lines.push(i.text.clone());
                findings.push(Finding {
                    function: f.clone(),
                    kind: Kind::CcrClobbered,
                    lines,
                });
                copies.clear();
                saves.clear();
                saved = false;
            }
        } else if is_restore(i) {
            let place = save_place(source(&i.operands));
            if let Some(n) = saves.iter().rposition(|&(p, _)| p == place) {
                // Back to the codes of the save: the copies made since then no longer matter.
                copies.truncate(saves[n].1);
                if place == "%sp@-" {
                    saves.remove(n);
                }
            } else if !saved {
                // Not a save of ours: the codes are now whatever was loaded.
                setter = Some(i);
                copies.clear();
            }
            // Else a save that was moved or overwritten: nothing is proved, the copies stay suspect.
        } else if is_copy(i) {
            if setter.is_some() {
                copies.push(i);
            }
        } else if is_other_setter(i) {
            setter = Some(i);
            copies.clear();
            saves.clear();
            saved = false;
        }
        // A register that receives anything no longer holds the codes saved there; a new save replaces the old one.
        saves.retain(|&(place, _)| !overwrites(i, place));
        if is_save(i) && setter.is_some() {
            saves.push((save_place(destination(&i.operands)), copies.len()));
            saved = true;
        }
        if ends_block(i) {
            setter = None;
            copies.clear();
            saves.clear();
            saved = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "In archive x.a:\n\ngc.o:     file format elf32-m68k\n\n\
Disassembly of section .text.f:\n\n00000000 <f>:\n";

    fn listing(body: &[&str]) -> String {
        let mut s = HEAD.to_string();
        for (n, l) in body.iter().enumerate() {
            s.push_str(&format!("{:4x}:\t4e71           \t{l}\n", n * 2));
        }
        s
    }

    fn ccr(body: &[&str]) -> Vec<Finding> {
        scan(
            &listing(body),
            Checks {
                long_branches: false,
                ccr_clobber: true,
            },
        )
    }

    #[test]
    fn jump_table_bounds_case() {
        let f = ccr(&["subb #24,%d0", "movel %d1,%d0", "bhis 10 <f+0x10>", "rts"]);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, Kind::CcrClobbered);
        assert_eq!(f[0].lines.len(), 3);
    }

    /// `budget_year_close` at opt-level 2: the outer save (%d0) is restored later, the inner one covers the copy.
    #[test]
    fn nested_saves_in_two_registers_are_accepted() {
        assert!(
            ccr(&[
                "cmpib #2,%a0@(0,%d0:l)",
                "movew %sr,%d0",
                "movew %sr,%d1",
                "moveb %d2,%d3",
                "movew %d1,%ccr",
                "beqs 50 <f+0x50>",
            ])
            .is_empty()
        );
    }

    #[test]
    fn a_save_overwritten_before_its_restore_covers_nothing() {
        let f = ccr(&[
            "cmpib #2,%d4",
            "movew %sr,%d1",
            "moveb %d2,%d1",
            "movew %d1,%ccr",
            "moveb %d2,%d3",
            "beqs 50 <f+0x50>",
        ]);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].lines[0], "0: cmpib #2,%d4");
    }

    #[test]
    fn a_restore_from_an_unknown_place_does_not_excuse_a_late_save() {
        let f = ccr(&[
            "cmpib #2,%d4",
            "moveb %d2,%d3",
            "movew %sr,%d1",
            "movew %d1,%d5",
            "movew %d5,%ccr",
            "beqs 50 <f+0x50>",
        ]);
        assert_eq!(f.len(), 1);
    }

    #[test]
    fn movem_and_exg_overwrite_a_save() {
        for write in ["moveml %sp@(16),%d0-%d3/%a2", "exg %d1,%d3", "exg %d3,%d1"] {
            let f = ccr(&[
                "cmpib #2,%d4",
                "movew %sr,%d1",
                "moveb %d2,%d5",
                write,
                "movew %d1,%ccr",
                "beqs 50 <f+0x50>",
            ]);
            assert_eq!(f.len(), 1, "{write}");
        }
        // Registers outside the list, and a list that is only read.
        for other in ["moveml %sp@(16),%d2-%d3/%a1", "moveml %d0-%d3,%sp@(16)"] {
            let f = ccr(&[
                "cmpib #2,%d4",
                "movew %sr,%d1",
                "moveb %d2,%d5",
                other,
                "movew %d1,%ccr",
                "beqs 50 <f+0x50>",
            ]);
            assert!(f.is_empty(), "{other}");
        }
    }

    #[test]
    fn a_copy_before_the_save_is_still_reported() {
        let f = ccr(&[
            "cmpib #2,%d4",
            "moveb %d2,%d3",
            "movew %sr,%d1",
            "moveb %d2,%d5",
            "movew %d1,%ccr",
            "beqs 50 <f+0x50>",
        ]);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].lines.len(), 3);
    }

    #[test]
    fn unemployment_case() {
        assert_eq!(
            ccr(&["subl #2500,%d1", "movel %d0,%d1", "bcss 10 <f+0x10>"]).len(),
            1
        );
    }

    #[test]
    fn opinion_case_word_move() {
        assert_eq!(
            ccr(&["addl %d0,%d4", "movew %d2,%d4", "bmis 10 <f+0x10>"]).len(),
            1
        );
    }

    #[test]
    fn moveq_and_clr_count() {
        assert_eq!(
            ccr(&["cmpl %d1,%d0", "moveq #0,%d2", "beqs 10 <f+0x10>"]).len(),
            1
        );
        assert_eq!(
            ccr(&["tstl %d0", "clrl %sp@-", "bnes 10 <f+0x10>"]).len(),
            1
        );
    }

    #[test]
    fn scc_and_dbcc_read_flags() {
        assert_eq!(ccr(&["cmpl %d1,%d0", "movel %d1,%d2", "shi %d3"]).len(), 1);
        assert_eq!(
            ccr(&["cmpl %d1,%d0", "movel %d1,%d2", "dbne %d3,0 <f>"]).len(),
            1
        );
    }

    #[test]
    fn transparent_instructions() {
        for t in [
            "moveal %d1,%a0",
            "moveml %d2-%d3,%sp@-",
            "lea %a0@(4),%a1",
            "pea 4",
            "addal #12,%sp",
            "subal #4,%sp",
            "addqw #1,%a0",
            "subql #4,%sp",
            "jsr 0 <g>",
            "linkw %fp,#0",
            "movel %d1,%a2",
        ] {
            assert!(
                ccr(&["cmpl %d1,%d0", t, "bnes 10 <f+0x10>"]).is_empty(),
                "{t}"
            );
        }
    }

    #[test]
    fn memory_destinations_are_copies() {
        for t in [
            "movel %d1,%sp@-",
            "movel %d0,%a0@+",
            "movel %d0,%a0@(4)",
            "movel %d0,%fp@(-4)",
            "movew %d0,%a1@",
        ] {
            assert_eq!(
                ccr(&["cmpl %d1,%d0", t, "bnes 10 <f+0x10>"]).len(),
                1,
                "{t}"
            );
        }
        // A save to the stack is not a copy (is_save).
        assert!(ccr(&["cmpl %d1,%d0", "movew %sr,%sp@-", "bnes 10 <f+0x10>"]).is_empty());
    }

    #[test]
    fn addq_subq_to_memory_set_flags() {
        // addq to memory is a setter: the copy before it is not blamed...
        assert!(
            ccr(&[
                "cmpl %d1,%d0",
                "movel %d1,%d2",
                "addql #1,%a0@",
                "bnes 10 <f+0x10>"
            ])
            .is_empty()
        );
        // ...and one after it is.
        assert_eq!(
            ccr(&["addql #1,%a0@", "movel %d1,%d2", "bnes 10 <f+0x10>"]).len(),
            1
        );
        assert_eq!(
            ccr(&["subql #1,%a0@(4)", "movel %d1,%d2", "bnes 10 <f+0x10>"]).len(),
            1
        );
        // to a bare address register: transparent, no window opened
        assert!(ccr(&["addqw #1,%a0", "movel %d1,%d2", "bnes 10 <f+0x10>"]).is_empty());
    }

    #[test]
    fn save_restore_bracket_is_accepted() {
        let ok = [
            "cmpib #24,%d5",
            "movew %sr,%sp@-",
            "movel %d3,%d2",
            "movew %sp@+,%ccr",
            "bhis 40 <f+0x40>",
        ];
        assert!(ccr(&ok).is_empty());
        let nested = [
            "cmpil #6,%d6",
            "movew %sr,%d1",
            "movew %sr,%d0",
            "movel %d3,%d5",
            "movew %d0,%ccr",
            "movew %d1,%ccr",
            "bnes 40 <f+0x40>",
        ];
        assert!(ccr(&nested).is_empty());
        // A copy before the save is not covered.
        let early = [
            "cmpib #24,%d5",
            "movel %d3,%d2",
            "movew %sr,%sp@-",
            "movew %sp@+,%ccr",
            "bhis 40 <f+0x40>",
        ];
        assert_eq!(ccr(&early).len(), 1);
        // A restore without a save is a setter, not a repair.
        let lone = [
            "cmpib #24,%d5",
            "movel %d3,%d2",
            "movew %d1,%ccr",
            "bhis 40 <f+0x40>",
        ];
        assert!(ccr(&lone).is_empty());
    }

    #[test]
    fn normal_code_is_clean() {
        assert!(ccr(&["movel %d1,%d2", "cmpl %d3,%d2", "bnes 10 <f+0x10>"]).is_empty());
        assert!(ccr(&["cmpl %d3,%d2", "bnes 10 <f+0x10>", "movel %d1,%d2", "rts"]).is_empty());
        assert!(ccr(&["movel %a0@,%d0", "bnes 10 <f+0x10>"]).is_empty());
    }

    #[test]
    fn unconditional_branches_do_not_read() {
        assert!(ccr(&["cmpl %d1,%d0", "movel %d1,%d2", "bras 10 <f+0x10>"]).is_empty());
        assert!(ccr(&["cmpl %d1,%d0", "movel %d1,%d2", "dbra %d3,0 <f>"]).is_empty());
        assert!(ccr(&["cmpl %d1,%d0", "movel %d1,%d2", "bsrs 10 <f+0x10>"]).is_empty());
    }

    #[test]
    fn block_boundaries_reset() {
        // A return ends the block.
        assert!(ccr(&["cmpl %d1,%d0", "rts", "movel %d1,%d2", "bnes 10 <f+0x10>"]).is_empty());
        // A branch target (address 4) starts a block: flags arrive from elsewhere.
        assert!(
            ccr(&[
                "cmpl %d1,%d0",
                "movel %d1,%d2",
                "movel %d3,%d2",
                "bnes 4 <f+0x4>"
            ])
            .is_empty()
        );
    }

    #[test]
    fn one_setter_two_readers_reports_once() {
        assert_eq!(
            ccr(&[
                "subl #1,%d0",
                "movel %d1,%d2",
                "bhis 20 <f+0x20>",
                "blss 20 <f+0x20>"
            ])
            .len(),
            1
        );
    }

    #[test]
    fn long_branches_and_words() {
        let mut s = HEAD.to_string();
        s.push_str("   0:\t60ff 0000 0010 \tbral 12 <f+0x12>\n");
        s.push_str("   6:\t66ff 0000 0010 \tbnel 18 <f+0x18>\n");
        s.push_str("   c:\tffff           \t.short 0xffff\n");
        s.push_str("   e:\t6000 0010      \tbraw 20 <f+0x20>\n");
        s.push_str("  12:\t7000           \tmoveq #0,%d0\n");
        let f = scan(
            &s,
            Checks {
                long_branches: true,
                ccr_clobber: false,
            },
        );
        assert_eq!(f.len(), 3, "{f:?}");
    }

    #[test]
    fn real_objdump_listing_is_parsed_and_clean() {
        // Produced by `m68k-elf-objdump -d -m68000` (SGDK image) on out/libmpcore.a of this tree: archive header,
        // sections, continuation lines (bytes only).
        let text = include_str!("../tests/mpcore.objdump");
        let n = count_instructions(text);
        assert!(n > 200, "only {n} instructions decoded");
        let f = scan(
            text,
            Checks {
                long_branches: true,
                ccr_clobber: true,
            },
        );
        assert!(f.is_empty(), "{f:?}");
    }

    #[test]
    fn count_is_zero_without_instructions() {
        assert_eq!(
            count_instructions("mpcore.o:     file format elf32-m68k\n"),
            0
        );
        assert_eq!(count_instructions(&listing(&["rts", "nop"])), 2);
    }

    #[test]
    fn reader_classification() {
        for m in [
            "bhis", "bcss", "bnew", "bnel", "beq", "bls", "blss", "bmi", "dbne", "dble", "shi",
            "sle", "sne", "seq",
        ] {
            assert!(reads_conditions(m), "{m}");
        }
        for m in [
            "bras", "bra", "bsrs", "bsr", "dbra", "dbf", "dbt", "st", "sf", "subl", "sub", "bset",
            "bclr", "bchg", "btst", "swap",
        ] {
            assert!(!reads_conditions(m), "{m}");
        }
    }
}
