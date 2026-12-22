//! Translation of `src/sim/cohab.c` / `cohab.h` (reference tag v4.1): cohabitation.

use crate::institutions::sim_in_bloc;
use crate::laws::{LAW_DEFS, LOI_COUNT, law_is_adopted};
use crate::parliament::{GROUP_ORIENTATION, parl_affinity};
use crate::sim::sim_law_adopt;
use crate::sim_state::*;

/// % chance per quarter of a government law (cohab.h:23).
pub const COHAB_LAW_PCT: u16 = 50;
/// Opinion target under which a cohabitation absorbs a third of the gap (cohab.h:24).
pub const COHAB_OPINION_REF: i32 = 420;

// `inline(always)` on the public functions: the C-ABI wrappers in mp-ffi must not be bare tail
// calls, which LLVM emits as BRA.L (see regions.rs).

/// 1 during a cohabitation (cohab.c:4-7).
#[inline(always)]
pub fn sim_cohabitation(c: &Country) -> u8 {
    c.cohab
}

/// 1 for a sovereignty law, reserved to the president during a cohabitation (cohab.c:9-12).
#[inline(always)]
pub fn sim_law_sovereign(law_id: u8) -> u8 {
    LAW_DEFS
        .get(law_id as usize)
        .is_some_and(|l| l.sovereign != 0) as u8
}

/// Camp of the opposition prime minister, `ORIENT_CENTRE` outside a cohabitation
/// (cohab.c:14-20).
#[inline(always)]
pub fn sim_cohab_camp(c: &Country) -> u8 {
    if c.cohab == 0 {
        ORIENT_CENTRE
    } else if c.cohab_group <= GRP_G2 {
        ORIENT_GAUCHE
    } else if c.cohab_group == GRP_G3 {
        ORIENT_CENTRE
    } else {
        ORIENT_DROITE
    }
}

/// Starts a cohabitation, no effect if one is running (cohab.c:22-37).
#[inline(always)]
pub fn cohab_start(c: &mut Country) {
    if c.cohab != 0 {
        return;
    }
    // Largest group outside the presidential bloc, the first one on a tie. The bloc holds at
    // most 3 groups, so one is always found.
    let mut best = GRP_COUNT;
    for g in 0..GRP_COUNT {
        if sim_in_bloc(c, g) == 0
            && (best == GRP_COUNT || c.seats[g as usize] > c.seats[best as usize])
        {
            best = g;
        }
    }
    c.cohab_group = best;
    c.pm_prev = c.pm;
    c.pm = PM_OPPOSITION;
    c.cohab = 1;
    c.cohab_def_adj = 0;
    c.cohabitations = c.cohabitations.saturating_add(1);
}

/// Ends the cohabitation and restores the player's prime minister (cohab.c:39-45).
#[inline(always)]
pub fn cohab_end(c: &mut Country) {
    if c.cohab == 0 {
        return;
    }
    c.cohab = 0;
    c.pm = c.pm_prev;
    c.pm_prev = PM_NONE;
}

/// Law the government would propose next: the closest to its orientation among the
/// non-sovereign laws not adopted yet, the first one on a tie; `LOI_COUNT` if none
/// (cohab.c:49-61). As in C, `cohab_group` must be a valid group (a panic here, out of bounds
/// in C).
#[inline(always)]
pub fn sim_cohab_next_law(c: &Country) -> u8 {
    if c.cohab == 0 || c.n_pending as usize >= SIM_MAX_PENDING {
        return LOI_COUNT;
    }
    let mut best_aff: i16 = -1000;
    let mut best = LOI_COUNT;
    for id in 0..LOI_COUNT {
        if sim_law_sovereign(id) != 0 || law_is_adopted(c, id) != 0 {
            continue;
        }
        let aff = parl_affinity(
            LAW_DEFS[id as usize].orientation,
            GROUP_ORIENTATION[c.cohab_group as usize],
        );
        if aff > best_aff {
            best_aff = aff;
            best = id;
        }
    }
    best
}

/// Quarterly government proposal: id + 1 of the adopted law, 0 otherwise (cohab.c:63-73).
/// Draws once during a cohabitation in a running game, never otherwise.
#[inline(always)]
pub fn cohab_government_quarter(c: &mut Country) -> u8 {
    if c.cohab == 0 || c.status != STATUS_PLAYING {
        return 0;
    }
    if c.rng.below(100) >= COHAB_LAW_PCT {
        return 0;
    }
    let id = sim_cohab_next_law(c);
    if id >= LOI_COUNT {
        return 0;
    }
    sim_law_adopt(c, id, 1);
    c.gov_laws = c.gov_laws.saturating_add(1);
    id + 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::laws::*;
    use crate::rng::Rng;
    use crate::test_util::{Hash, action_country, hash_state};

    #[test]
    fn generated_countries_match_c() {
        let mut r = Rng { state: 2028 };
        let mut h = Hash::new();
        for _ in 0..20_000 {
            let mut c = action_country(&mut r);
            h.add(sim_cohabitation(&c) as i32);
            h.add(sim_cohab_camp(&c) as i32);
            h.add(sim_cohab_next_law(&c) as i32);
            h.add(cohab_government_quarter(&mut c) as i32);
            hash_state(&mut h, &c);
            cohab_start(&mut c);
            hash_state(&mut h, &c);
            cohab_end(&mut c);
            hash_state(&mut h, &c);
            cohab_start(&mut c);
            hash_state(&mut h, &c);
        }
        assert_eq!(h.0, 0x69B7_9347);
    }

    #[test]
    fn camp_by_group() {
        let mut c = Country {
            cohab: 1,
            ..Country::default()
        };
        for (g, want) in [
            (GRP_G1, ORIENT_GAUCHE),
            (GRP_G2, ORIENT_GAUCHE),
            (GRP_G3, ORIENT_CENTRE),
            (GRP_G4, ORIENT_DROITE),
            (GRP_G5, ORIENT_DROITE),
        ] {
            c.cohab_group = g;
            assert_eq!(sim_cohab_camp(&c), want);
        }
        c.cohab = 0;
        assert_eq!(sim_cohab_camp(&c), ORIENT_CENTRE);
    }

    #[test]
    fn start_keeps_the_first_of_a_tie_and_ends_once() {
        let mut c = Country {
            player_group: GRP_G2,
            seats: [300, 300, 300, 100, 100],
            pm: PM_REFORMATEUR,
            cohab_def_adj: -1,
            cohabitations: 255,
            ..Country::default()
        };
        cohab_start(&mut c);
        assert_eq!((c.cohab, c.cohab_group), (1, GRP_G4));
        assert_eq!((c.pm, c.pm_prev), (PM_OPPOSITION, PM_REFORMATEUR));
        assert_eq!((c.cohab_def_adj, c.cohabitations), (0, 255));
        let before = c;
        cohab_start(&mut c);
        assert_eq!(c, before);
        cohab_end(&mut c);
        assert_eq!((c.cohab, c.pm, c.pm_prev), (0, PM_REFORMATEUR, PM_NONE));
        let before = c;
        cohab_end(&mut c);
        assert_eq!(c, before);
    }

    #[test]
    fn no_draw_outside_a_running_cohabitation() {
        let mut c = Country {
            rng: Rng { state: 1 },
            ..Country::default()
        };
        assert_eq!(cohab_government_quarter(&mut c), 0);
        c.cohab = 1;
        c.status = STATUS_DESTITUE;
        assert_eq!(cohab_government_quarter(&mut c), 0);
        assert_eq!(c.rng.state, 1);
        assert_eq!(sim_law_sovereign(LOI_POLICE), 1);
        assert_eq!(sim_law_sovereign(LOI_SMIC), 0);
        assert_eq!(sim_law_sovereign(LOI_COUNT), 0);
    }
}
