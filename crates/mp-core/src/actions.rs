//! Translation of `src/sim/actions.c` / `actions.h` (reference tag v4.1): referendum and
//! cabinet reshuffle.

use crate::effects::*;
use crate::laws::{LawDef, law_get, law_is_adopted};
use crate::parliament::parl_affinity;
use crate::sim::{
    ELEC_WEIGHT, sim_change_pm, sim_law_adopt, sim_mandate_over, sim_popularity, sim_year,
};
use crate::sim_state::*;

/// Political capital spent on a referendum (actions.h:9).
pub const REFERENDUM_CP: u8 = 6;
/// Opinion points (all electorates) if the people vote yes (actions.h:10).
pub const REFERENDUM_POP_WIN: i8 = 4;
/// Opinion points lost if they vote no (actions.h:11).
pub const REFERENDUM_POP_LOSS: i8 = 4;
/// Distrust removed by a yes (actions.h:12).
pub const REFERENDUM_DEF_WIN: i8 = 3;
/// Distrust added by a no (actions.h:13).
pub const REFERENDUM_DEF_LOSS: i8 = 10;

// Results of `sim_referendum_check` and `sim_referendum` (actions.h:15-16).
pub const RFD_OK: u8 = 0;
pub const RFD_ERR_ID: u8 = 1;
pub const RFD_ERR_CP: u8 = 2;
pub const RFD_ERR_USED: u8 = 3;
pub const RFD_ERR_ADOPTED: u8 = 4;
pub const RFD_ERR_FULL: u8 = 5;
pub const RFD_ERR_STATE: u8 = 6;

/// Political capital spent on a reshuffle (actions.h:34).
pub const RESHUFFLE_CP: u8 = 3;
/// Relation gained with each group (actions.h:35).
pub const RESHUFFLE_REL: i32 = 2;
/// Grace period, in tenths of % (actions.h:36).
pub const RESHUFFLE_GRACE: u8 = 30;
/// Immediate opinion points, all electorates (actions.h:37).
pub const RESHUFFLE_POP: i8 = 1;

// Results of `sim_reshuffle_check` and `sim_reshuffle` (actions.h:39).
pub const RSH_OK: u8 = 0;
pub const RSH_ERR_CP: u8 = 1;
pub const RSH_ERR_YEAR: u8 = 2;
pub const RSH_ERR_COHAB: u8 = 3;
pub const RSH_ERR_PM: u8 = 4;
pub const RSH_ERR_STATE: u8 = 5;

// Referendum model (actions.c:6-12), in tenths of %.
const RFD_BASE: i32 = 470;
const RFD_AFF_K: i32 = 5;
const RFD_AFF_REF: i32 = 30;
const RFD_IMM_K: i32 = 6;
const RFD_POP_REF: i32 = 450;
const RFD_POP_K: i32 = 6;
const RFD_NOISE: i16 = 40;

/// Mean orientation of each electorate (actions.c:15).
static ELEC_ORIENT: [i8; ELEC_COUNT as usize] = [-30, 0, 40, 20, -40];

/// Expected or actual outcome of a referendum (`RefResult`, actions.h), 14 bytes on the 68000.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RefResult {
    /// Share of "yes" by electorate, in tenths of %.
    pub yes_elec: [i16; ELEC_COUNT as usize],
    /// National share of "yes", in tenths of %; a majority from 500.
    pub yes: i16,
    /// 1 if the people adopt the law.
    pub adopted: u8,
}

// `inline(always)` on the public functions: the C-ABI wrappers in mp-ffi must not be bare tail
// calls, which LLVM emits as BRA.L (see regions.rs).

/// `RFD_OK`, or the reason why no referendum can be held on this law (actions.c:17-26).
#[inline(always)]
pub fn sim_referendum_check(c: &Country, law_id: u8) -> u8 {
    if law_get(law_id).is_none() {
        return RFD_ERR_ID;
    }
    if c.status != STATUS_PLAYING || sim_mandate_over(c) != 0 {
        return RFD_ERR_STATE;
    }
    if c.referendum_done != 0 {
        return RFD_ERR_USED;
    }
    if law_is_adopted(c, law_id) != 0 {
        return RFD_ERR_ADOPTED;
    }
    if c.n_pending as usize >= SIM_MAX_PENDING {
        return RFD_ERR_FULL;
    }
    if c.cp < REFERENDUM_CP {
        return RFD_ERR_CP;
    }
    RFD_OK
}

/// Immediate effect of a law on the opinion of electorate `e`, in points (actions.c:29-38).
fn immediate_for(law: &LawDef, e: u8) -> i16 {
    let mut s: i16 = 0;
    for x in &law.immediate[..law.n_immediate as usize] {
        if x.key == EFF_POP_TOUS || sim_effect_elec(x.key) == e {
            s = (s as i32 + x.value as i32) as i16;
        }
    }
    s
}

/// actions.c:40-56.
fn ref_compute(c: &Country, law: &LawDef, noise: i16, out: &mut RefResult) {
    let trust = (sim_popularity(c) as i32 - RFD_POP_REF) * RFD_POP_K / 10;
    for e in 0..ELEC_COUNT {
        let aff = parl_affinity(law.orientation, ELEC_ORIENT[e as usize]) as i32;
        let y = RFD_BASE
            + (aff - RFD_AFF_REF) * RFD_AFF_K
            + immediate_for(law, e) as i32 * RFD_IMM_K
            + trust
            + noise as i32;
        out.yes_elec[e as usize] = sim_clamp(y, 50, 950);
    }
    // Same weights as the popularity.
    let mut tot: i32 = 0;
    for (w, y) in ELEC_WEIGHT.iter().zip(out.yes_elec) {
        tot += *w as i32 * y as i32;
    }
    out.yes = ((tot + 50) / 100) as i16;
    out.adopted = (out.yes >= 500) as u8;
}

/// Deterministic forecast, without noise nor effect; all zeros for an unknown law
/// (actions.c:58-69).
#[inline(always)]
pub fn sim_referendum_preview(c: &Country, law_id: u8, out: &mut RefResult) {
    match law_get(law_id) {
        Some(law) => ref_compute(c, law, 0, out),
        None => *out = RefResult::default(),
    }
}

/// Holds the referendum: `RFD_OK` whatever the outcome, which goes to `out` if given. A refusal
/// returns `RFD_ERR_*`, draws nothing and leaves `out` untouched (actions.c:71-89).
#[inline(always)]
pub fn sim_referendum(c: &mut Country, law_id: u8, out: Option<&mut RefResult>) -> u8 {
    let mut tmp = RefResult::default();
    let r = out.unwrap_or(&mut tmp);
    let err = sim_referendum_check(c, law_id);
    if err != RFD_OK {
        return err;
    }
    // The check has already rejected an unknown law.
    let Some(law) = law_get(law_id) else {
        return RFD_ERR_ID;
    };
    c.cp -= REFERENDUM_CP;
    c.referendum_done = 1;
    let noise = c.rng.range(-RFD_NOISE, RFD_NOISE);
    ref_compute(c, law, noise, r);
    if r.adopted != 0 {
        sim_law_adopt(c, law_id, 0); // without a vote of Parliament
        sim_apply_effect(c, EFF_POP_TOUS, REFERENDUM_POP_WIN);
        sim_apply_effect(c, EFF_DEFIANCE, -REFERENDUM_DEF_WIN);
    } else {
        sim_apply_effect(c, EFF_POP_TOUS, -REFERENDUM_POP_LOSS);
        sim_apply_effect(c, EFF_DEFIANCE, REFERENDUM_DEF_LOSS);
    }
    RFD_OK
}

/// `RSH_OK`, or the reason why the prime minister cannot be replaced by `pm` (actions.c:91-99).
#[inline(always)]
pub fn sim_reshuffle_check(c: &Country, pm: u8) -> u8 {
    if c.status != STATUS_PLAYING || sim_mandate_over(c) != 0 {
        return RSH_ERR_STATE;
    }
    if c.cohab != 0 {
        return RSH_ERR_COHAB;
    }
    // Compared as `int` in C (actions.c:95). `turns_per_year == 0` never gets here: the
    // mandate is then over.
    if c.reshuffle_year as i32 == sim_year(c) as i32 + 1 {
        return RSH_ERR_YEAR;
    }
    if pm >= PM_COUNT || pm == c.pm {
        return RSH_ERR_PM;
    }
    if c.cp < RESHUFFLE_CP {
        return RSH_ERR_CP;
    }
    RSH_OK
}

/// Cabinet reshuffle: new prime minister, better relations and opinion (actions.c:101-113).
#[inline(always)]
pub fn sim_reshuffle(c: &mut Country, pm: u8) -> u8 {
    let err = sim_reshuffle_check(c, pm);
    if err != RSH_OK {
        return err;
    }
    c.cp -= RESHUFFLE_CP;
    c.reshuffle_year = (sim_year(c) as i32 + 1) as u8;
    // Clamped on its own, before the bonus below (the Rassembleur gives its own relations).
    sim_change_pm(c, pm);
    for r in c.relation.iter_mut() {
        *r = sim_clamp(*r as i32 + RESHUFFLE_REL, 0, RELATION_MAX) as u8;
    }
    c.grace_pm = RESHUFFLE_GRACE;
    sim_apply_effect(c, EFF_POP_TOUS, RESHUFFLE_POP);
    RSH_OK
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::laws::*;
    use crate::rng::Rng;
    use crate::test_util::{Hash, action_country, hash_state};

    fn hash_result(h: &mut Hash, r: &RefResult) {
        for y in r.yes_elec {
            h.add(y as i32);
        }
        h.add(r.yes as i32);
        h.add(r.adopted as i32);
    }

    #[test]
    fn generated_countries_match_c() {
        let mut r = Rng { state: 2029 };
        let mut h = Hash::new();
        let mut seen = [[0u32; 7]; 2];
        let mut outcomes = [0u32; 2];
        for _ in 0..20_000 {
            let c = action_country(&mut r);
            let law = r.below(42) as u8;
            let pm = r.below(5) as u8;
            let mut out = RefResult {
                yes: -7,
                ..RefResult::default()
            };
            sim_referendum_preview(&c, law, &mut out);
            hash_result(&mut h, &out);

            let mut a = c;
            let mut out = RefResult {
                yes: -7,
                ..RefResult::default()
            };
            h.add(sim_referendum_check(&a, law) as i32);
            let err = sim_referendum(&mut a, law, Some(&mut out));
            h.add(err as i32);
            hash_result(&mut h, &out);
            hash_state(&mut h, &a);
            seen[0][err as usize] += 1;
            if err == RFD_OK {
                outcomes[out.adopted as usize] += 1;
            }
            let mut b = c;
            assert_eq!(sim_referendum(&mut b, law, None), err);
            assert_eq!(a, b);

            let mut a = c;
            h.add(sim_reshuffle_check(&a, pm) as i32);
            let err = sim_reshuffle(&mut a, pm);
            h.add(err as i32);
            hash_state(&mut h, &a);
            seen[1][err as usize] += 1;
        }
        assert!(seen[0].iter().all(|&n| n > 0), "{seen:?}");
        assert!(seen[1][..6].iter().all(|&n| n > 0), "{seen:?}");
        assert!(outcomes.iter().all(|&n| n > 0), "{outcomes:?}");
        assert_eq!(h.0, 0x1ADE_6FD8);
    }

    fn country() -> Country {
        Country {
            opinion: [500; 5],
            relation: [0, 50, 94, 99, 100],
            turns_per_year: 4,
            cp: 10,
            pm: PM_TECHNOCRATE,
            rng: Rng { state: 1 },
            ..Country::default()
        }
    }

    #[test]
    fn refused_referendum_touches_nothing() {
        let mut c = country();
        c.cp = 5;
        let before = c;
        let mut out = RefResult {
            yes: -7,
            ..RefResult::default()
        };
        let err = sim_referendum(&mut c, LOI_SMIC, Some(&mut out));
        assert_eq!(err, RFD_ERR_CP);
        assert_eq!(c, before);
        assert_eq!(out.yes, -7);
        sim_referendum_preview(&c, LOI_COUNT, &mut out);
        assert_eq!(out, RefResult::default());
        assert_eq!(size_of::<RefResult>(), 14);
    }

    #[test]
    fn reshuffle_clamps_twice() {
        let mut c = country();
        assert_eq!(sim_reshuffle(&mut c, PM_RASSEMBLEUR), RSH_OK);
        // +5 clamped to 100, then +2 clamped to 100 (actions.c:107-109).
        assert_eq!(c.relation, [7, 57, 100, 100, 100]);
        assert_eq!((c.cp, c.reshuffle_year, c.grace_pm), (7, 1, 30));
        assert_eq!(c.opinion, [510; 5]);
        assert_eq!(sim_reshuffle(&mut c, PM_REFORMATEUR), RSH_ERR_YEAR);
    }

    #[test]
    fn zero_turns_per_year_is_refused_before_the_division() {
        let mut c = country();
        c.turns_per_year = 0;
        assert_eq!(sim_reshuffle_check(&c, PM_REFORMATEUR), RSH_ERR_STATE);
    }
}
