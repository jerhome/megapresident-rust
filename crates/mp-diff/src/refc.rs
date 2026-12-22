//! Bindings to the C reference, symbols renamed `ref_*` by `build.rs`. Only `ref_*` symbols here: the Rust side
//! of a comparison is called through its `mp_core` path.
//!
//! The `#[repr(C)]` structures of `mp-core` are passed as they are (`sizes` checks them on the host).

use mp_core::actions::RefResult;
use mp_core::budget::BudgetPlan;
use mp_core::election::{CAND_POOL_COUNT, ELECTION_OPPONENTS, ElectionResult};
use mp_core::events::{EVT_COUNT, EventDef, EventDefs};
use mp_core::institutions::LegislativeResult;
use mp_core::laws::{LOI_COUNT, LawDef};
use mp_core::parliament::VoteResult;
use mp_core::regions::RegionProfile;
use mp_core::rng::Rng;
use mp_core::sim::{SimSetup, TurnReport};
use mp_core::sim_state::{
    Country, ELEC_COUNT, Effect, GRP_COUNT, LawMask, REG_COUNT, SIM_MAX_PENDING,
};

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
    fn ref_sim_budget_due(c: *const Country) -> u8;
    fn ref_sim_budget_preset_plan(preset: u8, out: *mut BudgetPlan);
    fn ref_sim_budget_plan_preset(p: *const BudgetPlan) -> u8;
    fn ref_sim_budget_plan_clamp(p: *mut BudgetPlan);
    fn ref_sim_plan_orientation(c: *const Country, p: *const BudgetPlan) -> i8;
    fn ref_sim_budget_line_opinion(line: u8, lvl: i8, e: u8) -> i16;
    fn ref_sim_plan_pillar(p: *const BudgetPlan, pil: u8) -> i16;
    fn ref_sim_plan_insincere_malus(p: *const BudgetPlan) -> i16;
    fn ref_sim_budget_plan_preview(c: *const Country, p: *const BudgetPlan, out: *mut VoteResult);
    fn ref_sim_budget_senate_amend_line(c: *const Country, p: *const BudgetPlan) -> u8;
    fn ref_sim_budget_plan_vote(c: *mut Country, p: *const BudgetPlan, out: *mut VoteResult) -> u8;
    fn ref_sim_budget_plan_force(c: *mut Country, p: *const BudgetPlan) -> u8;
    fn ref_sim_budget_amended_line(c: *const Country) -> u8;
    fn ref_sim_budget_definitive_reading(c: *mut Country) -> u8;
    fn ref_sim_budget_reconduct_plan(p: *mut BudgetPlan);
    fn ref_sim_cohab_plan(c: *const Country, out: *mut BudgetPlan);
    fn ref_sim_cohab_set_defense(c: *mut Country, adjust: i8);
    fn ref_budget_quarter_update(c: *mut Country);
    fn ref_budget_set_current(c: *mut Country, p: *const BudgetPlan);
    fn ref_budget_year_close(c: *mut Country, reconduit: *mut u8, gov: *mut u8) -> u8;
    fn ref_sizeof_budget_plan() -> u32;

    fn ref_sim_in_bloc(c: *const Country, g: u8) -> u8;
    fn ref_sim_bloc_seats(c: *const Country) -> u16;
    fn ref_sim_has_majority(c: *const Country) -> u8;
    fn ref_sim_impeach_votes(c: *const Country) -> u16;
    fn ref_sim_legislatives(c: *mut Country, out: *mut LegislativeResult);
    fn ref_sim_can_dissolve(c: *const Country) -> u8;
    fn ref_sim_dissolve(c: *mut Country, out: *mut LegislativeResult) -> u8;
    fn ref_sim_opposition_seats(c: *const Country) -> u16;
    fn ref_sim_censure_threat(c: *const Country) -> u8;
    fn ref_sim_censure_votes(c: *const Country) -> u16;
    fn ref_sim_impeach_pending(c: *const Country) -> u8;
    fn ref_sim_defense_available(c: *const Country, d: u8) -> u8;
    fn ref_sim_defend(c: *mut Country, d: u8, group: u8) -> u8;
    fn ref_inst_end_turn_quarter(
        c: *mut Country,
        censure: *mut u8,
        censure_votes: *mut u16,
        new_pm: *mut u8,
        impeach: *mut u8,
        impeach_votes: *mut u16,
        impeach_senate_votes: *mut u16,
    );
    fn ref_sizeof_legislative_result() -> u32;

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

    fn ref_sim_mandate_over(c: *const Country) -> u8;
    fn ref_sim_law_adopt(c: *mut Country, law_id: u8, gov: u8);
    fn ref_sim_change_pm(c: *mut Country, pm: u8) -> u8;
    fn ref_sim_law_sovereign(law_id: u8) -> u8;
    fn ref_law_mask_set(m: *mut LawMask, id: u8);

    fn ref_sim_quarter(c: *const Country) -> u8;
    fn ref_sim_pillar_progress(c: *const Country) -> i16;
    fn ref_sim_theme_bonus(c: *const Country, theme: u8, e: u8) -> i16;
    fn ref_sim_gauge_add(gauge: *mut u8, d: i16);

    static ref_cand_orientation: [i8; CAND_POOL_COUNT as usize];
    fn ref_sim_player_orientation(c: *const Country) -> i8;
    fn ref_election_opponents(orientation: u8, out: *mut u8);
    fn ref_sim_campaign_popularity(c: *const Country) -> i16;
    fn ref_sim_election(c: *mut Country, out: *mut ElectionResult);
    fn ref_sim_mandate_score(c: *const Country, reelected: u8) -> u16;
    fn ref_sizeof_election_result() -> u32;

    static ref_event_defs: EventDefs;
    fn ref_event_get(id: u8) -> *const EventDef;
    fn ref_events_done_get(c: *const Country, id: u8) -> u8;
    fn ref_events_done_set(c: *mut Country, id: u8);
    fn ref_events_var_value(c: *const Country, var: u8) -> i16;
    fn ref_events_cond_ok(c: *const Country, e: *const EventDef) -> u8;
    fn ref_events_eligible(c: *const Country, id: u8) -> u8;
    fn ref_events_chance_pct(c: *const Country) -> u8;
    fn ref_events_draw(c: *mut Country) -> i16;
    fn ref_events_choose(c: *mut Country, event_id: u8, choice: u8) -> u8;

    static ref_law_defs: [LawDef; LOI_COUNT as usize];
    fn ref_law_get(id: u8) -> *const LawDef;
    fn ref_law_cost(c: *const Country, law: *const LawDef) -> u8;
    fn ref_law_delay_turns(c: *const Country, law: *const LawDef) -> u8;
    fn ref_law_is_adopted(c: *const Country, id: u8) -> u8;
    fn ref_law_pending_turns(c: *const Country, id: u8) -> u8;
    fn ref_law_can_propose(c: *const Country, id: u8) -> u8;
    fn ref_law_process_pending(c: *mut Country, out: *mut u8) -> u8;

    fn ref_sim_cohabitation(c: *const Country) -> u8;
    fn ref_sim_cohab_camp(c: *const Country) -> u8;
    fn ref_cohab_start(c: *mut Country);
    fn ref_cohab_end(c: *mut Country);
    fn ref_sim_cohab_next_law(c: *const Country) -> u8;
    fn ref_cohab_government_quarter(c: *mut Country) -> u8;

    fn ref_sim_init_ex(c: *mut Country, s: *const SimSetup);
    fn ref_sim_election_due(c: *const Country) -> u8;
    fn ref_sim_game_over(c: *const Country) -> u8;
    fn ref_sim_law_cost(c: *const Country, law_id: u8) -> u8;
    fn ref_sim_propose_law(c: *mut Country, law_id: u8, out: *mut VoteResult) -> u8;
    fn ref_sim_can_force_law(c: *const Country, law_id: u8) -> u8;
    fn ref_sim_force_law(c: *mut Country, law_id: u8) -> u8;
    fn ref_sim_tv_flop_chance(c: *const Country) -> u8;
    fn ref_sim_tv_available(c: *const Country) -> u8;
    fn ref_sim_tv(c: *mut Country) -> u8;
    fn ref_sim_cp_gain(c: *const Country) -> u8;
    fn ref_sim_cp_turns_to_next(c: *const Country) -> u8;
    fn ref_sim_end_turn(c: *mut Country, report: *mut TurnReport);
    fn ref_sim_set_theme(c: *mut Country, theme: u8);
    fn ref_sim_start_second_mandate(c: *mut Country, out: *mut LegislativeResult);
    fn ref_sim_score_first(c: *const Country) -> u16;
    fn ref_sim_score_total(c: *const Country) -> u16;
    fn ref_sizeof_sim_setup() -> u32;
    fn ref_sizeof_turn_report() -> u32;

    fn ref_sim_budget_due(c: *const Country) -> u8;
    fn ref_sim_budget_plan_vote(c: *mut Country, p: *const i8, out: *mut VoteResult) -> u8;
    fn ref_sim_budget_plan_force(c: *mut Country, p: *const i8) -> u8;
    fn ref_sim_budget_definitive_reading(c: *mut Country) -> u8;
    fn ref_sim_cohab_set_defense(c: *mut Country, adjust: i8);

    fn ref_sim_referendum_check(c: *const Country, law_id: u8) -> u8;
    fn ref_sim_referendum_preview(c: *const Country, law_id: u8, out: *mut RefResult);
    fn ref_sim_referendum(c: *mut Country, law_id: u8, out: *mut RefResult) -> u8;
    fn ref_sim_reshuffle_check(c: *const Country, pm: u8) -> u8;
    fn ref_sim_reshuffle(c: *mut Country, pm: u8) -> u8;

    fn ref_sizeof_ref_result() -> u32;
    fn ref_sizeof_event_def() -> u32;
    fn ref_evt_count() -> u32;
    fn ref_sizeof_law_def() -> u32;
    fn ref_loi_count() -> u32;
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

    pub fn law_mask_set(m: &mut LawMask, id: u8) {
        // SAFETY: as in `law_mask_get`, `m` exclusive.
        unsafe { ref_law_mask_set(m, id) }
    }

    pub fn mandate_over(c: &Country) -> u8 {
        // SAFETY: as in `popularity`.
        unsafe { ref_sim_mandate_over(c) }
    }

    /// `law_id < LOI_COUNT` (the C dereferences NULL else) and `n_pending < 8`.
    pub fn law_adopt(c: &mut Country, law_id: u8, gov: u8) {
        assert!(law_id < LOI_COUNT && usize::from(c.n_pending) < SIM_MAX_PENDING);
        // SAFETY: `c` is a valid exclusive `Country`; the law and the queue slot exist, checked above.
        unsafe { ref_sim_law_adopt(c, law_id, gov) }
    }

    pub fn change_pm(c: &mut Country, pm: u8) -> u8 {
        // SAFETY: `c` is a valid exclusive `Country`; `pm` is not an index.
        unsafe { ref_sim_change_pm(c, pm) }
    }

    pub fn law_sovereign(law_id: u8) -> u8 {
        // SAFETY: pure function; the C checks `law_id`.
        unsafe { ref_sim_law_sovereign(law_id) }
    }

    /// `turns_per_year` must not be 0.
    pub fn quarter(c: &Country) -> u8 {
        assert_ne!(c.turns_per_year, 0);
        // SAFETY: as in `popularity`, the divisor is not 0.
        unsafe { ref_sim_quarter(c) }
    }

    pub fn pillar_progress(c: &Country) -> i16 {
        // SAFETY: as in `popularity`.
        unsafe { ref_sim_pillar_progress(c) }
    }

    pub fn theme_bonus(c: &Country, theme: u8, e: u8) -> i16 {
        // SAFETY: as in `popularity`; the C checks `theme` and `e`.
        unsafe { ref_sim_theme_bonus(c, theme, e) }
    }

    pub fn gauge_add(gauge: &mut u8, d: i16) {
        // SAFETY: `gauge` is valid and exclusive.
        unsafe { ref_sim_gauge_add(gauge, d) }
    }

    /// `sizeof(SimSetup)` and `sizeof(TurnReport)` in the host C build.
    pub fn sizes() -> [u32; 2] {
        // SAFETY: no argument, no side effect.
        unsafe { [ref_sizeof_sim_setup(), ref_sizeof_turn_report()] }
    }

    /// A `Country` whose every byte, padding included, comes from `byte`.
    pub fn dirty_country(mut byte: impl FnMut() -> u8) -> Country {
        let mut c = core::mem::MaybeUninit::<Country>::uninit();
        let p = c.as_mut_ptr().cast::<u8>();
        for i in 0..core::mem::size_of::<Country>() {
            // SAFETY: `i` is inside the object.
            unsafe { p.add(i).write(byte()) };
        }
        // SAFETY: every byte is written and every field is an integer or an array of integers.
        unsafe { c.assume_init() }
    }

    pub fn init_ex(c: &mut Country, s: &SimSetup) {
        // SAFETY: two valid `#[repr(C)]` structures; the C bounds every setting before indexing.
        unsafe { ref_sim_init_ex(c, s) }
    }

    pub fn election_due(c: &Country) -> u8 {
        // SAFETY: `c` is a valid `Country`, only read.
        unsafe { ref_sim_election_due(c) }
    }

    pub fn game_over(c: &Country) -> u8 {
        // SAFETY: as in `election_due`.
        unsafe { ref_sim_game_over(c) }
    }

    pub fn law_cost(c: &Country, law_id: u8) -> u8 {
        // SAFETY: as in `election_due`; the C checks `law_id`.
        unsafe { ref_sim_law_cost(c, law_id) }
    }

    pub fn propose_law(c: &mut Country, law_id: u8, out: &mut VoteResult) -> u8 {
        // SAFETY: two valid exclusive structures; the C checks `law_id` and the room in the queue.
        unsafe { ref_sim_propose_law(c, law_id, out) }
    }

    /// `turns_per_year != 0`.
    pub fn can_force_law(c: &Country, law_id: u8) -> u8 {
        assert_ne!(c.turns_per_year, 0);
        // SAFETY: `c` is a valid `Country`; the C checks `law_id`, the divisor is not 0.
        unsafe { ref_sim_can_force_law(c, law_id) }
    }

    /// `turns_per_year != 0`.
    pub fn force_law(c: &mut Country, law_id: u8) -> u8 {
        assert_ne!(c.turns_per_year, 0);
        // SAFETY: as in `can_force_law`, `c` exclusive; a law is only queued when `n_pending < 8`.
        unsafe { ref_sim_force_law(c, law_id) }
    }

    pub fn tv_flop_chance(c: &Country) -> u8 {
        // SAFETY: as in `election_due`.
        unsafe { ref_sim_tv_flop_chance(c) }
    }

    pub fn tv_available(c: &Country) -> u8 {
        // SAFETY: as in `election_due`.
        unsafe { ref_sim_tv_available(c) }
    }

    pub fn tv(c: &mut Country) -> u8 {
        // SAFETY: `c` is a valid exclusive `Country`.
        unsafe { ref_sim_tv(c) }
    }

    pub fn cp_gain(c: &Country) -> u8 {
        // SAFETY: as in `election_due`.
        unsafe { ref_sim_cp_gain(c) }
    }

    pub fn cp_turns_to_next(c: &Country) -> u8 {
        // SAFETY: as in `election_due`; no division.
        unsafe { ref_sim_cp_turns_to_next(c) }
    }

    /// A game over has no condition. In a running game: `turns_per_year != 0`, `orientation < 3`,
    /// `n_pending <= 8`, `cohab_group < 5` in a cohabitation, every Senate seat count under 12 000.
    pub fn end_turn(c: &mut Country, report: Option<&mut TurnReport>) {
        assert!(
            c.status != 0
                || (c.turns_per_year != 0
                    && c.orientation < 3
                    && usize::from(c.n_pending) <= SIM_MAX_PENDING
                    && (c.cohab == 0 || c.cohab_group < GRP_COUNT)
                    && c.senate.iter().all(|&s| s < 12_000))
        );
        let report = report.map_or(core::ptr::null_mut(), core::ptr::from_mut);
        // SAFETY: `c` is exclusive, in the domain checked above; `report` is NULL or a valid `TurnReport`.
        unsafe { ref_sim_end_turn(c, report) }
    }

    pub fn set_theme(c: &mut Country, theme: u8) {
        // SAFETY: `c` is a valid exclusive `Country`.
        unsafe { ref_sim_set_theme(c, theme) }
    }

    /// `n_pending <= 8`.
    pub fn start_second_mandate(c: &mut Country, out: Option<&mut LegislativeResult>) {
        assert!(usize::from(c.n_pending) <= SIM_MAX_PENDING);
        let out = out.map_or(core::ptr::null_mut(), core::ptr::from_mut);
        // SAFETY: `c` is exclusive and reads `pending[..n_pending]`; `out` is NULL or valid.
        unsafe { ref_sim_start_second_mandate(c, out) }
    }

    pub fn score_first(c: &Country) -> u16 {
        // SAFETY: as in `election_due`.
        unsafe { ref_sim_score_first(c) }
    }

    pub fn score_total(c: &Country) -> u16 {
        // SAFETY: as in `election_due`.
        unsafe { ref_sim_score_total(c) }
    }
}

/// C reference of `election.c`.
pub mod election {
    use super::*;

    /// `sizeof(ElectionResult)` in the host C build.
    pub fn result_size() -> u32 {
        // SAFETY: no argument, no side effect.
        unsafe { ref_sizeof_election_result() }
    }

    pub fn cand_orientation() -> &'static [i8; CAND_POOL_COUNT as usize] {
        // SAFETY: a `const` table of the C, never written.
        unsafe { &ref_cand_orientation }
    }

    pub fn player_orientation(c: &Country) -> i8 {
        // SAFETY: `c` is a valid `Country`, only read.
        unsafe { ref_sim_player_orientation(c) }
    }

    pub fn opponents(orientation: u8, out: &mut [u8; ELECTION_OPPONENTS]) {
        // SAFETY: the C writes the 4 pool ids other than the excluded one.
        unsafe { ref_election_opponents(orientation, out.as_mut_ptr()) }
    }

    pub fn campaign_popularity(c: &Country) -> i16 {
        // SAFETY: as in `player_orientation`; `theme` is checked by the C.
        unsafe { ref_sim_campaign_popularity(c) }
    }

    pub fn election(c: &mut Country, out: &mut ElectionResult) {
        // SAFETY: both are valid exclusive `#[repr(C)]` structures (size checked by the tests); the only
        // indices are pool ids built by the C.
        unsafe { ref_sim_election(c, out) }
    }

    pub fn mandate_score(c: &Country, reelected: u8) -> u16 {
        // SAFETY: as in `player_orientation`.
        unsafe { ref_sim_mandate_score(c, reelected) }
    }
}

/// Index in `table` of a pointer returned by the C, `None` for NULL.
fn index_in<T>(table: &[T], p: *const T) -> Option<usize> {
    if p.is_null() {
        return None;
    }
    let i = table.iter().position(|e| core::ptr::eq(e, p));
    Some(i.expect("pointer outside the table"))
}

/// C reference of `events.c`.
pub mod events {
    use super::*;

    /// `sizeof(EventDef)` and `EVT_COUNT` in the host C build.
    pub fn sizes() -> [u32; 2] {
        // SAFETY: no argument, no side effect.
        unsafe { [ref_sizeof_event_def(), ref_evt_count()] }
    }

    /// The generated table of the C. It is also the table the Rust functions read, as in the ROM.
    pub fn defs() -> &'static EventDefs {
        assert_eq!(
            sizes(),
            [core::mem::size_of::<EventDef>() as u32, EVT_COUNT.into()]
        );
        // SAFETY: a `const` table of the C, never written, of the layout checked above.
        unsafe { &ref_event_defs }
    }

    /// Index of the entry returned by `event_get`.
    pub fn get(id: u8) -> Option<usize> {
        // SAFETY: the C checks `id`; the pointer is only compared.
        let p = unsafe { ref_event_get(id) };
        index_in(defs(), p)
    }

    /// `id < 64` (else the C shifts by 32 or more).
    pub fn done_get(c: &Country, id: u8) -> u8 {
        assert!(id < 64);
        // SAFETY: `c` is a valid `Country`, the shift is defined.
        unsafe { ref_events_done_get(c, id) }
    }

    /// `id < 64`.
    pub fn done_set(c: &mut Country, id: u8) {
        assert!(id < 64);
        // SAFETY: as in `done_get`, `c` exclusive.
        unsafe { ref_events_done_set(c, id) }
    }

    pub fn var_value(c: &Country, var: u8) -> i16 {
        // SAFETY: `c` is a valid `Country`, only read; `var` is not an index.
        unsafe { ref_events_var_value(c, var) }
    }

    pub fn cond_ok(c: &Country, e: &EventDef) -> u8 {
        // SAFETY: two valid `#[repr(C)]` structures, only read.
        unsafe { ref_events_cond_ok(c, e) }
    }

    pub fn eligible(c: &Country, id: u8) -> u8 {
        // SAFETY: the C checks `id` against the table before any shift (ids under 51).
        unsafe { ref_events_eligible(c, id) }
    }

    pub fn chance_pct(c: &Country) -> u8 {
        // SAFETY: `c` is a valid `Country`; a null `turns_per_year` is replaced.
        unsafe { ref_events_chance_pct(c) }
    }

    pub fn draw(c: &mut Country) -> i16 {
        // SAFETY: `c` is a valid exclusive `Country`.
        unsafe { ref_events_draw(c) }
    }

    pub fn choose(c: &mut Country, event_id: u8, choice: u8) -> u8 {
        // SAFETY: `c` is a valid exclusive `Country`; the C checks both indexes, and the table is the
        // generated one, whose counts fit its arrays.
        unsafe { ref_events_choose(c, event_id, choice) }
    }
}

/// C reference of `laws.c`.
pub mod laws {
    use super::*;

    /// `sizeof(LawDef)` and `LOI_COUNT` in the host C build.
    pub fn sizes() -> [u32; 2] {
        // SAFETY: no argument, no side effect.
        unsafe { [ref_sizeof_law_def(), ref_loi_count()] }
    }

    pub fn defs() -> &'static [LawDef; LOI_COUNT as usize] {
        // SAFETY: a `const` table of the C, never written.
        unsafe { &ref_law_defs }
    }

    /// Index of the entry returned by `law_get`.
    pub fn get(id: u8) -> Option<usize> {
        // SAFETY: the C checks `id`; the pointer is only compared.
        let p = unsafe { ref_law_get(id) };
        index_in(defs(), p)
    }

    pub fn cost(c: &Country, law: &LawDef) -> u8 {
        // SAFETY: two valid `#[repr(C)]` structures, only read.
        unsafe { ref_law_cost(c, law) }
    }

    pub fn delay_turns(c: &Country, law: &LawDef) -> u8 {
        // SAFETY: as in `cost`; no overflow (255 * 63 as `u16`).
        unsafe { ref_law_delay_turns(c, law) }
    }

    pub fn is_adopted(c: &Country, id: u8) -> u8 {
        // SAFETY: `c` is a valid `Country`; the C checks `id`.
        unsafe { ref_law_is_adopted(c, id) }
    }

    /// `n_pending <= 8`.
    pub fn pending_turns(c: &Country, id: u8) -> u8 {
        assert!(usize::from(c.n_pending) <= SIM_MAX_PENDING);
        // SAFETY: the C reads `pending[..n_pending]`, inside the array.
        unsafe { ref_law_pending_turns(c, id) }
    }

    pub fn can_propose(c: &Country, id: u8) -> u8 {
        // SAFETY: `c` is a valid `Country`; the C checks `id` and only compares `n_pending`.
        unsafe { ref_law_can_propose(c, id) }
    }

    /// `n_pending <= 8`.
    pub fn process_pending(c: &mut Country, out: &mut [u8; SIM_MAX_PENDING]) -> u8 {
        assert!(usize::from(c.n_pending) <= SIM_MAX_PENDING);
        // SAFETY: `c` is exclusive; the C writes at most `n_pending` (<= 8) bytes of `out`.
        unsafe { ref_law_process_pending(c, out.as_mut_ptr()) }
    }
}

/// C reference of `cohab.c` (`sim_law_sovereign` is bound in [`sim`]).
pub mod cohab {
    use super::*;

    /// `cohab_group < 5`, where the C reads `group_orientation`.
    fn defined(c: &Country) {
        assert!(c.cohab == 0 || c.cohab_group < GRP_COUNT);
    }

    pub fn cohabitation(c: &Country) -> u8 {
        // SAFETY: `c` is a valid `Country`, only read.
        unsafe { ref_sim_cohabitation(c) }
    }

    pub fn camp(c: &Country) -> u8 {
        // SAFETY: as in `cohabitation`.
        unsafe { ref_sim_cohab_camp(c) }
    }

    pub fn start(c: &mut Country) {
        // SAFETY: `c` is a valid exclusive `Country`; a group outside the bloc always exists.
        unsafe { ref_cohab_start(c) }
    }

    pub fn end(c: &mut Country) {
        // SAFETY: `c` is a valid exclusive `Country`.
        unsafe { ref_cohab_end(c) }
    }

    pub fn next_law(c: &Country) -> u8 {
        defined(c);
        // SAFETY: `c` is a valid `Country`, `cohab_group` indexes the groups.
        unsafe { ref_sim_cohab_next_law(c) }
    }

    pub fn government_quarter(c: &mut Country) -> u8 {
        defined(c);
        // SAFETY: as in `next_law`, `c` exclusive; a law is only queued when `n_pending < 8`.
        unsafe { ref_cohab_government_quarter(c) }
    }
}

/// C reference of `actions.c`.
pub mod actions {
    use super::*;

    /// `sizeof(RefResult)` in the host C build.
    pub fn result_size() -> u32 {
        // SAFETY: no argument, no side effect.
        unsafe { ref_sizeof_ref_result() }
    }

    pub fn referendum_check(c: &Country, law_id: u8) -> u8 {
        // SAFETY: `c` is a valid `Country`; the C checks `law_id`.
        unsafe { ref_sim_referendum_check(c, law_id) }
    }

    pub fn referendum_preview(c: &Country, law_id: u8, out: &mut RefResult) {
        // SAFETY: `c` is a valid `Country`, `out` a `#[repr(C)]` `RefResult`; the C checks `law_id`.
        unsafe { ref_sim_referendum_preview(c, law_id, out) }
    }

    pub fn referendum(c: &mut Country, law_id: u8, out: Option<&mut RefResult>) -> u8 {
        let out = out.map_or(core::ptr::null_mut(), core::ptr::from_mut);
        // SAFETY: `c` is exclusive; `out` is NULL or valid, both accepted by the C; a law is only queued when
        // `n_pending < 8`.
        unsafe { ref_sim_referendum(c, law_id, out) }
    }

    pub fn reshuffle_check(c: &Country, pm: u8) -> u8 {
        // SAFETY: `c` is a valid `Country`; the year is only computed when the mandate is not over, so
        // `turns_per_year` is not 0 there.
        unsafe { ref_sim_reshuffle_check(c, pm) }
    }

    pub fn reshuffle(c: &mut Country, pm: u8) -> u8 {
        // SAFETY: as in `reshuffle_check`, `c` exclusive.
        unsafe { ref_sim_reshuffle(c, pm) }
    }
}

/// C reference of the translated functions of `budget.c`.
pub mod budget {
    use super::*;

    /// Never divides by a null `turns_per_year`: the mandate is then over.
    pub fn due(c: &Country) -> u8 {
        // SAFETY: `c` is a valid `Country`, only read.
        unsafe { ref_sim_budget_due(c) }
    }

    pub fn plan_vote(c: &mut Country, p: &BudgetPlan, out: &mut VoteResult) -> u8 {
        // SAFETY: valid structures, the C reads the 6 levels of `p` and clamps them.
        unsafe { ref_sim_budget_plan_vote(c, p.lvl.as_ptr(), out) }
    }

    pub fn plan_force(c: &mut Country, p: &BudgetPlan) -> u8 {
        // SAFETY: as in `plan_vote`.
        unsafe { ref_sim_budget_plan_force(c, p.lvl.as_ptr()) }
    }

    /// `bud_amend_line <= 6` (index of the plan).
    pub fn definitive_reading(c: &mut Country) -> u8 {
        assert!(c.bud_amend_line <= 6);
        // SAFETY: `c` is a valid exclusive `Country`, the index is checked above.
        unsafe { ref_sim_budget_definitive_reading(c) }
    }

    pub fn set_defense(c: &mut Country, adjust: i8) {
        // SAFETY: `c` is a valid exclusive `Country`.
        unsafe { ref_sim_cohab_set_defense(c, adjust) }
    }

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

    /// `sizeof(BudgetPlan)` in the host C build.
    pub fn plan_size() -> u32 {
        // SAFETY: no argument, no side effect.
        unsafe { ref_sizeof_budget_plan() }
    }

    pub fn due(c: &Country) -> u8 {
        // SAFETY: `c` is a valid `Country`, only read; with `turns_per_year == 0` the mandate is over before
        // the C divides.
        unsafe { ref_sim_budget_due(c) }
    }

    pub fn preset_plan(preset: u8) -> BudgetPlan {
        let mut p = BudgetPlan::default();
        // SAFETY: `p` is a valid plan, written by the C, which checks `preset`.
        unsafe { ref_sim_budget_preset_plan(preset, &mut p) };
        p
    }

    pub fn plan_preset(p: &BudgetPlan) -> u8 {
        // SAFETY: a valid plan, only read.
        unsafe { ref_sim_budget_plan_preset(p) }
    }

    pub fn plan_clamp(p: &mut BudgetPlan) {
        // SAFETY: a valid plan.
        unsafe { ref_sim_budget_plan_clamp(p) }
    }

    pub fn orientation(c: &Country, p: &BudgetPlan) -> i8 {
        // SAFETY: valid arguments, only read; no field is used as an index.
        unsafe { ref_sim_plan_orientation(c, p) }
    }

    pub fn line_opinion(line: u8, lvl: i8, e: u8) -> i16 {
        // SAFETY: the C checks `line` and `e`, and clamps `lvl`.
        unsafe { ref_sim_budget_line_opinion(line, lvl, e) }
    }

    pub fn pillar(p: &BudgetPlan, pil: u8) -> i16 {
        // SAFETY: a valid plan, only read; the C checks `pil`.
        unsafe { ref_sim_plan_pillar(p, pil) }
    }

    pub fn insincere_malus(p: &BudgetPlan) -> i16 {
        // SAFETY: a valid plan, only read.
        unsafe { ref_sim_plan_insincere_malus(p) }
    }

    pub fn preview(c: &Country, p: &BudgetPlan, out: &mut VoteResult) {
        // SAFETY: valid arguments, `out` is the only one written.
        unsafe { ref_sim_budget_plan_preview(c, p, out) }
    }

    pub fn senate_amend_line(c: &Country, p: &BudgetPlan) -> u8 {
        // SAFETY: valid arguments, only read.
        unsafe { ref_sim_budget_senate_amend_line(c, p) }
    }

    pub fn plan_vote(c: &mut Country, p: &BudgetPlan, out: &mut VoteResult) -> u8 {
        // SAFETY: three distinct valid objects.
        unsafe { ref_sim_budget_plan_vote(c, p, out) }
    }

    pub fn plan_force(c: &mut Country, p: &BudgetPlan) -> u8 {
        // SAFETY: two distinct valid objects.
        unsafe { ref_sim_budget_plan_force(c, p) }
    }

    pub fn amended_line(c: &Country) -> u8 {
        // SAFETY: `c` is a valid `Country`, only read.
        unsafe { ref_sim_budget_amended_line(c) }
    }

    /// `bud_amend_line` indexes the 6 levels without a check: the call is only defined with a value of 0..=6,
    /// or when the C refuses before the index (`budget_done == 0`, no political capital). The assertion keeps
    /// the callers there.
    pub fn definitive_reading(c: &mut Country) -> u8 {
        assert!(c.bud_amend_line <= 6 || c.budget_done == 0 || c.cp == 0);
        // SAFETY: `c` is a valid `Country`, and the index is in range or not reached (asserted above).
        unsafe { ref_sim_budget_definitive_reading(c) }
    }

    pub fn reconduct_plan(p: &mut BudgetPlan) {
        // SAFETY: a valid plan.
        unsafe { ref_sim_budget_reconduct_plan(p) }
    }

    pub fn cohab_plan(c: &Country) -> BudgetPlan {
        let mut p = BudgetPlan::default();
        // SAFETY: `c` only read, `p` written; the camp is always one of the 3 rows.
        unsafe { ref_sim_cohab_plan(c, &mut p) };
        p
    }

    pub fn cohab_set_defense(c: &mut Country, adjust: i8) {
        // SAFETY: `c` is a valid `Country`.
        unsafe { ref_sim_cohab_set_defense(c, adjust) }
    }

    pub fn quarter_update(c: &mut Country) {
        // SAFETY: `c` is a valid `Country`.
        unsafe { ref_budget_quarter_update(c) }
    }

    pub fn set_current(c: &mut Country, p: &BudgetPlan) {
        // SAFETY: two distinct valid objects.
        unsafe { ref_budget_set_current(c, p) }
    }

    pub fn year_close(c: &mut Country, reconduit: &mut u8, gov: &mut u8) -> u8 {
        // SAFETY: three distinct valid objects.
        unsafe { ref_budget_year_close(c, reconduit, gov) }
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

    /// `sizeof(LegislativeResult)` in the host C build.
    pub fn result_size() -> u32 {
        // SAFETY: no argument, no side effect.
        unsafe { ref_sizeof_legislative_result() }
    }

    pub fn legislatives(c: &mut Country, out: Option<&mut LegislativeResult>) {
        let out = out.map_or(core::ptr::null_mut(), core::ptr::from_mut);
        // SAFETY: `c` is exclusive; `out` is NULL or a valid `#[repr(C)]` `LegislativeResult`, both accepted
        // by the C; every weight is at least 5, so no division by 0.
        unsafe { ref_sim_legislatives(c, out) }
    }

    pub fn can_dissolve(c: &Country) -> u8 {
        // SAFETY: as in `in_bloc`.
        unsafe { ref_sim_can_dissolve(c) }
    }

    pub fn dissolve(c: &mut Country, out: Option<&mut LegislativeResult>) -> u8 {
        let out = out.map_or(core::ptr::null_mut(), core::ptr::from_mut);
        // SAFETY: as in `legislatives`.
        unsafe { ref_sim_dissolve(c, out) }
    }

    pub fn opposition_seats(c: &Country) -> u16 {
        // SAFETY: as in `in_bloc`.
        unsafe { ref_sim_opposition_seats(c) }
    }

    pub fn censure_threat(c: &Country) -> u8 {
        // SAFETY: as in `in_bloc`.
        unsafe { ref_sim_censure_threat(c) }
    }

    pub fn censure_votes(c: &Country) -> u16 {
        // SAFETY: as in `in_bloc`.
        unsafe { ref_sim_censure_votes(c) }
    }

    pub fn impeach_pending(c: &Country) -> u8 {
        // SAFETY: as in `in_bloc`.
        unsafe { ref_sim_impeach_pending(c) }
    }

    pub fn defense_available(c: &Country, d: u8) -> u8 {
        // SAFETY: `c` is a valid `Country`; the C checks `d` before the shift.
        unsafe { ref_sim_defense_available(c, d) }
    }

    pub fn defend(c: &mut Country, d: u8, group: u8) -> u8 {
        // SAFETY: `c` is exclusive; the C checks `d` and `group`.
        unsafe { ref_sim_defend(c, d, group) }
    }

    /// The six outputs of `inst_end_turn_quarter`, preset by the caller.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct EndTurn {
        pub censure: u8,
        pub censure_votes: u16,
        pub new_pm: u8,
        pub impeach: u8,
        pub impeach_votes: u16,
        pub impeach_senate_votes: u16,
    }

    pub fn end_turn_quarter(c: &mut Country, out: &mut EndTurn) {
        // SAFETY: `c` is exclusive; six distinct valid pointers to the fields of `out`.
        unsafe {
            ref_inst_end_turn_quarter(
                c,
                &mut out.censure,
                &mut out.censure_votes,
                &mut out.new_pm,
                &mut out.impeach,
                &mut out.impeach_votes,
                &mut out.impeach_senate_votes,
            )
        }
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
