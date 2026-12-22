//! Translation of `src/sim/election.c` / `election.h` (reference tag v4.1): two-round
//! presidential election and end-of-mandate score.

use crate::sim::{ELEC_WEIGHT, sim_pillar_progress, sim_popularity, sim_theme_bonus};
use crate::sim_state::*;

// Pool of fictitious candidates (election.h:9-17); CAND_JOUEUR is the player.
pub const CAND_GAUCHE_RADICALE: u8 = 0;
pub const CAND_ECOLO: u8 = 1;
pub const CAND_CENTRE: u8 = 2;
pub const CAND_DROITE: u8 = 3;
pub const CAND_NATIONALISTE: u8 = 4;
pub const CAND_POOL_COUNT: u8 = 5;
pub const CAND_JOUEUR: u8 = CAND_POOL_COUNT;

/// The player and 4 opponents (election.h:19).
pub const ELECTION_CANDIDATES: usize = 5;
/// Opponents of the player.
pub const ELECTION_OPPONENTS: usize = ELECTION_CANDIDATES - 1;

/// `cand_orientation` (election.c:4). Exported under its C name by `mp-ffi`.
pub static CAND_ORIENTATION: [i8; CAND_POOL_COUNT as usize] = [-80, -50, 0, 40, 80];

/// Base weight of the opponents in the first round (election.c:7).
static CAND_WEIGHT: [i16; CAND_POOL_COUNT as usize] = [110, 90, 150, 160, 150];

// Balance constants (election.c:10-23), in tenths of %.
const R1_BASE: i32 = 60;
const R1_POP_NUM: i32 = 1;
const R1_POP_DEN: i32 = 2;
const R1_MIN: i16 = 40;
const R1_MAX: i16 = 600;
const R1_NOISE: i16 = 25;
const R2_POP_REF: i32 = 510;
const R2_SLOPE: i32 = 8;
const R2_NOISE: i16 = 80;
const R2_OPP_REF: i32 = 200;
const R2_MIN: i16 = 150;
const R2_MAX: i16 = 850;
const FRONT_REP_NAT: i16 = 20;
const FRONT_REP_GR: i16 = 20;

/// `ElectionResult` (election.h:23-29), 24 bytes on the 68000.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ElectionResult {
    /// `cand[0]` is the player, then 4 opponents.
    pub cand: [u8; ELECTION_CANDIDATES],
    /// Tenths of %, sum 1000.
    pub round1: [i16; ELECTION_CANDIDATES],
    /// `CAND_*` identifiers, the winner of the first round first.
    pub finalist: [u8; 2],
    /// Tenths of %, sum 1000.
    pub round2: [i16; 2],
    /// 1 if the player is elected.
    pub elected: u8,
}

// `inline(always)` on the public functions: the C-ABI wrappers in mp-ffi must not be bare tail
// calls, which LLVM emits as BRA.L (see regions.rs).

/// Orientation of the player on the -100..+100 axis, truncated to `s8` (election.c:25-28).
#[inline(always)]
pub fn sim_player_orientation(c: &Country) -> i8 {
    (c.orientation as i32 * 40 - 40) as i8
}

/// The 4 opponents of the player (election.c:30-36).
#[inline(always)]
pub fn election_opponents(orientation: u8, out: &mut [u8; ELECTION_OPPONENTS]) {
    let excluded = if orientation == ORIENT_DROITE {
        CAND_DROITE
    } else {
        CAND_CENTRE
    };
    let mut n = 0;
    for i in 0..CAND_POOL_COUNT {
        if i != excluded {
            out[n] = i;
            n += 1;
        }
    }
}

/// Record of the mandate, used by both rounds (election.c:39-44).
#[inline(always)]
fn record_bonus(c: &Country) -> i16 {
    let b = (c.unemployment_start as i32 - c.unemployment as i32) / 8
        + sim_pillar_progress(c) as i32 / 3;
    sim_clamp(b, -150, 150)
}

/// Bonus against an extreme opponent (election.c:46-51).
fn front_bonus(opponent: u8) -> i16 {
    match opponent {
        CAND_NATIONALISTE => FRONT_REP_NAT,
        CAND_GAUCHE_RADICALE => FRONT_REP_GR,
        _ => 0,
    }
}

/// Popularity plus the bonus of the campaign theme by electorate (election.c:53-64).
#[inline(always)]
pub fn sim_campaign_popularity(c: &Country) -> i16 {
    let mut o = [0i32; ELEC_COUNT as usize];
    for e in 0..ELEC_COUNT {
        o[e as usize] = c.opinion[e as usize] as i32 + sim_theme_bonus(c, c.theme, e) as i32;
    }
    let mut tot: i32 = 0;
    for (w, o) in ELEC_WEIGHT.iter().zip(&o) {
        tot += *w as i32 * o;
    }
    sim_clamp((tot + 50) / 100, 0, 1000)
}

/// Holds the presidential election (election.c:66-135): 5 draws for the first round (player,
/// then each opponent) and 1 for the second. Every field of `out` is written, not its padding.
#[inline(always)]
pub fn sim_election(c: &mut Country, out: &mut ElectionResult) {
    let porient = sim_player_orientation(c);
    let pop = sim_campaign_popularity(c);
    let rec = record_bonus(c);
    let mut w = [0i16; ELECTION_CANDIDATES];
    let mut wsum: i32 = 0;
    let mut given: i32 = 0;

    // First round.
    out.cand[0] = CAND_JOUEUR;
    let mut opponents = [0u8; ELECTION_OPPONENTS];
    election_opponents(c.orientation, &mut opponents);
    for (dst, src) in out.cand[1..].iter_mut().zip(opponents) {
        *dst = src;
    }

    out.round1[0] = sim_clamp(
        R1_BASE
            + pop as i32 * R1_POP_NUM / R1_POP_DEN
            + rec as i32
            + c.rng.range(-R1_NOISE, R1_NOISE) as i32,
        R1_MIN,
        R1_MAX,
    );

    for i in 1..ELECTION_CANDIDATES {
        let k = out.cand[i] as usize;
        let mut dist = sim_abs16((CAND_ORIENTATION[k] as i32 - porient as i32) as i16);
        if dist > 80 {
            dist = 80;
        }
        // An opponent close to the player is weakened.
        let mut wi = CAND_WEIGHT[k] as i32 * (dist as i32 + 40) / 120;
        wi += c.rng.range(-20, 20) as i32;
        if wi < 10 {
            wi = 10;
        }
        w[i] = wi as i16;
        wsum += wi;
    }
    let rest = 1000 - out.round1[0] as i32;
    let mut best = 1;
    for i in 1..ELECTION_CANDIDATES {
        out.round1[i] = (rest * w[i] as i32 / wsum) as i16;
        given += out.round1[i] as i32;
        if w[i] > w[best] {
            best = i;
        }
    }
    // The heaviest opponent takes the rounding remainder.
    out.round1[best] = (out.round1[best] as i32 + (rest - given)) as i16;

    // Top two; on a tie the first one wins (the player).
    let mut best = 0;
    for i in 1..ELECTION_CANDIDATES {
        if out.round1[i] > out.round1[best] {
            best = i;
        }
    }
    let mut second = if best == 0 { 1 } else { 0 };
    for i in 0..ELECTION_CANDIDATES {
        if i != best && out.round1[i] > out.round1[second] {
            second = i;
        }
    }
    out.finalist[0] = out.cand[best];
    out.finalist[1] = out.cand[second];

    // Second round.
    if best == 0 || second == 0 {
        let oi = if best == 0 { second } else { best };
        let opp = out.cand[oi];
        // A strong opponent in the first round stays strong.
        let p = sim_clamp(
            500 + (pop as i32 - R2_POP_REF) * R2_SLOPE / 10 + rec as i32 / 2
                - (out.round1[oi] as i32 - R2_OPP_REF) / 2
                + front_bonus(opp) as i32
                + c.rng.range(-R2_NOISE, R2_NOISE) as i32,
            R2_MIN,
            R2_MAX,
        );
        if best == 0 {
            out.round2[0] = p;
            out.round2[1] = (1000 - p as i32) as i16;
        } else {
            out.round2[0] = (1000 - p as i32) as i16;
            out.round2[1] = p;
        }
        out.elected = (p > 500) as u8;
    } else {
        // Player eliminated: the two opponents face each other.
        let a = (500
            + (out.round1[best] as i32 - out.round1[second] as i32) / 2
            + front_bonus(out.cand[second]) as i32
            - front_bonus(out.cand[best]) as i32
            + c.rng.range(-R2_NOISE, R2_NOISE) as i32) as i16;
        let a = sim_clamp(a as i32, R2_MIN, R2_MAX);
        out.round2[0] = a;
        out.round2[1] = (1000 - a as i32) as i16;
        out.elected = 0;
    }
}

/// End-of-mandate score, without second mandate, in 0..65535 (election.c:137-150).
#[inline(always)]
pub fn sim_mandate_score(c: &Country, reelected: u8) -> u16 {
    let mut s = sim_popularity(c) as i32;
    for (p, start) in c.pillars.iter().zip(&c.pillars_start) {
        s += (*p as i32 - *start as i32) / 2;
    }
    s += (c.unemployment_start as i32 - c.unemployment as i32) / 2;
    s += (c.debt_start as i32 - c.debt as i32) / 2;
    if reelected != 0 {
        s += 500;
    }
    s.clamp(0, 65535) as u16
}

// Expected values printed by the C reference (election.c at v4.1, compiled for the PC).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use crate::sim::sim_quarter;
    use crate::test_util::{Hash, full, state_country};

    fn input(r: &mut Rng, wild: bool) -> Country {
        let mut c = state_country(r, wild);
        c.theme = r.below(7) as u8;
        if wild {
            c.orientation = r.below(256) as u8;
        }
        for p in c.pillars_start.iter_mut() {
            *p = if wild { full(r) } else { r.range(0, 1000) };
        }
        c.unemployment_start = if wild { full(r) } else { r.range(200, 2500) };
        c
    }

    #[test]
    fn generated_countries_match_c() {
        for (seed, wild, want) in [(2029, false, 0x9CD5_B894), (2030, true, 0x32C5_6199)] {
            let mut r = Rng { state: seed };
            let mut h = Hash::new();
            for _ in 0..20_000 {
                let mut c = input(&mut r, wild);
                h.add(sim_quarter(&c) as i32);
                h.add(sim_pillar_progress(&c) as i32);
                h.add(sim_player_orientation(&c) as i32);
                for t in 0..=THEME_COUNT {
                    for e in 0..=ELEC_COUNT {
                        h.add(sim_theme_bonus(&c, t, e) as i32);
                    }
                }
                h.add(sim_campaign_popularity(&c) as i32);
                h.add(sim_mandate_score(&c, 0) as i32);
                h.add(sim_mandate_score(&c, 1) as i32);
                let mut opp = [0; ELECTION_OPPONENTS];
                election_opponents(c.orientation, &mut opp);
                for v in opp {
                    h.add(v as i32);
                }
                let mut out = ElectionResult::default();
                sim_election(&mut c, &mut out);
                for v in out.cand {
                    h.add(v as i32);
                }
                for v in out.round1 {
                    h.add(v as i32);
                }
                for v in [out.finalist[0] as i16, out.finalist[1] as i16] {
                    h.add(v as i32);
                }
                for v in [out.round2[0], out.round2[1], out.elected as i16] {
                    h.add(v as i32);
                }
                h.add(c.rng.state as i32);
            }
            assert_eq!(h.0, want, "wild: {wild}");
        }
    }

    /// Player first, player second, player eliminated.
    #[test]
    fn named_elections_match_c() {
        for (orientation, opinion, want, rng) in [
            (
                ORIENT_GAUCHE,
                800,
                ElectionResult {
                    cand: [5, 0, 1, 3, 4],
                    round1: [435, 76, 61, 206, 222],
                    finalist: [5, 4],
                    round2: [688, 312],
                    elected: 1,
                },
                745_495_504,
            ),
            (
                ORIENT_CENTRE,
                450,
                ElectionResult {
                    cand: [5, 0, 1, 3, 4],
                    round1: [260, 163, 95, 181, 301],
                    finalist: [4, 5],
                    round2: [628, 372],
                    elected: 0,
                },
                818_967_331,
            ),
            (
                ORIENT_DROITE,
                0,
                ElectionResult {
                    cand: [5, 0, 1, 2, 4],
                    round1: [40, 227, 246, 245, 242],
                    finalist: [1, 2],
                    round2: [438, 562],
                    elected: 0,
                },
                482_289_907,
            ),
        ] {
            let mut c = Country {
                opinion: [opinion; 5],
                orientation,
                theme: THEME_NONE,
                turns_per_year: 4,
                rng: Rng {
                    state: 1 + orientation as u32,
                },
                ..Country::default()
            };
            let mut out = ElectionResult::default();
            sim_election(&mut c, &mut out);
            assert_eq!((out, c.rng.state), (want, rng));
        }
    }

    #[test]
    fn orientation_is_truncated_to_s8() {
        let got = [0, 1, 2, 4, 5, 200, 255].map(|orientation| {
            sim_player_orientation(&Country {
                orientation,
                ..Country::default()
            })
        });
        assert_eq!(got, [-40, 0, 40, 120, -96, 24, -80]);
    }
}
