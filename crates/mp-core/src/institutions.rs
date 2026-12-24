//! Translation of `src/sim/institutions.c` / `institutions.h` (reference tag v4.1): legislative
//! elections, dissolution, relative majority, motion of censure and impeachment.

use crate::cohab::{cohab_end, cohab_start};
use crate::effects::*;
use crate::parliament::GROUP_SEATS_START;
use crate::senate::{SENATE_IMPEACH_MAJORITY, sim_impeach_senate_votes};
use crate::sim::{sim_change_pm, sim_core_opinion, sim_mandate_over, sim_popularity};
use crate::sim_state::*;

/// Defiance from which a motion of censure is tabled (institutions.h:37).
pub const CENSURE_DEFIANCE: u8 = 60;

/// Scandal and defiance from which an impeachment starts (institutions.h:46-47).
pub const IMPEACH_SCANDALE: i32 = 70;
pub const IMPEACH_DEFIANCE: i32 = 60;
/// Two thirds of the 577 seats (institutions.h:48).
pub const IMPEACH_MAJORITY: u16 = 385;
/// Political capital spent on a televised defence (institutions.h:49).
pub const DEFENSE_TV_CP: u8 = 2;
/// Political capital spent on a negotiation (institutions.h:50).
pub const DEFENSE_NEGOCIER_CP: u8 = 3;

// Outcome of a motion of censure (sim.h:92).
pub const CENSURE_NONE: u8 = 0;
pub const CENSURE_REJETEE: u8 = 1;
pub const CENSURE_ADOPTEE: u8 = 2;

// Impeachment event of the turn (sim.h:93).
pub const IMP_EV_NONE: u8 = 0;
pub const IMP_EV_ENGAGEE: u8 = 1;
pub const IMP_EV_REJETEE: u8 = 2;
pub const IMP_EV_VOTEE: u8 = 3;

// Legislative elections (institutions.c:6-11), score in tenths of %.
const LEG_REF: i32 = 420;
const LEG_K_PARTY: i32 = 25;
const LEG_K_ALLY: i32 = 10;
const LEG_K_OPP: i32 = -15;
const LEG_NOISE: i16 = 60;
const LEG_DEFIANCE: u8 = 15;

// Motion of censure (institutions.c:13-17).
const CENSURE_OPP_REL: u8 = 50;
const CENSURE_VOTE_REL: i32 = 40;
const CENSURE_POP: i8 = 3;
const CENSURE_DEF_AFTER: u8 = 30;
const CENSURE_DEF_FAIL: i8 = 10;

/// Impeachment score from which a group votes for (institutions.c:19).
const IMPEACH_VOTE: i32 = 70;
/// Scandal removed if the president survives (institutions.c:20).
const IMPEACH_RELIEF: i16 = 20;
/// Quarters before a new procedure (institutions.c:21).
const IMPEACH_COOLDOWN: u8 = 4;

/// Outcome of legislative elections (`LegislativeResult`, institutions.h:10-19), 28 bytes on the
/// 68000, without padding.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LegislativeResult {
    pub seats_before: [u16; GRP_COUNT as usize],
    pub seats_after: [u16; GRP_COUNT as usize],
    /// Seats of the presidential bloc before the elections.
    pub bloc_before: u16,
    pub bloc_after: u16,
    /// 1 if the presidential bloc holds the absolute majority.
    pub majority: u8,
    /// 1 if the bloc holds the majority or loses no seat.
    pub won: u8,
    /// 1 if a cohabitation starts.
    pub cohab_started: u8,
    /// 1 if a running cohabitation ends.
    pub cohab_ended: u8,
}

// `inline(always)` on the public functions: the C-ABI wrappers in mp-ffi must not be bare tail
// calls, which LLVM emits as BRA.L (see regions.rs).

/// 1 if the group belongs to the presidential bloc: player's group and its neighbours
/// (institutions.c:23-26).
#[inline(always)]
pub fn sim_in_bloc(c: &Country, g: u8) -> u8 {
    (sim_abs16(g as i16 - c.player_group as i16) <= 1) as u8
}

/// Seats of the presidential bloc (institutions.c:28-35).
#[inline(always)]
pub fn sim_bloc_seats(c: &Country) -> u16 {
    let mut s: u16 = 0;
    for g in 0..GRP_COUNT {
        if sim_in_bloc(c, g) != 0 {
            s = s.wrapping_add(c.seats[g as usize]);
        }
    }
    s
}

/// 1 if the presidential bloc holds the absolute majority (institutions.c:37-40).
#[inline(always)]
pub fn sim_has_majority(c: &Country) -> u8 {
    (sim_bloc_seats(c) >= SEATS_MAJORITY) as u8
}

/// Legislative elections: shares out the seats, may start or end a cohabitation
/// (institutions.c:42-99). Draws once per group, in group order.
#[inline(always)]
pub fn sim_legislatives(c: &mut Country, out: Option<&mut LegislativeResult>) {
    let mut tmp = LegislativeResult::default();
    let r = out.unwrap_or(&mut tmp);
    let mut w = [0i32; GRP_COUNT as usize];
    let mut wsum: i32 = 0;
    let mut rem = [0i32; GRP_COUNT as usize];
    let mut given: u16 = 0;
    let score = (3 * sim_popularity(c) as i32 + sim_core_opinion(c) as i32) / 4;

    r.bloc_before = sim_bloc_seats(c);
    for g in 0..GRP_COUNT as usize {
        let k = match sim_abs16(g as i16 - c.player_group as i16) {
            0 => LEG_K_PARTY,
            1 => LEG_K_ALLY,
            _ => LEG_K_OPP,
        };
        let f = 1000 + (score - LEG_REF) * k / 10 + c.rng.range(-LEG_NOISE, LEG_NOISE) as i32;
        let f = f.clamp(300, 2000);
        // The weight comes from the starting seats, not from the current ones (institutions.c:61).
        w[g] = (GROUP_SEATS_START[g] as i32 * f / 1000 * f / 1000).max(5);
        wsum += w[g];
        r.seats_before[g] = c.seats[g];
    }
    // Largest remainders, the lowest index on a tie.
    for g in 0..GRP_COUNT as usize {
        let q = w[g] * SEATS_TOTAL as i32;
        c.seats[g] = (q / wsum) as u16;
        rem[g] = q % wsum;
        given += c.seats[g];
    }
    while given < SEATS_TOTAL {
        let mut best = 0;
        for g in 1..GRP_COUNT as usize {
            if rem[g] > rem[best] {
                best = g;
            }
        }
        c.seats[best] += 1;
        rem[best] = -1;
        given += 1;
    }
    for g in 0..GRP_COUNT as usize {
        r.seats_after[g] = c.seats[g];
        c.relation[g] = ((c.relation[g] as i32 + c.relation_base[g] as i32 + 1) / 2) as u8;
    }
    r.bloc_after = sim_bloc_seats(c);
    r.majority = sim_has_majority(c);
    r.won = (r.majority != 0 || r.bloc_after >= r.bloc_before) as u8;
    c.gauges[JAUGE_DEFIANCE as usize] = LEG_DEFIANCE;
    r.cohab_started = 0;
    r.cohab_ended = 0;
    if c.cohab != 0 {
        if r.won != 0 {
            cohab_end(c);
            r.cohab_ended = 1;
        }
    } else if r.won == 0 {
        cohab_start(c);
        r.cohab_started = 1;
    }
    c.dissolve_turn = c.turn.wrapping_add(1);
}

/// 1 if the Assemblée can be dissolved: once a year at most (institutions.c:101-107).
#[inline(always)]
pub fn sim_can_dissolve(c: &Country) -> u8 {
    if c.status != STATUS_PLAYING || sim_mandate_over(c) != 0 {
        return 0;
    }
    if c.impeach != IMPEACH_NONE {
        return 0;
    }
    if c.dissolve_turn == 0 {
        return 1;
    }
    // Signed: the `u16` operand is promoted to a 32-bit `int` (institutions.c:106).
    (c.turn as i32 + 1 - c.dissolve_turn as i32 >= c.turns_per_year as i32) as u8
}

/// Dissolves and holds the elections; 0 if refused, `out` is then untouched
/// (institutions.c:109-114).
#[inline(always)]
pub fn sim_dissolve(c: &mut Country, out: Option<&mut LegislativeResult>) -> u8 {
    if sim_can_dissolve(c) == 0 {
        return 0;
    }
    sim_legislatives(c, out);
    1
}

/// Seats of the opposition: groups other than the player's with a relation under 50
/// (institutions.c:118-125).
#[inline(always)]
pub fn sim_opposition_seats(c: &Country) -> u16 {
    let mut s: u16 = 0;
    for g in 0..GRP_COUNT {
        if g != c.player_group && c.relation[g as usize] < CENSURE_OPP_REL {
            s = s.wrapping_add(c.seats[g as usize]);
        }
    }
    s
}

/// 1 if a motion of censure would be tabled, never during a cohabitation
/// (institutions.c:127-132).
#[inline(always)]
pub fn sim_censure_threat(c: &Country) -> u8 {
    if c.cohab != 0 {
        return 0;
    }
    (c.gauges[JAUGE_DEFIANCE as usize] >= CENSURE_DEFIANCE
        && sim_opposition_seats(c) >= SEATS_MAJORITY) as u8
}

/// Votes for the motion of censure if it took place now (institutions.c:134-143).
#[inline(always)]
pub fn sim_censure_votes(c: &Country) -> u16 {
    let lim = CENSURE_VOTE_REL
        + (c.gauges[JAUGE_DEFIANCE as usize] as i32 - CENSURE_DEFIANCE as i32) / 3
        + c.gauges[JAUGE_SCANDALE as usize] as i32 / 10;
    let mut s: u16 = 0;
    for g in 0..GRP_COUNT {
        if g != c.player_group && (c.relation[g as usize] as i32) < lim {
            s = s.wrapping_add(c.seats[g as usize]);
        }
    }
    s
}

/// 1 while the player may defend against an impeachment (institutions.c:147-150).
#[inline(always)]
pub fn sim_impeach_pending(c: &Country) -> u8 {
    (c.impeach == IMPEACH_DEFENSE) as u8
}

/// Votes for the impeachment if it took place now (institutions.c:152-164).
#[inline(always)]
pub fn sim_impeach_votes(c: &Country) -> u16 {
    let common = (c.gauges[JAUGE_SCANDALE as usize] as i32 - IMPEACH_SCANDALE)
        + (c.gauges[JAUGE_DEFIANCE as usize] as i32 - IMPEACH_DEFIANCE) / 2
        - (sim_popularity(c) as i32 - 400) / 10;
    let mut s: u16 = 0;
    for g in 0..GRP_COUNT {
        if g == c.player_group {
            continue;
        }
        if 100 - c.relation[g as usize] as i32 + common >= IMPEACH_VOTE {
            s = s.wrapping_add(c.seats[g as usize]);
        }
    }
    s
}

/// 1 if the defence `d` can be used: procedure running, not used yet, enough political capital
/// (institutions.c:166-173).
#[inline(always)]
pub fn sim_defense_available(c: &Country, d: u8) -> u8 {
    if sim_impeach_pending(c) == 0 || d >= DEFENSE_COUNT {
        return 0;
    }
    if c.impeach_def & (1 << d) != 0 {
        return 0;
    }
    match d {
        DEFENSE_TV => (c.cp >= DEFENSE_TV_CP) as u8,
        DEFENSE_NEGOCIER => (c.cp >= DEFENSE_NEGOCIER_CP) as u8,
        _ => 1,
    }
}

/// Uses the defence `d`; `group` only matters to `DEFENSE_NEGOCIER`. Returns 0 without any
/// change if refused (institutions.c:175-198).
#[inline(always)]
pub fn sim_defend(c: &mut Country, d: u8, group: u8) -> u8 {
    if sim_defense_available(c, d) == 0 {
        return 0;
    }
    match d {
        DEFENSE_TV => {
            c.cp -= DEFENSE_TV_CP;
            // Gauge points, not scaled as `EFF_SCANDALE` would be (institutions.c:181).
            sim_gauge_add(&mut c.gauges[JAUGE_SCANDALE as usize], -10);
            sim_apply_effect(c, EFF_POP_TOUS, 1);
        }
        DEFENSE_SACRIFICE => {
            sim_gauge_add(&mut c.gauges[JAUGE_SCANDALE as usize], -15);
            sim_apply_effect(c, EFF_DEFIANCE, -5);
            sim_apply_effect(c, EFF_POP_TOUS, -1);
            sim_apply_effect(c, EFF_REL_PARTI, -5);
        }
        _ => {
            if group >= GRP_COUNT || group == c.player_group {
                return 0;
            }
            c.cp -= DEFENSE_NEGOCIER_CP;
            sim_apply_effect(c, EFF_REL_G1 + group, 15);
        }
    }
    c.impeach_def |= 1 << d;
    1
}

/// Prime minister appointed after a censure (institutions.c:200-204).
fn next_pm(pm: u8) -> u8 {
    if pm >= PM_COUNT {
        return PM_RASSEMBLEUR;
    }
    (pm + 1) % PM_COUNT
}

/// End of quarter: vote or start of an impeachment, otherwise motion of censure
/// (institutions.c:206-257). Like the C, only writes the outputs of what happened: the caller
/// initialises them all.
#[inline(always)]
pub fn inst_end_turn_quarter(
    c: &mut Country,
    censure: &mut u8,
    censure_votes: &mut u16,
    new_pm: &mut u8,
    impeach: &mut u8,
    impeach_votes: &mut u16,
    impeach_senate_votes: &mut u16,
) {
    if c.impeach == IMPEACH_DEFENSE {
        let v = sim_impeach_votes(c);
        let vs = sim_impeach_senate_votes(c);
        *impeach_votes = v;
        *impeach_senate_votes = vs;
        c.impeach = IMPEACH_NONE;
        c.impeach_def = 0;
        if v >= IMPEACH_MAJORITY && vs >= SENATE_IMPEACH_MAJORITY {
            c.status = STATUS_DESTITUE;
            *impeach = IMP_EV_VOTEE;
            return;
        }
        *impeach = IMP_EV_REJETEE;
        sim_gauge_add(&mut c.gauges[JAUGE_SCANDALE as usize], -IMPEACH_RELIEF);
        c.impeach_cool = IMPEACH_COOLDOWN;
        return;
    }
    if c.impeach_cool != 0 {
        c.impeach_cool -= 1;
    } else if c.gauges[JAUGE_SCANDALE as usize] as i32 >= IMPEACH_SCANDALE
        && c.gauges[JAUGE_DEFIANCE as usize] as i32 >= IMPEACH_DEFIANCE
        && sim_mandate_over(c) == 0
    {
        c.impeach = IMPEACH_DEFENSE;
        c.impeach_def = 0;
        *impeach = IMP_EV_ENGAGEE;
        *impeach_votes = sim_impeach_votes(c);
        *impeach_senate_votes = sim_impeach_senate_votes(c);
        return;
    }

    if sim_censure_threat(c) != 0 {
        let v = sim_censure_votes(c);
        *censure_votes = v;
        if v >= SEATS_MAJORITY {
            let pm = next_pm(c.pm);
            *censure = CENSURE_ADOPTEE;
            c.censures = c.censures.wrapping_add(1);
            sim_change_pm(c, pm);
            *new_pm = pm;
            sim_apply_effect(c, EFF_POP_TOUS, -CENSURE_POP);
            c.gauges[JAUGE_DEFIANCE as usize] = CENSURE_DEF_AFTER;
        } else {
            *censure = CENSURE_REJETEE;
            sim_apply_effect(c, EFF_DEFIANCE, -CENSURE_DEF_FAIL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use crate::test_util::{Hash, full, samples};

    fn byte(r: &mut Rng) -> u8 {
        (r.next_u32() >> 16) as u8
    }

    /// Every field read by the module; any byte if `wild`. The field order is the draw order.
    fn inst_country(r: &mut Rng, wild: bool) -> Country {
        let pick = |r: &mut Rng, n: u16| if wild { byte(r) } else { r.below(n) as u8 };
        let mut c = Country::default();
        for o in c.opinion.iter_mut() {
            *o = if wild { full(r) } else { r.range(0, 1000) };
        }
        for v in c
            .gauges
            .iter_mut()
            .chain(c.relation.iter_mut())
            .chain(c.relation_base.iter_mut())
        {
            *v = pick(r, 101);
        }
        for (seats, unit) in [(&mut c.seats, 50), (&mut c.senate, 35)] {
            for s in seats.iter_mut() {
                *s = if wild {
                    full(r) as u16
                } else {
                    r.below(6) * unit
                };
            }
        }
        c.turn = pick(r, 70);
        c.turns_per_year = if wild {
            byte(r)
        } else if r.below(2) != 0 {
            12
        } else {
            4
        };
        c.orientation = pick(r, 3);
        c.player_group = r.below(if wild { 8 } else { 5 }) as u8;
        c.cp = pick(r, 16);
        c.pm = pick(r, 5);
        c.pm_prev = pick(r, 4);
        c.cohab = (r.below(3) == 0) as u8;
        c.cohab_group = pick(r, 5);
        c.dissolve_turn = pick(r, 70);
        if r.below(4) == 0 {
            c.dissolve_turn = 0;
        }
        c.impeach = r.below(2) as u8;
        c.impeach_def = pick(r, 8);
        c.impeach_cool = r.below(3) as u8;
        c.status = (r.below(8) == 0) as u8;
        c.censures = byte(r);
        c.cohabitations = byte(r);
        c.rng.state = r.next_u32();
        c
    }

    fn hash_country(h: &mut Hash, c: &Country) {
        for g in 0..GRP_COUNT as usize {
            h.add(c.opinion[g] as i32);
            h.add(c.relation[g] as i32);
            h.add(c.seats[g] as i32);
        }
        for v in c.gauges {
            h.add(v as i32);
        }
        for v in [
            c.cp,
            c.pm,
            c.pm_prev,
            c.cohab,
            c.cohab_group,
            c.cohabitations,
            c.dissolve_turn,
            c.impeach,
            c.impeach_def,
            c.impeach_cool,
            c.status,
            c.censures,
        ] {
            h.add(v as i32);
        }
        h.add(c.rng.state as i32);
    }

    fn hash_legislative(h: &mut Hash, r: &LegislativeResult) {
        for (b, a) in r.seats_before.iter().zip(r.seats_after) {
            h.add(*b as i32);
            h.add(a as i32);
        }
        h.add(r.bloc_before as i32);
        h.add(r.bloc_after as i32);
        for v in [r.majority, r.won, r.cohab_started, r.cohab_ended] {
            h.add(v as i32);
        }
    }

    /// Outputs preset to distinct values, so that a missing or extra write changes the hash.
    fn hash_end_turn(h: &mut Hash, c: &mut Country) {
        let (mut censure, mut new_pm, mut impeach) = (0xA1, 0xA2, 0xA3);
        let (mut cv, mut iv, mut isv) = (0xB1B1, 0xB2B2, 0xB3B3);
        inst_end_turn_quarter(
            c,
            &mut censure,
            &mut cv,
            &mut new_pm,
            &mut impeach,
            &mut iv,
            &mut isv,
        );
        for v in [censure as u16, cv, new_pm as u16, impeach as u16, iv, isv] {
            h.add(v as i32);
        }
        hash_country(h, c);
    }

    #[test]
    fn generated_countries_match_c() {
        for (seed, wild, want) in [(2029, false, 0x74CE_C133), (2030, true, 0x5CD6_9D7D)] {
            let mut r = Rng { state: seed };
            let mut h = Hash::new();
            for _ in 0..20_000 {
                let c = inst_country(&mut r, wild);
                h.add(sim_can_dissolve(&c) as i32);
                h.add(sim_opposition_seats(&c) as i32);
                h.add(sim_censure_threat(&c) as i32);
                h.add(sim_censure_votes(&c) as i32);
                h.add(sim_impeach_pending(&c) as i32);
                h.add(sim_impeach_votes(&c) as i32);
                for d in 0..5 {
                    h.add(sim_defense_available(&c, d) as i32);
                    for g in 0..6 {
                        let mut k = c;
                        h.add(sim_defend(&mut k, d, g) as i32);
                        hash_country(&mut h, &k);
                    }
                }
                let mut res = LegislativeResult::default();
                let mut k = c;
                sim_legislatives(&mut k, Some(&mut res));
                hash_legislative(&mut h, &res);
                hash_country(&mut h, &k);
                let mut k = c;
                sim_legislatives(&mut k, None);
                hash_country(&mut h, &k);
                // Preset: a refused dissolution leaves the result untouched.
                let mut res = LegislativeResult {
                    seats_before: [0xAAAA; 5],
                    seats_after: [0xAAAA; 5],
                    bloc_before: 0xAAAA,
                    bloc_after: 0xAAAA,
                    majority: 0xAA,
                    won: 0xAA,
                    cohab_started: 0xAA,
                    cohab_ended: 0xAA,
                };
                let mut k = c;
                h.add(sim_dissolve(&mut k, Some(&mut res)) as i32);
                hash_legislative(&mut h, &res);
                hash_country(&mut h, &k);
                let mut k = c;
                hash_end_turn(&mut h, &mut k);
            }
            assert_eq!(h.0, want, "wild: {wild}");
        }
    }

    /// Every threshold of the dissolution, of the censure and of the impeachment, on both sides.
    #[test]
    fn thresholds_match_c() {
        let mut h = Hash::new();
        for turn in 0..=61 {
            for dissolve_turn in 0..=62 {
                for turns_per_year in [4, 12] {
                    h.add(sim_can_dissolve(&Country {
                        turn,
                        dissolve_turn,
                        turns_per_year,
                        ..Country::default()
                    }) as i32);
                }
            }
        }
        for defiance in 58..=62 {
            for scandale in 68..=72 {
                for relation in 30..=52 {
                    for seats in [288, 289, 384, 385] {
                        for senate in 231..=233 {
                            for impeach in 0..2 {
                                let mut c = Country {
                                    opinion: [400; 5],
                                    relation: [relation; 5],
                                    relation_base: [relation; 5],
                                    gauges: [0, scandale, defiance],
                                    seats: [0, seats, 0, 0, 0],
                                    senate: [0, senate, 0, 0, 0],
                                    turns_per_year: 4,
                                    impeach,
                                    pm: relation % 5,
                                    censures: 255,
                                    ..Country::default()
                                };
                                hash_end_turn(&mut h, &mut c);
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(h.0, 0xB532_24B9);
    }

    #[test]
    fn legislatives_won_lost_and_ending_a_cohabitation() {
        let a = Country {
            opinion: [580, 530, 400, 480, 601],
            relation: [55, 80, 55, 30, 15],
            relation_base: [50, 75, 54, 20, 16],
            seats: [75, 140, 160, 120, 82],
            turn: 13,
            turns_per_year: 4,
            player_group: GRP_G2,
            pm: PM_REFORMATEUR,
            pm_prev: PM_NONE,
            rng: Rng { state: 12345 },
            ..Country::default()
        };
        let won = LegislativeResult {
            seats_before: a.seats,
            seats_after: [86, 199, 180, 69, 43],
            bloc_before: 375,
            bloc_after: 465,
            majority: 1,
            won: 1,
            cohab_started: 0,
            cohab_ended: 0,
        };
        let mut r = LegislativeResult::default();

        let mut c = a;
        sim_legislatives(&mut c, Some(&mut r));
        assert_eq!(r, won);
        assert_eq!(c.seats, won.seats_after);
        assert_eq!(c.relation, [53, 78, 55, 25, 16]);
        assert_eq!((c.gauges[2], c.dissolve_turn, c.cohab), (15, 14, 0));
        assert_eq!(c.rng.state, 718_842_323);

        let mut c = a;
        c.opinion = [100; 5];
        sim_legislatives(&mut c, Some(&mut r));
        assert_eq!(r.seats_after, [38, 13, 80, 271, 175]);
        assert_eq!((r.bloc_after, r.majority, r.won), (131, 0, 0));
        assert_eq!((r.cohab_started, r.cohab_ended), (1, 0));
        assert_eq!((c.cohab, c.cohab_group), (1, GRP_G4));
        assert_eq!((c.pm, c.pm_prev), (PM_OPPOSITION, PM_REFORMATEUR));

        let mut c = a;
        c.cohab = 1;
        c.cohab_group = GRP_G5;
        c.pm = PM_OPPOSITION;
        c.pm_prev = PM_REFORMATEUR;
        c.turn = 255;
        sim_legislatives(&mut c, Some(&mut r));
        assert_eq!(
            r,
            LegislativeResult {
                cohab_ended: 1,
                ..won
            }
        );
        assert_eq!((c.cohab, c.pm, c.pm_prev), (0, PM_REFORMATEUR, PM_NONE));
        assert_eq!(c.dissolve_turn, 0);
    }

    #[test]
    fn refused_negotiation_changes_nothing() {
        let c = Country {
            impeach: IMPEACH_DEFENSE,
            cp: 3,
            player_group: GRP_G2,
            ..Country::default()
        };
        for group in [GRP_G2, GRP_COUNT, 255] {
            let mut k = c;
            assert_eq!(sim_defend(&mut k, DEFENSE_NEGOCIER, group), 0);
            assert_eq!(k, c);
        }
        let mut k = c;
        assert_eq!(sim_defend(&mut k, DEFENSE_NEGOCIER, GRP_G5), 1);
        assert_eq!((k.cp, k.relation[4], k.impeach_def), (0, 15, 0b100));
    }

    // Expected values printed by the C reference; generated inputs: see the tests of `sim`.
    #[test]
    fn samples_match_c() {
        let got = samples().map(|c| {
            (
                sim_has_majority(&c),
                sim_bloc_seats(&c),
                sim_impeach_votes(&c),
                core::array::from_fn(|g| sim_in_bloc(&c, g as u8)),
            )
        });
        assert_eq!(
            got,
            [
                (1, 375, 0, [1, 1, 1, 0, 0]),
                (1, 362, 82, [0, 0, 1, 1, 1]),
                (1, 420, 277, [0, 1, 1, 1, 0]),
            ]
        );
    }
}
