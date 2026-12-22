//! Translation of `src/sim/senate.c` / `senate.h` (reference tag v4.1).

use crate::institutions::*;
use crate::rng::Rng;
use crate::sim::{SIM_MANDATE_YEARS, sim_core_opinion, sim_popularity, sim_year};
use crate::sim_state::*;

/// Two thirds of the 348 seats (senate.h).
pub const SENATE_IMPEACH_MAJORITY: u16 = 232;
/// Half of the Senate is renewed every 3 years (senate.h).
pub const SENATE_RENEW_YEARS: u8 = 3;

/// `senate_base` (senate.c:7): background composition, sum = 348.
static SENATE_BASE: [u16; GRP_COUNT as usize] = [22, 58, 92, 118, 58];

const SEN_K_PARTY: i32 = 8;
const SEN_K_ALLY: i32 = 3;
const SEN_K_OPP: i32 = -5;
const SEN_REF: i32 = 420;
const SEN_NOISE: i16 = 25;
const SEN_BIAS: i32 = 0;

/// Splits `total` seats in proportion to the weights, largest remainders first; on a tie the
/// lowest index wins (senate.c:18-36). `w * total` overflows with unrealistic seat counts (UB
/// in C): it wraps here.
fn distribute(out: &mut [u16; GRP_COUNT as usize], w: &[i32; GRP_COUNT as usize], total: u16) {
    let mut wsum: i32 = 0;
    let mut rem = [0i32; GRP_COUNT as usize];
    let mut given: u16 = 0;
    for &v in w.iter() {
        wsum = wsum.wrapping_add(v);
    }
    for g in 0..GRP_COUNT as usize {
        let q = w[g].wrapping_mul(total as i32);
        out[g] = (q / wsum) as u16;
        rem[g] = q % wsum;
        given = given.wrapping_add(out[g]);
    }
    while given < total {
        let mut best = 0;
        for g in 1..GRP_COUNT as usize {
            if rem[g] > rem[best] {
                best = g;
            }
        }
        out[best] = out[best].wrapping_add(1);
        rem[best] = -1;
        given += 1;
    }
}

// `inline(always)` on the public functions: the C-ABI wrappers in mp-ffi must not be bare tail
// calls, which LLVM emits as BRA.L, rejected by the scanner (see regions.rs).
/// Starting Senate: average of the colour of the starting Assemblée and of the background
/// composition (senate.c:38-47).
#[inline(always)]
pub fn sim_senate_init(c: &mut Country) {
    let mut w = [0i32; GRP_COUNT as usize];
    for g in 0..GRP_COUNT as usize {
        w[g] = c.seats[g] as i32 * 1000 / SEATS_TOTAL as i32
            + SENATE_BASE[g] as i32 * 1000 / SENATE_SEATS as i32;
    }
    distribute(&mut c.senate, &w, SENATE_SEATS);
}

/// Senate seats of the presidential bloc (senate.c:49-56).
#[inline(always)]
pub fn sim_senate_bloc_seats(c: &Country) -> u16 {
    let mut s: u16 = 0;
    for g in 0..GRP_COUNT {
        if sim_in_bloc(c, g) != 0 {
            s = s.wrapping_add(c.senate[g as usize]);
        }
    }
    s
}

/// 1 if the presidential bloc holds the absolute majority of the Senate (senate.c:58-61).
#[inline(always)]
pub fn sim_senate_has_majority(c: &Country) -> u8 {
    (sim_senate_bloc_seats(c) > SENATE_SEATS / 2) as u8
}

/// Senate seats of the groups whose relation is at least 50 (senate.c:63-70).
#[inline(always)]
pub fn sim_senate_support_seats(c: &Country) -> u16 {
    let mut s: u16 = 0;
    for g in 0..GRP_COUNT as usize {
        if c.relation[g] >= 50 {
            s = s.wrapping_add(c.senate[g]);
        }
    }
    s
}

/// Senate votes for the impeachment if it took place now: senators average the relation with
/// the base relation (senate.c:73-87).
#[inline(always)]
pub fn sim_impeach_senate_votes(c: &Country) -> u16 {
    let common = (c.gauges[JAUGE_SCANDALE as usize] as i32 - IMPEACH_SCANDALE)
        + (c.gauges[JAUGE_DEFIANCE as usize] as i32 - IMPEACH_DEFIANCE) / 2
        - (sim_popularity(c) as i32 - 400) / 10
        + SEN_BIAS;
    let mut s: u16 = 0;
    for g in 0..GRP_COUNT {
        if g == c.player_group {
            continue;
        }
        let rel = (c.relation[g as usize] as i32 + c.relation_base[g as usize] as i32) / 2;
        if 100 - rel + common >= 70 {
            s = s.wrapping_add(c.senate[g as usize]);
        }
    }
    s
}

/// 1 if both chambers would vote the impeachment now (senate.c:89-93).
#[inline(always)]
pub fn sim_impeach_would_pass(c: &Country) -> u8 {
    (sim_impeach_votes(c) >= IMPEACH_MAJORITY
        && sim_impeach_senate_votes(c) >= SENATE_IMPEACH_MAJORITY) as u8
}

/// Year of the game (0-9) of the current turn, truncated to `u8` (senate.c:96-99).
#[inline(always)]
fn game_year(c: &Country) -> u8 {
    (SIM_MANDATE_YEARS as i32 * c.mandate as i32 + sim_year(c) as i32) as u8
}

/// 1 if the Senate is renewed at the start of the current turn (senate.c:101-107). With
/// `turns_per_year == 0` and `turn != 0` the C divides by zero; this returns 0.
#[inline(always)]
pub fn sim_senate_renewal_due(c: &Country) -> u8 {
    if c.turn == 0 || !c.turn.is_multiple_of(c.turns_per_year) {
        return 0;
    }
    let gy = game_year(c);
    (gy > 0 && gy.is_multiple_of(SENATE_RENEW_YEARS)) as u8
}

/// Turns left before the next renewal of this mandate, 0 if none (senate.c:109-117).
#[inline(always)]
pub fn sim_senate_renewal_in(c: &Country) -> u8 {
    let base = (SIM_MANDATE_YEARS as i32 * c.mandate as i32) as u8;
    // `(u8)(sim_year(c) + 1)` wraps to 0 when the year is 255 (senate.c:113).
    for y in sim_year(c).wrapping_add(1)..SIM_MANDATE_YEARS {
        if (base as i32 + y as i32) % SENATE_RENEW_YEARS as i32 == 0 {
            return (y as i32 * c.turns_per_year as i32 - c.turn as i32) as u8;
        }
    }
    0
}

/// Renews half of the Senate according to popularity; `before` receives the previous seats
/// (senate.c:119-143).
#[inline(always)]
pub fn sim_senate_renew(c: &mut Country, mut before: Option<&mut [u16; GRP_COUNT as usize]>) {
    let mut w = [0i32; GRP_COUNT as usize];
    let mut keep = [0u16; GRP_COUNT as usize];
    let mut add = [0u16; GRP_COUNT as usize];
    let mut pool: u16 = SENATE_SEATS;
    let mut noise = Rng::default();
    let score = (3 * sim_popularity(c) as i32 + sim_core_opinion(c) as i32) / 4;

    // Noise comes from a derived generator: the stream of c->rng is not consumed (senate.c:128).
    noise.seed(c.rng.state ^ 0x5E4A_7E00 ^ ((c.turn as u32) << 8));
    for g in 0..GRP_COUNT as usize {
        let dist = sim_abs16((g as i32 - c.player_group as i32) as i16);
        let k = if dist == 0 {
            SEN_K_PARTY
        } else if dist == 1 {
            SEN_K_ALLY
        } else {
            SEN_K_OPP
        };
        let mut f = 1000 + (score - SEN_REF) * k / 10 + noise.range(-SEN_NOISE, SEN_NOISE) as i32;
        f = f.clamp(500, 1600);
        if let Some(b) = before.as_deref_mut() {
            b[g] = c.senate[g];
        }
        keep[g] = c.senate[g] / 2;
        pool = pool.wrapping_sub(keep[g]);
        w[g] = c.senate[g] as i32 * f / 1000 * f / 1000;
        if w[g] < 1 {
            w[g] = 1;
        }
    }
    distribute(&mut add, &w, pool);
    for g in 0..GRP_COUNT as usize {
        c.senate[g] = keep[g].wrapping_add(add[g]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::{Hash, country};

    // Expected values printed by a C program running the reference (v4.1) on the same inputs.
    #[test]
    fn generated_countries_match_c() {
        for (seed, wild, want) in [(2026, false, 0xF299_DCF4), (2027, true, 0x2E62_FC62)] {
            let mut r = Rng { state: seed };
            let mut h = Hash::new();
            for _ in 0..20_000 {
                let mut c = country(&mut r, wild);
                for v in c.relation_base.iter_mut() {
                    *v = if wild {
                        (r.next_u32() >> 16) as u8
                    } else {
                        r.below(101) as u8
                    };
                }
                // Bounded so that `w * total` does not overflow (UB in C).
                for v in c.senate.iter_mut() {
                    *v = r.below(if wild { 12000 } else { 140 });
                }
                c.mandate = if wild {
                    (r.next_u32() >> 16) as u8
                } else {
                    r.below(2) as u8
                };
                c.rng.state = r.next_u32();

                h.add(sim_senate_bloc_seats(&c) as i32);
                h.add(sim_senate_has_majority(&c) as i32);
                h.add(sim_senate_support_seats(&c) as i32);
                h.add(sim_impeach_senate_votes(&c) as i32);
                h.add(sim_impeach_would_pass(&c) as i32);
                h.add(sim_senate_renewal_due(&c) as i32);
                h.add(sim_senate_renewal_in(&c) as i32);
                let mut d = c;
                sim_senate_init(&mut d);
                for &s in d.senate.iter() {
                    h.add(s as i32);
                }
                let mut before = [0; GRP_COUNT as usize];
                let mut d = c;
                let mut e = c;
                sim_senate_renew(&mut d, Some(&mut before));
                sim_senate_renew(&mut e, None);
                for ((&ds, &es), &b) in d.senate.iter().zip(e.senate.iter()).zip(before.iter()) {
                    h.add(ds as i32);
                    h.add(es as i32);
                    h.add(b as i32);
                }
                h.add(d.rng.state as i32);
            }
            assert_eq!(h.0, want, "wild: {wild}");
        }
    }

    #[test]
    fn init_and_successive_renewals_match_c() {
        let mut c = Country {
            opinion: [580, 550, 520, 490, 460],
            seats: [75, 140, 160, 120, 82],
            player_group: GRP_G2,
            turns_per_year: 4,
            rng: Rng { state: 12345 },
            ..Country::default()
        };
        sim_senate_init(&mut c);
        assert_eq!(c.senate, [34, 71, 94, 95, 54]);
        let mut before = [0; GRP_COUNT as usize];
        for (i, want) in [
            [35, 75, 98, 89, 51],
            [36, 81, 101, 83, 47],
            [37, 87, 104, 77, 43],
            [36, 95, 106, 72, 39],
        ]
        .into_iter()
        .enumerate()
        {
            let previous = c.senate;
            c.turn = 12 * (i as u8 + 1);
            sim_senate_renew(&mut c, Some(&mut before));
            assert_eq!(c.senate, want);
            assert_eq!(before, previous);
        }
        assert_eq!(c.rng.state, 12345);
    }

    #[test]
    fn largest_remainder_tie_goes_to_the_first_group() {
        let mut c = Country {
            senate: [1; GRP_COUNT as usize],
            player_group: GRP_G3,
            ..Country::default()
        };
        sim_senate_renew(&mut c, None);
        assert_eq!(c.senate, [70, 70, 70, 69, 69]);
    }

    #[test]
    fn year_255_and_zero_turns_per_year() {
        let mut c = Country {
            turns_per_year: 1,
            turn: 255,
            ..Country::default()
        };
        assert_eq!(sim_senate_renewal_in(&c), 1);
        assert_eq!(sim_senate_renewal_due(&c), 1);
        c.mandate = 1;
        assert_eq!(sim_senate_renewal_in(&c), 2);
        c.turns_per_year = 0;
        c.turn = 0;
        assert_eq!(sim_senate_renewal_due(&c), 0);
    }

    /// Outside the defined domain of the C: no panic.
    #[test]
    fn absurd_seat_counts_do_not_panic() {
        let mut c = Country {
            senate: [u16::MAX; GRP_COUNT as usize],
            ..Country::default()
        };
        sim_senate_renew(&mut c, None);
    }
}
