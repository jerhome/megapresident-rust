//! Translation of `src/sim/rng.c` (xorshift32). Same seed, same game, on 68000 and PC.

/// Reproducible pseudo-random generator. Layout shared with C (`Rng` in `sim/rng.h`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rng {
    pub state: u32,
}

impl Rng {
    /// xorshift must never have a zero state: seed 0 maps to a fixed constant.
    pub fn seed(&mut self, seed: u32) {
        self.state = if seed != 0 { seed } else { 0x2545_F491 };
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    /// Uniform in `[0, n)`, `n > 0`. 16x16->32 multiply (native on 68000), no division.
    pub fn below(&mut self, n: u16) -> u16 {
        let hi = (self.next_u32() >> 16) as u16;
        ((hi as u32 * n as u32) >> 16) as u16
    }

    /// Uniform in `[lo, hi]`, `lo <= hi`. Mirrors C int promotion then truncation.
    pub fn range(&mut self, lo: i16, hi: i16) -> i16 {
        let span = (hi as i32 - lo as i32 + 1) as u16;
        let b = self.below(span) as i16;
        (lo as i32 + b as i32) as i16
    }
}

#[cfg(test)]
mod tests {
    use super::Rng;

    #[test]
    fn zero_seed_uses_fallback_state() {
        let mut r = Rng { state: 1 };
        r.seed(0);
        assert_eq!(r.state, 0x2545_F491);
    }

    #[test]
    fn below_one_is_always_zero() {
        let mut r = Rng { state: 0 };
        r.seed(42);
        assert!((0..1000).all(|_| r.below(1) == 0));
    }
}
