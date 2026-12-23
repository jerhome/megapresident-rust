//! Translation of `src/sim/sim.c` / `sim.h` (reference tag v4.1), in progress: only the leaf
//! functions called by the translated modules. Not exported: sim.c still defines the C symbols.

use crate::sim_state::*;

pub const SIM_MANDATE_YEARS: u8 = 5;

/// `elec_weight` (sim.c:109): shares of the votes cast, in % (sum = 100).
pub static ELEC_WEIGHT: [u8; ELEC_COUNT as usize] = [26, 22, 12, 28, 12];

// `inline(always)` below: these functions end up in tail position in their callers (e.g.
// `sim_region_popularity`), and LLVM emits a tail call as BRA.L (68020+), see regions.rs.
/// National popularity in tenths of %: opinions weighted by `ELEC_WEIGHT` (sim.c:111-117).
#[inline(always)]
pub fn sim_popularity(c: &Country) -> i16 {
    let mut p: i32 = 0;
    for e in 0..ELEC_COUNT as usize {
        p += ELEC_WEIGHT[e] as i32 * c.opinion[e] as i32;
    }
    ((p + 50) / 100) as i16
}

/// Opinion of the core electorate of the player's orientation (sim.c:121-130). An unknown
/// orientation counts as `ORIENT_CENTRE`.
pub fn sim_core_opinion(c: &Country) -> i16 {
    let (a, b) = match c.orientation {
        ORIENT_GAUCHE => (ELEC_POPULAIRES, ELEC_JEUNES),
        ORIENT_DROITE => (ELEC_CADRES, ELEC_RETRAITES),
        _ => (ELEC_MOYENNES, ELEC_RETRAITES),
    };
    ((c.opinion[a as usize] as i32 + c.opinion[b as usize] as i32) / 2) as i16
}

/// Number of turns of the mandate, truncated to `u8` (sim.c:132-135).
#[inline(always)]
pub fn sim_mandate_turns(c: &Country) -> u8 {
    (c.turns_per_year as i32 * SIM_MANDATE_YEARS as i32) as u8
}

#[inline(always)]
fn sim_quarter_tick_at(c: &Country, turn: u8) -> u8 {
    if c.turns_per_year <= 4 {
        return 1;
    }
    (turn % 3 == 0) as u8
}

/// 1 if the current turn ends a quarter; always true at 4 turns per year (sim.c:159-162).
#[inline(always)]
pub fn sim_quarter_tick(c: &Country) -> u8 {
    sim_quarter_tick_at(c, c.turn)
}

/// Year of the mandate, from 0 (sim.c:164-167). Like the C, `turns_per_year == 0` is a
/// division by zero (trap on the 68000, panic here).
#[inline(always)]
pub fn sim_year(c: &Country) -> u8 {
    c.turn / c.turns_per_year
}

/// Returns `(acc + annual) / tpy` and keeps the remainder in `acc` (sim.c:174-180).
/// `tpy == 0` is a division by zero, as in C.
pub fn sim_step(annual: i32, acc: &mut i16, tpy: i16) -> i16 {
    let a = *acc as i32 + annual;
    let d = a / tpy as i32;
    *acc = (a - d * tpy as i32) as i16;
    d as i16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::institutions::*;
    use crate::rng::Rng;
    use crate::test_util::{Hash, country, full, samples};

    #[test]
    fn samples_match_c() {
        let got = samples().map(|c| {
            (
                sim_popularity(&c),
                sim_core_opinion(&c),
                sim_mandate_turns(&c),
                sim_quarter_tick(&c),
                sim_year(&c),
            )
        });
        // C: 60 turns a year * 5 = 300, truncated to 44.
        assert_eq!(
            got,
            [
                (522, 590, 20, 1, 3),
                (522, 440, 60, 0, 4),
                (271, 0, 44, 1, 4)
            ]
        );
    }

    /// Covers the leaves of `sim` and of `institutions` (one C run for both).
    #[test]
    fn generated_countries_match_c() {
        for (seed, wild, want) in [(2026, false, 0xAC64_0FA8), (2027, true, 0x8804_79CE)] {
            let mut r = Rng { state: seed };
            let mut h = Hash::new();
            for _ in 0..20_000 {
                let c = country(&mut r, wild);
                h.add(sim_popularity(&c) as i32);
                h.add(sim_core_opinion(&c) as i32);
                h.add(sim_mandate_turns(&c) as i32);
                h.add(sim_quarter_tick(&c) as i32);
                h.add(sim_year(&c) as i32);
                h.add(sim_has_majority(&c) as i32);
                h.add(sim_bloc_seats(&c) as i32);
                h.add(sim_impeach_votes(&c) as i32);
                for g in 0..GRP_COUNT {
                    h.add(sim_in_bloc(&c, g) as i32);
                }
            }
            assert_eq!(h.0, want, "wild: {wild}");
        }
    }

    #[test]
    fn step_matches_c() {
        // (annual, acc, tpy) -> (result, new acc); the 5th result is truncated to 16 bits.
        for (annual, mut acc, tpy, want) in [
            (7, 0, 4, (1, 3)),
            (-7, 0, 4, (-1, -3)),
            (-1, -2, 12, (0, -3)),
            (100, -5, 12, (7, 11)),
            (-200_000, 3, 1, (-3389, 0)),
            (3, 1, 4, (1, 0)),
        ] {
            let d = sim_step(annual, &mut acc, tpy);
            assert_eq!((d, acc), want);
        }
        let mut r = Rng { state: 7 };
        let mut h = Hash::new();
        for k in 0..20_000 {
            let mut acc = full(&mut r);
            let annual = r.next_u32() as i32 >> (k % 16 + 1);
            let tpy = 1 + r.below(255) as i16;
            h.add(sim_step(annual, &mut acc, tpy) as i32);
            h.add(acc as i32);
        }
        assert_eq!(h.0, 0xF35E_3C01);
    }
}
