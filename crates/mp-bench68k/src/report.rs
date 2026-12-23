//! Result block shared by the bench (68000 or PC) and its driver (`tools/xtask`, which includes this file).

pub const MAGIC: u32 = 0x4D50_4236; // "MPB6"
pub const RUNNING: u16 = 1;
pub const GREEN: u16 = 2;
pub const RED: u16 = 3;

pub const MAX_DIFFS: usize = 8;

/// The only list of the bench: one line per module, its exported symbols; `name[n]` is a table of `n` entries.
const SYMBOLS: &str = include_str!("../symbols.txt");

/// (module, function) of every symbol, indexed by [`Func`] and [`Report::calls`].
pub const NAMES: [(&str, &str); count().1] = parse().0;

/// Modules of the bench, in the order of `symbols.txt`: bit `i` of the mask selects `MODULES[i]`.
pub const MODULES: [&str; count().0] = parse().1;
pub const ALL_MODULES: u16 = ((1u32 << MODULES.len()) - 1) as u16;
const _: () = assert!(MODULES.len() <= 16, "the mask of modules is a u16");

/// Entries of each table of [`NAMES`], 0 for a function.
const TABLES: [u32; NAMES.len()] = parse().2;

/// A compared function: its index in [`NAMES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Func(pub u16);

impl Func {
    /// In a `const`, an unknown name is a compilation error.
    pub const fn named(function: &str) -> Func {
        let mut i = 0;
        while !same(NAMES[i].1, function) {
            i += 1;
            assert!(i < NAMES.len(), "function absent from symbols.txt");
        }
        Func(i as u16)
    }
}

/// `a == b`, usable in a `const`.
pub const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Next word of [`SYMBOLS`] from `at`, comments skipped: (word, where it ends, whether it starts its line).
const fn word(mut at: usize) -> Option<(&'static str, usize, bool)> {
    let text = SYMBOLS.as_bytes();
    let mut first = at == 0;
    while at < text.len() && (text[at].is_ascii_whitespace() || text[at] == b'#') {
        if text[at] == b'#' {
            while at < text.len() && text[at] != b'\n' {
                at += 1;
            }
        } else {
            first |= text[at] == b'\n';
            at += 1;
        }
    }
    if at == text.len() {
        return None;
    }
    let mut end = at;
    while end < text.len() && !text[end].is_ascii_whitespace() {
        end += 1;
    }
    Some((SYMBOLS.split_at(end).0.split_at(at).1, end, first))
}

/// (modules, symbols) of [`SYMBOLS`].
const fn count() -> (usize, usize) {
    let (mut modules, mut symbols, mut at) = (0, 0, 0);
    while let Some((_, end, first)) = word(at) {
        if first {
            modules += 1;
        } else {
            symbols += 1;
        }
        at = end;
    }
    (modules, symbols)
}

/// `name[n]` -> (`name`, `n`); `name` -> (`name`, 0).
const fn entry(word: &str) -> (&str, u32) {
    let bytes = word.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i] != b'[' {
        i += 1;
    }
    if i == bytes.len() {
        return (word, 0);
    }
    let (name, mut n) = (word.split_at(i).0, 0);
    i += 1;
    while i < bytes.len() && bytes[i] != b']' {
        assert!(bytes[i].is_ascii_digit(), "symbols.txt: bad table size");
        n = n * 10 + (bytes[i] - b'0') as u32;
        i += 1;
    }
    assert!(n > 0, "symbols.txt: empty table");
    (name, n)
}

type Parsed = (
    [(&'static str, &'static str); count().1],
    [&'static str; count().0],
    [u32; count().1],
);

const fn parse() -> Parsed {
    let mut names = [("", ""); count().1];
    let mut modules = [""; count().0];
    let mut tables = [0; count().1];
    let (mut m, mut s, mut at) = (0, 0, 0);
    while let Some((w, end, first)) = word(at) {
        if first {
            modules[m] = w;
            m += 1;
        } else {
            let (name, n) = entry(w);
            names[s] = (modules[m - 1], name);
            tables[s] = n;
            s += 1;
        }
        at = end;
    }
    (names, modules, tables)
}

/// Pseudo-random cases per function, on top of the bounds.
pub const RANDOM_CASES: u32 = 10_000;

/// Fewest cases for a green verdict, per function of [`NAMES`]. A table has one case per entry, no random ones.
pub const fn min_cases(function: &str) -> u32 {
    match TABLES[Func::named(function).0 as usize] {
        0 => RANDOM_CASES,
        entries => entries,
    }
}

/// Set in [`ByteDiff::offset`] for a byte of the output area: the other bits are then its offset in the output.
pub const OUT_FLAG: u16 = 0x8000;

/// One byte of the state that differs.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ByteDiff {
    pub offset: u16,
    pub before: u8,
    pub c: u8,
    pub rust: u8,
    pub pad: u8,
}

/// Result block, read in RAM by the driver (big-endian on the 68000, no implicit padding).
#[repr(C)]
#[derive(Clone, Debug)]
pub struct Report {
    pub magic: u32,
    pub verdict: u16,
    /// Function of the current (or failing) case, the index of a [`Func`].
    pub func: u16,
    /// Number of the case within the function, from 0.
    pub case: u32,
    pub args: [u32; 3],
    pub ret_c: u32,
    pub ret_rust: u32,
    /// Differing bytes in the state; only the first [`MAX_DIFFS`] are in `diffs`.
    pub n_diffs: u32,
    pub diffs: [ByteDiff; MAX_DIFFS],
    /// Cases found identical, per function.
    pub calls: [u32; NAMES.len()],
}

impl Report {
    pub const fn new() -> Self {
        Report {
            magic: 0,
            verdict: 0,
            func: 0,
            case: 0,
            args: [0; 3],
            ret_c: 0,
            ret_rust: 0,
            n_diffs: 0,
            diffs: [ByteDiff {
                offset: 0,
                before: 0,
                c: 0,
                rust: 0,
                pad: 0,
            }; MAX_DIFFS],
            calls: [0; NAMES.len()],
        }
    }
}

impl Default for Report {
    fn default() -> Self {
        Self::new()
    }
}

/// Size of the block, the same on the PC and the 68000: no padding, whatever the number of functions.
pub const REPORT_SIZE: usize = size_of::<Report>();
const _: () = assert!(REPORT_SIZE == core::mem::offset_of!(Report, calls) + 4 * NAMES.len());
