//! Bindings to the C reference, symbols renamed `ref_*` by `build.rs`. Only `ref_*` symbols here: the Rust side
//! of a comparison is called through its `mp_core` path.
//!
//! The `#[repr(C)]` structures of `mp-core` are passed as they are (`sizes` checks them on the host).

use mp_core::budget::BudgetPlan;
use mp_core::parliament::VoteResult;
use mp_core::regions::RegionProfile;
use mp_core::rng::Rng;
use mp_core::sim_state::{Country, ELEC_COUNT, Effect, GRP_COUNT, LawMask, REG_COUNT};

unsafe extern "C" {
    fn ref_rng_seed(r: *mut Rng, seed: u32);
    fn ref_rng_next(r: *mut Rng) -> u32;
    fn ref_rng_below(r: *mut Rng, n: u16) -> u16;
    fn ref_rng_range(r: *mut Rng, lo: i16, hi: i16) -> i16;

    fn ref_sim_effect_elec(key: u8) -> u8;
    fn ref_sim_effect_scale(key: u8) -> i16;
    fn ref_sim_apply_effect(c: *mut Country, key: u8, value: i8);
    fn ref_sim_apply_effects(c: *mut Country, effects: *const Effect, count: u8);

    static ref_region_profiles: [RegionProfile; REG_COUNT];
    fn ref_sim_region_popularity(c: *const Country, region: u8) -> i16;
    fn ref_sim_region_gap_target(c: *const Country, region: u8) -> i16;
    fn ref_sim_region_init(c: *mut Country);
    fn ref_sim_region_update(c: *mut Country);

    static ref_elec_weight: [u8; ELEC_COUNT as usize];
    fn ref_sim_popularity(c: *const Country) -> i16;
    fn ref_sim_core_opinion(c: *const Country) -> i16;
    fn ref_sim_mandate_turns(c: *const Country) -> u8;
    fn ref_sim_quarter_tick(c: *const Country) -> u8;
    fn ref_sim_year(c: *const Country) -> u8;
    fn ref_sim_step(annual: i32, acc: *mut i16, tpy: i16) -> i16;

    // `BudgetPlan` is `struct { s8 lvl[6]; }`: a pointer to its levels.
    fn ref_sim_budget_current_plan(c: *const Country, out: *mut i8);
    fn ref_sim_plan_deficit(p: *const i8) -> i16;
    fn ref_sim_plan_growth(p: *const i8) -> i16;
    fn ref_sim_plan_tension(p: *const i8) -> i16;
    fn ref_sim_plan_opinion(p: *const i8, e: u8) -> i16;

    fn ref_sim_in_bloc(c: *const Country, g: u8) -> u8;
    fn ref_sim_bloc_seats(c: *const Country) -> u16;
    fn ref_sim_has_majority(c: *const Country) -> u8;
    fn ref_sim_impeach_votes(c: *const Country) -> u16;

    fn ref_sim_opinion_target(c: *const Country, e: u8) -> i16;
    fn ref_sim_opinion_update(c: *mut Country);
    fn ref_sim_economy_update(c: *mut Country);

    static ref_group_orientation: [i8; GRP_COUNT as usize];
    static ref_group_seats_start: [u16; GRP_COUNT as usize];
    fn ref_parl_affinity(law_orientation: i8, group_orientation: i8) -> i16;
    fn ref_parl_group_score(c: *const Country, g: u8, law_orientation: i8) -> i16;
    fn ref_parl_threshold(c: *const Country, g: u8) -> i16;
    fn ref_parl_vote(c: *const Country, law_orientation: i8, out: *mut VoteResult);
    fn ref_parl_after_vote(c: *mut Country, law_orientation: i8, v: *const VoteResult);
    fn ref_parl_end_turn(c: *mut Country);
    fn ref_parl_support_seats(c: *const Country) -> u16;

    fn ref_sim_senate_init(c: *mut Country);
    fn ref_sim_senate_bloc_seats(c: *const Country) -> u16;
    fn ref_sim_senate_has_majority(c: *const Country) -> u8;
    fn ref_sim_senate_support_seats(c: *const Country) -> u16;
    fn ref_sim_impeach_senate_votes(c: *const Country) -> u16;
    fn ref_sim_impeach_would_pass(c: *const Country) -> u8;
    fn ref_sim_senate_renewal_due(c: *const Country) -> u8;
    fn ref_sim_senate_renewal_in(c: *const Country) -> u8;
    fn ref_sim_senate_renew(c: *mut Country, before: *mut u16);

    fn ref_sizeof_vote_result() -> u32;
    fn ref_sim_clamp(v: i32, lo: i16, hi: i16) -> i16;
    fn ref_sim_abs16(v: i16) -> i16;
    fn ref_law_mask_get(m: *const LawMask, id: u8) -> u8;
    fn ref_sizeof_country() -> u32;
    fn ref_sizeof_region_profile() -> u32;
    fn ref_sizeof_effect() -> u32;
}

/// `sizeof` of `Country`, `RegionProfile` and `Effect` in the host C build.
pub fn sizes() -> [u32; 3] {
    // SAFETY: no argument, no side effect.
    unsafe {
        [
            ref_sizeof_country(),
            ref_sizeof_region_profile(),
            ref_sizeof_effect(),
        ]
    }
}

/// C reference of `rng.c`.
pub mod rng {
    use super::*;

    pub fn seed(r: &mut Rng, seed: u32) {
        // SAFETY: `r` is a valid exclusive reference to a `#[repr(C)]` `Rng`, the layout of `Rng` in rng.h.
        unsafe { ref_rng_seed(r, seed) }
    }

    pub fn next(r: &mut Rng) -> u32 {
        // SAFETY: as in `seed`.
        unsafe { ref_rng_next(r) }
    }

    pub fn below(r: &mut Rng, n: u16) -> u16 {
        // SAFETY: as in `seed`.
        unsafe { ref_rng_below(r, n) }
    }

    pub fn range(r: &mut Rng, lo: i16, hi: i16) -> i16 {
        // SAFETY: as in `seed`.
        unsafe { ref_rng_range(r, lo, hi) }
    }
}

/// C reference of `effects.c`.
pub mod effects {
    use super::*;

    pub fn elec(key: u8) -> u8 {
        // SAFETY: pure function of its argument, defined for every key.
        unsafe { ref_sim_effect_elec(key) }
    }

    pub fn scale(key: u8) -> i16 {
        // SAFETY: as in `elec`.
        unsafe { ref_sim_effect_scale(key) }
    }

    pub fn apply(c: &mut Country, key: u8, value: i8) {
        // SAFETY: `c` is a valid exclusive `#[repr(C)]` `Country`; the C indexes are bounded by `key` and
        // `player_group` is checked.
        unsafe { ref_sim_apply_effect(c, key, value) }
    }

    /// Panics over 255 effects (`u8` count in C).
    pub fn apply_all(c: &mut Country, effects: &[Effect]) {
        let count = u8::try_from(effects.len()).expect("at most 255 effects");
        // SAFETY: as in `apply`; `effects` holds `count` `#[repr(C)]` effects.
        unsafe { ref_sim_apply_effects(c, effects.as_ptr(), count) }
    }
}

/// C reference of `regions.c`.
pub mod regions {
    use super::*;

    pub fn profiles() -> &'static [RegionProfile; REG_COUNT] {
        // SAFETY: a `const` table of the C, never written.
        unsafe { &ref_region_profiles }
    }

    pub fn popularity(c: &Country, region: u8) -> i16 {
        // SAFETY: `c` is a valid `Country`; an invalid region is checked by the C.
        unsafe { ref_sim_region_popularity(c, region) }
    }

    pub fn gap_target(c: &Country, region: u8) -> i16 {
        // SAFETY: as in `popularity`.
        unsafe { ref_sim_region_gap_target(c, region) }
    }

    pub fn init(c: &mut Country) {
        // SAFETY: `c` is a valid exclusive `Country`.
        unsafe { ref_sim_region_init(c) }
    }

    /// `turns_per_year` must not be 0.
    pub fn update(c: &mut Country) {
        assert_ne!(c.turns_per_year, 0);
        // SAFETY: `c` is a valid exclusive `Country`, the divisor is not 0.
        unsafe { ref_sim_region_update(c) }
    }
}

/// C reference of the translated functions of `sim.c` and of the inline functions of `sim_state.h`.
pub mod sim {
    use super::*;

    pub fn elec_weight() -> &'static [u8; ELEC_COUNT as usize] {
        // SAFETY: a `const` table of the C, never written.
        unsafe { &ref_elec_weight }
    }

    pub fn popularity(c: &Country) -> i16 {
        // SAFETY: `c` is a valid `Country`, only read.
        unsafe { ref_sim_popularity(c) }
    }

    pub fn core_opinion(c: &Country) -> i16 {
        // SAFETY: as in `popularity`.
        unsafe { ref_sim_core_opinion(c) }
    }

    pub fn mandate_turns(c: &Country) -> u8 {
        // SAFETY: as in `popularity`.
        unsafe { ref_sim_mandate_turns(c) }
    }

    pub fn quarter_tick(c: &Country) -> u8 {
        // SAFETY: as in `popularity`.
        unsafe { ref_sim_quarter_tick(c) }
    }

    /// `turns_per_year` must not be 0.
    pub fn year(c: &Country) -> u8 {
        assert_ne!(c.turns_per_year, 0);
        // SAFETY: as in `popularity`, the divisor is not 0.
        unsafe { ref_sim_year(c) }
    }

    /// `tpy` must not be 0, `acc + annual` must fit in `i32`, and not be `i32::MIN` with `tpy == -1`.
    pub fn step(annual: i32, acc: &mut i16, tpy: i16) -> i16 {
        let sum = annual.checked_add(i32::from(*acc));
        assert!(sum.is_some_and(|a| a.checked_div(i32::from(tpy)).is_some()));
        // SAFETY: `acc` is valid and exclusive; the arithmetic is defined, checked above.
        unsafe { ref_sim_step(annual, acc, tpy) }
    }

    pub fn clamp(v: i32, lo: i16, hi: i16) -> i16 {
        // SAFETY: pure function, defined for every value.
        unsafe { ref_sim_clamp(v, lo, hi) }
    }

    pub fn abs16(v: i16) -> i16 {
        // SAFETY: as in `clamp`.
        unsafe { ref_sim_abs16(v) }
    }

    pub fn law_mask_get(m: &LawMask, id: u8) -> u8 {
        // SAFETY: `m` is a valid `#[repr(C)]` `LawMask`; the C checks `id`.
        unsafe { ref_law_mask_get(m, id) }
    }
}

/// C reference of the translated functions of `budget.c`.
pub mod budget {
    use super::*;

    pub fn current_plan(c: &Country) -> BudgetPlan {
        let mut p = BudgetPlan::default();
        // SAFETY: `c` is a valid `Country`, the C writes the 6 levels of `p`.
        unsafe { ref_sim_budget_current_plan(c, p.lvl.as_mut_ptr()) };
        p
    }

    pub fn deficit(p: &BudgetPlan) -> i16 {
        // SAFETY: the 6 levels of a plan, only read; the C clamps them.
        unsafe { ref_sim_plan_deficit(p.lvl.as_ptr()) }
    }

    pub fn growth(p: &BudgetPlan) -> i16 {
        // SAFETY: as in `deficit`.
        unsafe { ref_sim_plan_growth(p.lvl.as_ptr()) }
    }

    pub fn tension(p: &BudgetPlan) -> i16 {
        // SAFETY: as in `deficit`.
        unsafe { ref_sim_plan_tension(p.lvl.as_ptr()) }
    }

    pub fn opinion(p: &BudgetPlan, e: u8) -> i16 {
        // SAFETY: as in `deficit`; an invalid electorate is checked by the C.
        unsafe { ref_sim_plan_opinion(p.lvl.as_ptr(), e) }
    }
}

/// C reference of the translated functions of `institutions.c`.
pub mod institutions {
    use super::*;

    pub fn in_bloc(c: &Country, g: u8) -> u8 {
        // SAFETY: `c` is a valid `Country`, only read; `g` is not an index.
        unsafe { ref_sim_in_bloc(c, g) }
    }

    pub fn bloc_seats(c: &Country) -> u16 {
        // SAFETY: as in `in_bloc`.
        unsafe { ref_sim_bloc_seats(c) }
    }

    pub fn has_majority(c: &Country) -> u8 {
        // SAFETY: as in `in_bloc`.
        unsafe { ref_sim_has_majority(c) }
    }

    pub fn impeach_votes(c: &Country) -> u16 {
        // SAFETY: as in `in_bloc`.
        unsafe { ref_sim_impeach_votes(c) }
    }
}

/// C reference of `opinion.c`.
pub mod opinion {
    use super::*;

    /// `orientation < 3`, `e < 5`, `debt - debt_start <= 46_370` (else `ex * ex` overflows), and
    /// `turns_per_year != 0` if `mandate > 0`.
    pub fn target(c: &Country, e: u8) -> i16 {
        assert_domain(c);
        assert!(e < ELEC_COUNT);
        // SAFETY: `c` is a valid `Country`, the table indexes and the arithmetic are checked above.
        unsafe { ref_sim_opinion_target(c, e) }
    }

    pub fn update(c: &mut Country) {
        assert_domain(c);
        // SAFETY: `c` is a valid exclusive `Country`, in the domain checked above.
        unsafe { ref_sim_opinion_update(c) }
    }

    fn assert_domain(c: &Country) {
        assert_ne!(c.turns_per_year, 0);
        assert!(c.orientation < 3);
        assert!(i32::from(c.debt) - i32::from(c.debt_start) <= 46_370);
    }
}

/// C reference of `economy.c`.
pub mod economy {
    use super::*;

    /// `turns_per_year` must not be 0.
    pub fn update(c: &mut Country) {
        assert_ne!(c.turns_per_year, 0);
        // SAFETY: `c` is a valid exclusive `Country`, the divisor is not 0.
        unsafe { ref_sim_economy_update(c) }
    }
}

/// C reference of `parliament.c`.
pub mod parliament {
    use super::*;

    /// `sizeof(VoteResult)` in the host C build.
    pub fn vote_result_size() -> u32 {
        // SAFETY: no argument, no side effect.
        unsafe { ref_sizeof_vote_result() }
    }

    pub fn group_orientation() -> &'static [i8; GRP_COUNT as usize] {
        // SAFETY: a `const` table of the C, never written.
        unsafe { &ref_group_orientation }
    }

    pub fn group_seats_start() -> &'static [u16; GRP_COUNT as usize] {
        // SAFETY: as in `group_orientation`.
        unsafe { &ref_group_seats_start }
    }

    pub fn affinity(law_orientation: i8, group_orientation: i8) -> i16 {
        // SAFETY: pure function, defined for every value.
        unsafe { ref_parl_affinity(law_orientation, group_orientation) }
    }

    /// `g < 5` (index of `relation` and of a table).
    pub fn group_score(c: &Country, g: u8, law_orientation: i8) -> i16 {
        assert!(g < GRP_COUNT);
        // SAFETY: `c` is a valid `Country`, the index is checked above.
        unsafe { ref_parl_group_score(c, g, law_orientation) }
    }

    pub fn threshold(c: &Country, g: u8) -> i16 {
        // SAFETY: `c` is a valid `Country`; `g` is not an index.
        unsafe { ref_parl_threshold(c, g) }
    }

    pub fn vote(c: &Country, law_orientation: i8, out: &mut VoteResult) {
        // SAFETY: `c` and `out` are valid `#[repr(C)]` structures, `out` exclusive.
        unsafe { ref_parl_vote(c, law_orientation, out) }
    }

    pub fn after_vote(c: &mut Country, law_orientation: i8, v: &VoteResult) {
        // SAFETY: as in `vote`; `c` is exclusive.
        unsafe { ref_parl_after_vote(c, law_orientation, v) }
    }

    pub fn end_turn(c: &mut Country) {
        // SAFETY: `c` is a valid exclusive `Country`; no division by `turns_per_year`.
        unsafe { ref_parl_end_turn(c) }
    }

    pub fn support_seats(c: &Country) -> u16 {
        // SAFETY: `c` is a valid `Country`, only read.
        unsafe { ref_parl_support_seats(c) }
    }
}

/// C reference of `senate.c`.
pub mod senate {
    use super::*;

    pub fn init(c: &mut Country) {
        // SAFETY: `c` is a valid exclusive `Country`; no overflow for any seat count.
        unsafe { ref_sim_senate_init(c) }
    }

    pub fn bloc_seats(c: &Country) -> u16 {
        // SAFETY: `c` is a valid `Country`, only read.
        unsafe { ref_sim_senate_bloc_seats(c) }
    }

    pub fn has_majority(c: &Country) -> u8 {
        // SAFETY: as in `bloc_seats`.
        unsafe { ref_sim_senate_has_majority(c) }
    }

    pub fn support_seats(c: &Country) -> u16 {
        // SAFETY: as in `bloc_seats`.
        unsafe { ref_sim_senate_support_seats(c) }
    }

    pub fn impeach_votes(c: &Country) -> u16 {
        // SAFETY: as in `bloc_seats`.
        unsafe { ref_sim_impeach_senate_votes(c) }
    }

    pub fn impeach_would_pass(c: &Country) -> u8 {
        // SAFETY: as in `bloc_seats`.
        unsafe { ref_sim_impeach_would_pass(c) }
    }

    /// `turns_per_year != 0` unless `turn == 0`.
    pub fn renewal_due(c: &Country) -> u8 {
        assert!(c.turn == 0 || c.turns_per_year != 0);
        // SAFETY: `c` is a valid `Country`; the divisor is not 0 when the C divides.
        unsafe { ref_sim_senate_renewal_due(c) }
    }

    /// `turns_per_year` must not be 0.
    pub fn renewal_in(c: &Country) -> u8 {
        assert_ne!(c.turns_per_year, 0);
        // SAFETY: `c` is a valid `Country`, the divisor is not 0.
        unsafe { ref_sim_senate_renewal_in(c) }
    }

    /// Every Senate seat count must be under 12 000 (else `w * total` overflows).
    pub fn renew(c: &mut Country, before: Option<&mut [u16; GRP_COUNT as usize]>) {
        assert!(c.senate.iter().all(|&s| s < 12_000));
        let before = before.map_or(core::ptr::null_mut(), |b| b.as_mut_ptr());
        // SAFETY: `c` is a valid exclusive `Country`; `before` is NULL or holds 5 writable seats.
        unsafe { ref_sim_senate_renew(c, before) }
    }
}
