//! Translation of `src/sim/sim.c` / `sim.h` (reference tag v4.1), in progress: only the leaf
//! functions called by the translated modules. Not exported: sim.c still defines the C symbols.

use crate::effects::*;
use crate::laws::{LAW_DEFS, law_delay_turns};
use crate::sim_state::*;

/// Relations gained on appointing the unifying PM (sim.c:50).
const RASSEMBLEUR_INIT: i32 = 5;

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

/// 1 once the last turn of the mandate is played (sim.c:137-140).
#[inline(always)]
pub fn sim_mandate_over(c: &Country) -> u8 {
    (c.turn >= sim_mandate_turns(c)) as u8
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

/// Adopts a law: mask, immediate effects, pending queue (sim.c:196-215). The president gets
/// half of the opinion effects of a government law (`gov != 0`), rounded towards zero. As in C,
/// `law_id` must be valid and the queue not full (a panic here, undefined in C).
#[inline(always)]
pub fn sim_law_adopt(c: &mut Country, law_id: u8, gov: u8) {
    let law = &LAW_DEFS[law_id as usize];
    law_mask_set(&mut c.laws_adopted, law_id);
    let immediate = &law.immediate[..law.n_immediate as usize];
    if gov != 0 {
        for e in immediate {
            let mut v = e.value;
            if e.key == EFF_POP_TOUS || sim_effect_elec(e.key) < ELEC_COUNT {
                v = (v as i32 / 2) as i8;
            }
            sim_apply_effect(c, e.key, v);
        }
    } else {
        sim_apply_effects(c, immediate);
    }
    let turns_left = law_delay_turns(c, law);
    c.pending[c.n_pending as usize] = PendingLaw {
        law: law_id,
        turns_left,
    };
    c.n_pending += 1;
}

/// Appoints a prime minister: 0 if `pm` is unknown or already in office, or during a
/// cohabitation (sim.c:311-320).
#[inline(always)]
pub fn sim_change_pm(c: &mut Country, pm: u8) -> u8 {
    if pm >= PM_COUNT || pm == c.pm || c.cohab != 0 {
        return 0;
    }
    c.pm = pm;
    if pm == PM_RASSEMBLEUR {
        for r in c.relation.iter_mut() {
            *r = sim_clamp(*r as i32 + RASSEMBLEUR_INIT, 0, RELATION_MAX) as u8;
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::institutions::*;
    use crate::laws::*;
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
    fn mandate_over_at_the_last_turn() {
        let mut c = Country {
            turns_per_year: 4,
            turn: 19,
            ..Country::default()
        };
        assert_eq!(sim_mandate_over(&c), 0);
        c.turn = 20;
        assert_eq!(sim_mandate_over(&c), 1);
    }

    #[test]
    fn adoption_halves_government_opinion() {
        // LOI_SMIC: popular +4, upper -3 (readable units, x10). Its third immediate effect is
        // beyond n_immediate = 2 (laws.c:13-15): the young do not move.
        for (gov, want) in [
            (0, [540, 500, 470, 500, 500]),
            (1, [520, 500, 490, 500, 500]),
        ] {
            let mut c = Country {
                opinion: [500; 5],
                turns_per_year: 4,
                ..Country::default()
            };
            sim_law_adopt(&mut c, LOI_SMIC, gov);
            assert_eq!(c.opinion, want);
            assert_eq!(law_is_adopted(&c, LOI_SMIC), 1);
            assert_eq!(c.n_pending, 1);
            assert_eq!(law_pending_turns(&c, LOI_SMIC), 2);
        }
    }

    #[test]
    fn change_pm() {
        let mut c = Country {
            pm: PM_NONE,
            relation: [0, 50, 96, 100, 200],
            ..Country::default()
        };
        assert_eq!(sim_change_pm(&mut c, PM_COUNT), 0);
        assert_eq!(sim_change_pm(&mut c, PM_RASSEMBLEUR), 1);
        assert_eq!(c.relation, [5, 55, 100, 100, 100]);
        assert_eq!(sim_change_pm(&mut c, PM_RASSEMBLEUR), 0);
        c.cohab = 1;
        assert_eq!(sim_change_pm(&mut c, PM_TECHNOCRATE), 0);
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
