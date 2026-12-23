//! Translation of `src/sim/parliament.c` / `parliament.h` (reference tag v4.1).

use crate::institutions::sim_has_majority;
use crate::sim::{sim_popularity, sim_quarter_tick};
use crate::sim_state::*;

/// Score from which a group votes for (parliament.h).
pub const VOTE_THRESHOLD: i16 = 75;
/// Affinity above which it counts triple.
pub const VOTE_STRONG_AFF: i16 = 30;
/// Threshold raise (groups other than the player's) without an absolute majority.
pub const VOTE_RELATIVE_MALUS: i16 = 6;
/// Rassembleur prime minister: "natural" relations + 10.
pub const RASSEMBLEUR_REL: i16 = 10;

/// `group_orientation` (parliament.c:4). Exported under its C name by `mp-ffi`.
pub static GROUP_ORIENTATION: [i8; GRP_COUNT as usize] = [-80, -40, 0, 40, 80];
/// `group_seats_start` (parliament.c:5). Exported under its C name by `mp-ffi`.
pub static GROUP_SEATS_START: [u16; GRP_COUNT as usize] = [75, 140, 160, 120, 82];

/// Result of a vote (`VoteResult`, parliament.h), 22 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoteResult {
    /// 1 if the group votes for.
    pub pour: [u8; GRP_COUNT as usize],
    /// Relation + affinity.
    pub score: [i16; GRP_COUNT as usize],
    pub votes_pour: u16,
    pub votes_contre: u16,
    pub adopted: u8,
}

// `inline(always)` on the public functions: the C-ABI wrappers in mp-ffi must not be bare tail
// calls, which LLVM emits as BRA.L (68020+); the scanner rejects it (ADR 0002).

/// Orientation affinity between a law and a group: from +50 down (parliament.c:7-11).
#[inline(always)]
pub fn parl_affinity(law_orientation: i8, group_orient: i8) -> i16 {
    let diff = sim_abs16((law_orientation as i32 - group_orient as i32) as i16);
    (50 - (diff as i32 >> 1)) as i16
}

/// Vote score of group `g` (parliament.c:16-26). `g >= GRP_COUNT` is out of bounds in C
/// (undefined), a panic here.
#[inline(always)]
pub fn parl_group_score(c: &Country, g: u8, law_orientation: i8) -> i16 {
    let aff = parl_affinity(law_orientation, GROUP_ORIENTATION[g as usize]);
    let mut s: i32 = c.relation[g as usize] as i32 + aff as i32;
    if aff > VOTE_STRONG_AFF {
        s += (aff - VOTE_STRONG_AFF) as i32 * 2;
    }
    if g != c.player_group {
        let defiance = c.gauges[JAUGE_DEFIANCE as usize] as i32;
        if defiance > 20 {
            s -= (defiance - 20) / 4;
        }
        s -= c.gauges[JAUGE_SCANDALE as usize] as i32 / 10;
    }
    s as i16
}

/// Score group `g` must reach (parliament.c:28-32). Defined for any `g`.
#[inline(always)]
pub fn parl_threshold(c: &Country, g: u8) -> i16 {
    if g != c.player_group && sim_has_majority(c) == 0 {
        VOTE_THRESHOLD + VOTE_RELATIVE_MALUS
    } else {
        VOTE_THRESHOLD
    }
}

/// Deterministic vote, the country is not changed (parliament.c:34-47). Every field of `out`
/// is written; its two padding bytes (offsets 5 and 21) are not.
#[inline(always)]
pub fn parl_vote(c: &Country, law_orientation: i8, out: &mut VoteResult) {
    out.votes_pour = 0;
    out.votes_contre = 0;
    for g in 0..GRP_COUNT {
        let i = g as usize;
        let s = parl_group_score(c, g, law_orientation);
        out.score[i] = s;
        out.pour[i] = (s >= parl_threshold(c, g)) as u8;
        if out.pour[i] != 0 {
            out.votes_pour = out.votes_pour.wrapping_add(c.seats[i]);
        } else {
            out.votes_contre = out.votes_contre.wrapping_add(c.seats[i]);
        }
    }
    out.adopted = (out.votes_pour >= SEATS_MAJORITY) as u8;
}

/// Relations after a vote (parliament.c:49-63). Takes only the `VoteResult` fields that are
/// read: the C `sim_force_law` leaves the others uninitialised (sim.c:263-265).
#[inline(always)]
pub fn parl_after_vote(
    c: &mut Country,
    law_orientation: i8,
    adopted: u8,
    pour: &[u8; GRP_COUNT as usize],
) {
    for g in 0..GRP_COUNT as usize {
        let d: i16 = if adopted != 0 {
            parl_affinity(law_orientation, GROUP_ORIENTATION[g]) / 10
        } else if pour[g] != 0 {
            -2
        } else {
            0
        };
        c.relation[g] = sim_clamp(c.relation[g] as i32 + d as i32, 0, RELATION_MAX) as u8;
    }
}

/// End of turn: relations drift by one point per quarter towards their base, shifted by
/// popularity (parliament.c:65-78).
#[inline(always)]
pub fn parl_end_turn(c: &mut Country) {
    let popmod = ((sim_popularity(c) as i32 - 450) / 25) as i16;
    if sim_quarter_tick(c) == 0 {
        return;
    }
    let bonus = if c.pm == PM_RASSEMBLEUR {
        RASSEMBLEUR_REL
    } else {
        0
    };
    for g in 0..GRP_COUNT as usize {
        let target = sim_clamp(
            c.relation_base[g] as i32 + popmod as i32 + bonus as i32,
            0,
            RELATION_MAX,
        );
        if (c.relation[g] as i16) < target {
            c.relation[g] += 1;
        } else if (c.relation[g] as i16) > target {
            c.relation[g] -= 1;
        }
    }
}

/// Seats of the groups whose relation is at least 50 (parliament.c:80-87).
#[inline(always)]
pub fn parl_support_seats(c: &Country) -> u16 {
    let mut s: u16 = 0;
    for g in 0..GRP_COUNT as usize {
        if c.relation[g] >= 50 {
            s = s.wrapping_add(c.seats[g]);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use crate::test_util::{Hash, country};
    use core::mem::{offset_of, size_of};

    fn byte(r: &mut Rng) -> u8 {
        (r.next_u32() >> 16) as u8
    }

    // Expected values printed by the C reference (parliament.c at v4.1, compiled for the PC).
    #[test]
    fn sample_matches_c() {
        let mut c = Country {
            opinion: [580, 530, 400, 480, 601],
            relation: [55, 80, 55, 30, 15],
            relation_base: [55, 80, 55, 30, 15],
            seats: GROUP_SEATS_START,
            turns_per_year: 4,
            player_group: GRP_G2,
            gauges: [0, 30, 41],
            ..Country::default()
        };
        let mut v = VoteResult::default();
        parl_vote(&c, -40, &mut v);
        let want = VoteResult {
            pour: [1, 1, 1, 0, 0],
            score: [77, 170, 77, 32, -3],
            votes_pour: 375,
            votes_contre: 202,
            adopted: 1,
        };
        assert_eq!(v, want);
        assert_eq!(parl_support_seats(&c), 375);
        parl_after_vote(&mut c, -40, v.adopted, &v.pour);
        assert_eq!(c.relation, [58, 85, 58, 31, 14]);
        parl_after_vote(&mut c, -40, 0, &v.pour);
        assert_eq!(c.relation, [56, 83, 56, 31, 14]);
        c.pm = PM_RASSEMBLEUR;
        parl_end_turn(&mut c);
        assert_eq!(c.relation, [57, 84, 57, 32, 15]);

        // The u16 sums wrap.
        c.seats = [u16::MAX; 5];
        assert_eq!(parl_support_seats(&c), 65533);
        parl_vote(&c, 0, &mut v);
        assert_eq!((v.votes_pour, v.votes_contre, v.adopted), (65534, 65533, 1));
    }

    #[test]
    fn affinity_bounds_match_c() {
        assert_eq!(parl_affinity(127, -128), -77);
        assert_eq!(parl_affinity(-128, 127), -77);
        assert_eq!(parl_affinity(0, 0), 50);
        assert_eq!(parl_affinity(1, 0), 50);
    }

    #[test]
    fn generated_countries_match_c() {
        for (seed, wild, want) in [(30, false, 0xAD81_A6E2), (31, true, 0x7D07_D4BA)] {
            let mut r = Rng { state: seed };
            let mut h = Hash::new();
            for n in 0..20_000 {
                let mut c = country(&mut r, wild);
                let law = byte(&mut r) as i8;
                let other = byte(&mut r) as i8;
                for b in c.relation_base.iter_mut() {
                    *b = if wild {
                        byte(&mut r)
                    } else {
                        r.below(101) as u8
                    };
                }
                c.pm = r.below(4) as u8;
                h.add(parl_affinity(law, other) as i32);
                for g in 0..GRP_COUNT {
                    h.add(parl_group_score(&c, g, law) as i32);
                    h.add(parl_threshold(&c, g) as i32);
                }
                h.add(parl_support_seats(&c) as i32);
                let mut v = VoteResult::default();
                parl_vote(&c, law, &mut v);
                for (&pour, &score) in v.pour.iter().zip(v.score.iter()) {
                    h.add(pour as i32);
                    h.add(score as i32);
                }
                h.add(v.votes_pour as i32);
                h.add(v.votes_contre as i32);
                h.add(v.adopted as i32);
                let adopted = (byte(&mut r) & 1) * (1 + (n & 3) as u8);
                for p in v.pour.iter_mut() {
                    *p = byte(&mut r) & 3;
                }
                parl_after_vote(&mut c, other, adopted, &v.pour);
                for &rel in c.relation.iter() {
                    h.add(rel as i32);
                }
                parl_end_turn(&mut c);
                for &rel in c.relation.iter() {
                    h.add(rel as i32);
                }
            }
            assert_eq!(h.0, want, "wild: {wild}");
        }
    }

    // Values printed by the C reference; no field is wider than 16 bits, so the layout is the
    // same on the PC and on the 68000.
    #[test]
    fn vote_result_layout_matches_c() {
        assert_eq!(size_of::<VoteResult>(), 22);
        assert_eq!(offset_of!(VoteResult, score), 6);
        assert_eq!(offset_of!(VoteResult, votes_pour), 16);
        assert_eq!(offset_of!(VoteResult, votes_contre), 18);
        assert_eq!(offset_of!(VoteResult, adopted), 20);
    }
}
