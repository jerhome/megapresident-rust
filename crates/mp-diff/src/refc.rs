//! Bindings to the C reference, symbols renamed `ref_*` by `build.rs`. Only `ref_*` symbols here: the Rust side
//! of a comparison is called through its `mp_core` path.
//!
//! The `#[repr(C)]` structures of `mp-core` are passed as they are (`sizes` checks them on the host).

use mp_core::budget::BudgetPlan;
use mp_core::regions::RegionProfile;
use mp_core::rng::Rng;
use mp_core::sim_state::{Country, ELEC_COUNT, Effect, LawMask, REG_COUNT};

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
