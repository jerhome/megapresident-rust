//! Differential tests of `rng`: C reference (`ref_rng_*`) against `mp_core::rng::Rng`.
//! State compared after every call (every field of `Rng`), plus the value returned.

use mp_core::rng::Rng;
use mp_diff::{Calls, Mismatch, Sweep, check, compare, refc};

const MODULE: &str = "rng";

/// Both generators side by side.
struct Pair {
    c: Rng,
    rust: Rng,
    calls: Calls,
}

impl Pair {
    fn new(state: u32) -> Self {
        Pair {
            c: Rng { state },
            rust: Rng { state },
            calls: Calls::default(),
        }
    }

    /// Every field of `Rng` (a single one today), C against Rust.
    fn state(
        &self,
        function: &'static str,
        input: &dyn Fn() -> String,
    ) -> Result<(), Box<Mismatch>> {
        compare(
            MODULE,
            function,
            input,
            "state",
            self.c.state,
            self.rust.state,
        )
    }

    fn seed(&mut self, seed: u32) -> Result<(), Box<Mismatch>> {
        refc::rng::seed(&mut self.c, seed);
        self.rust.seed(seed);
        self.calls.tick("rng_seed");
        self.state("rng_seed", &|| format!("seed={seed:#x}"))
    }

    fn next(&mut self) -> Result<(), Box<Mismatch>> {
        let before = self.c.state;
        let c = refc::rng::next(&mut self.c);
        let r = self.rust.next_u32();
        self.calls.tick("rng_next");
        let input = || format!("state={before:#x}");
        compare(MODULE, "rng_next", input, "return", c, r)?;
        self.state("rng_next", &input)
    }

    fn below(&mut self, n: u16) -> Result<(), Box<Mismatch>> {
        let before = self.c.state;
        let c = refc::rng::below(&mut self.c, n);
        let r = self.rust.below(n);
        self.calls.tick("rng_below");
        let input = || format!("state={before:#x}, n={n}");
        compare(MODULE, "rng_below", input, "return", c, r)?;
        self.state("rng_below", &input)
    }

    fn range(&mut self, lo: i16, hi: i16) -> Result<(), Box<Mismatch>> {
        let before = self.c.state;
        let c = refc::rng::range(&mut self.c, lo, hi);
        let r = self.rust.range(lo, hi);
        self.calls.tick("rng_range");
        let input = || format!("state={before:#x}, lo={lo}, hi={hi}");
        compare(MODULE, "rng_range", input, "return", c, r)?;
        self.state("rng_range", &input)
    }
}

const SEEDS: &[u32] = &[
    0,
    1,
    2,
    0x2545_F491,
    0x8000_0000,
    0xFFFF_0000,
    0xFFFF_FFFE,
    u32::MAX,
    12345,
    0xDEAD_BEEF,
];
const BELOW_N: &[u16] = &[
    1,
    2,
    3,
    7,
    10,
    100,
    255,
    256,
    577,
    0x7FFF,
    0x8000,
    0x8001,
    0xFFFE,
    u16::MAX,
];
const RANGES: &[(i16, i16)] = &[
    (0, 0),
    (1, 1),
    (-1, -1),
    (5, 5),
    (-5, -5),
    (i16::MIN, i16::MIN),
    (i16::MAX, i16::MAX),
    (i16::MIN, i16::MAX), // span 65536: wraps to 0 in u16
    (i16::MIN, 0),
    (0, i16::MAX),
    (i16::MIN, i16::MIN + 1),
    (i16::MAX - 1, i16::MAX),
    (i16::MIN, i16::MAX - 1),
    (i16::MIN + 1, i16::MAX),
    (-1, 1),
    (-10, -1),
    (-100, -50),
    (-20, 20),
    (-15, 15),
    (-30000, -29000),
    (29000, 30000),
    (-32768, -1),
    (1, 32767),
];

#[test]
fn bounds() {
    let mut calls = 0;
    for &seed in SEEDS {
        let mut p = Pair::new(0xA5A5_A5A5);
        check(p.seed(seed));
        for _ in 0..1000 {
            check(p.next());
        }
        for &n in BELOW_N {
            // From a fresh seed each time, then over a run.
            check(p.seed(seed));
            for _ in 0..200 {
                check(p.below(n));
            }
        }
        for &(lo, hi) in RANGES {
            check(p.seed(seed));
            for _ in 0..200 {
                check(p.range(lo, hi));
            }
        }
        calls += p.calls.total();
    }
    println!("rng bounds: {calls} calls");
}

/// Raw states, including 0 (a fixed point of xorshift: both sides must agree on it) and powers of two.
#[test]
fn raw_states() {
    let mut states = vec![0u32, 1, u32::MAX, 0x8000_0000, 0x0000_FFFF, 0xFFFF_0000];
    states.extend((0..32).map(|i| 1u32 << i));
    let mut calls = 0;
    for st in states {
        let mut p = Pair::new(st);
        for _ in 0..50 {
            check(p.next());
            check(p.below(u16::MAX));
            check(p.below(1));
            check(p.range(i16::MIN, i16::MAX));
            check(p.range(-3, 3));
        }
        calls += p.calls.total();
    }
    println!("rng raw states: {calls} calls");
}

/// Random mix of the four functions with random arguments (4 million calls), the state checked after each.
#[test]
fn random_sweep() {
    let mut gen_ = Sweep(0x1234_5678_9ABC_DEF0);
    let mut p = Pair::new(1);
    let total: u64 = 4_000_000;
    while p.calls.total() < total {
        let r = gen_.next_u64();
        let arg = (r >> 32) as u32;
        let step = match r & 7 {
            0 => p.seed(arg),
            1 | 2 => p.next(),
            3 | 4 => p.below(arg as u16),
            5 => p.below(1 + (arg as u16 % 600)),
            6 => {
                // lo <= hi by construction, any width including the full range.
                let a = arg as i16;
                let b = (arg >> 16) as i16;
                p.range(a.min(b), a.max(b))
            }
            _ => {
                // narrow intervals around a random point (negative and positive).
                let lo = arg as i16;
                let w = ((arg >> 16) % 50) as i16;
                p.range(lo, lo.saturating_add(w))
            }
        };
        check(step);
    }
    p.calls.require(
        "rng random sweep",
        &["rng_seed", "rng_next", "rng_below", "rng_range"],
        400_000,
        1_000_000,
    );
}

/// A long uninterrupted sequence from each boundary seed.
#[test]
fn long_runs() {
    let mut calls = 0;
    for &seed in &[0u32, 1, u32::MAX] {
        let mut p = Pair::new(0);
        check(p.seed(seed));
        for i in 0..400_000u32 {
            match i % 4 {
                0 => check(p.next()),
                1 => check(p.below(1 + (i % 65_535) as u16)),
                2 => check(p.range(-(i as i16 % 1000) - 1, (i % 1000) as i16)),
                _ => check(p.below(u16::MAX)),
            }
        }
        calls += p.calls.total();
    }
    println!("rng long runs: {calls} calls");
}
