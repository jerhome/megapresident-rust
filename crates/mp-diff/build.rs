//! Builds the whole C reference core (`src/sim` and `src/content`) so that it can live next to the Rust code.
//!
//! The reference tree is `out/ref` (made by `make ref`) or `$MP_REF_DIR`. The symbols listed in `RENAMED` are
//! renamed with a `-D` option (`rng_next` -> `ref_rng_next`) in every C file:
//!
//! - it needs no tool beyond the C compiler (`objcopy --prefix-symbols` would also rename the references to
//!   libc and is not on every host);
//! - a C function that calls another compared function reaches the reference version of it, never the Rust one
//!   (mp-core exports no C symbol, and mp-diff does not link mp-ffi).
//!
//! The bindings of `src/refc.rs` only name `ref_*` symbols, so a comparison cannot be C against C by mistake on
//! the Rust side: the Rust side is always a path of `mp_core`.
//!
//! Adding a module: see the documentation of `src/lib.rs`.

use std::path::{Path, PathBuf};

/// Exported symbols of the compared functions and tables, one line per C file.
const RENAMED: &[&[&str]] = &[
    // rng.c
    &["rng_seed", "rng_next", "rng_below", "rng_range"],
    // effects.c
    &[
        "sim_effect_elec",
        "sim_effect_scale",
        "sim_apply_effect",
        "sim_apply_effects",
    ],
    // regions.c
    &[
        "region_profiles",
        "sim_region_popularity",
        "sim_region_gap_target",
        "sim_region_init",
        "sim_region_update",
    ],
    // sim.c (leaves)
    &[
        "elec_weight",
        "sim_popularity",
        "sim_core_opinion",
        "sim_mandate_turns",
        "sim_quarter_tick",
        "sim_year",
        "sim_step",
        "sim_mandate_over",
        "sim_law_adopt",
        "sim_change_pm",
        "sim_quarter",
        "sim_pillar_progress",
        "sim_theme_bonus",
    ],
    // sim.c (the rest of the module: the game turn)
    &[
        "sim_init_ex",
        "sim_election_due",
        "sim_game_over",
        "sim_law_cost",
        "sim_propose_law",
        "sim_can_force_law",
        "sim_force_law",
        "sim_tv_flop_chance",
        "sim_tv_available",
        "sim_tv",
        "sim_cp_gain",
        "sim_cp_turns_to_next",
        "sim_end_turn",
        "sim_set_theme",
        "sim_start_second_mandate",
        "sim_score_first",
        "sim_score_total",
    ],
    // budget.c (the actions played by the whole games of tests/sim.rs)
    &[
        "sim_budget_due",
        "sim_budget_plan_vote",
        "sim_budget_plan_force",
        "sim_budget_definitive_reading",
        "sim_cohab_set_defense",
    ],
    // election.c
    &[
        "cand_orientation",
        "sim_player_orientation",
        "election_opponents",
        "sim_campaign_popularity",
        "sim_election",
        "sim_mandate_score",
    ],
    // cohab.c
    &[
        "sim_cohabitation",
        "sim_law_sovereign",
        "sim_cohab_camp",
        "cohab_start",
        "cohab_end",
        "sim_cohab_next_law",
        "cohab_government_quarter",
    ],
    // actions.c
    &[
        "sim_referendum_check",
        "sim_referendum_preview",
        "sim_referendum",
        "sim_reshuffle_check",
        "sim_reshuffle",
    ],
    // events.c and events_data.c
    &[
        "event_defs",
        "event_get",
        "events_done_get",
        "events_done_set",
        "events_var_value",
        "events_cond_ok",
        "events_eligible",
        "events_chance_pct",
        "events_draw",
        "events_choose",
    ],
    // laws.c
    &[
        "law_defs",
        "law_get",
        "law_cost",
        "law_delay_turns",
        "law_is_adopted",
        "law_pending_turns",
        "law_can_propose",
        "law_process_pending",
    ],
    // budget.c
    &[
        "sim_budget_current_plan",
        "sim_plan_deficit",
        "sim_plan_growth",
        "sim_plan_tension",
        "sim_plan_opinion",
        "sim_budget_due",
        "sim_budget_preset_plan",
        "sim_budget_plan_preset",
        "sim_budget_plan_clamp",
        "sim_plan_orientation",
        "sim_budget_line_opinion",
        "sim_plan_pillar",
        "sim_plan_insincere_malus",
        "sim_budget_plan_preview",
        "sim_budget_senate_amend_line",
        "sim_budget_plan_vote",
        "sim_budget_plan_force",
        "sim_budget_amended_line",
        "sim_budget_definitive_reading",
        "sim_budget_reconduct_plan",
        "sim_cohab_plan",
        "sim_cohab_set_defense",
        "budget_quarter_update",
        "budget_set_current",
        "budget_year_close",
    ],
    // institutions.c
    &[
        "sim_in_bloc",
        "sim_bloc_seats",
        "sim_has_majority",
        "sim_impeach_votes",
        "sim_legislatives",
        "sim_can_dissolve",
        "sim_dissolve",
        "sim_opposition_seats",
        "sim_censure_threat",
        "sim_censure_votes",
        "sim_impeach_pending",
        "sim_defense_available",
        "sim_defend",
        "inst_end_turn_quarter",
    ],
    // opinion.c
    &["sim_opinion_target", "sim_opinion_update"],
    // economy.c
    &["sim_economy_update"],
    // parliament.c
    &[
        "group_orientation",
        "group_seats_start",
        "parl_affinity",
        "parl_group_score",
        "parl_threshold",
        "parl_vote",
        "parl_after_vote",
        "parl_end_turn",
        "parl_support_seats",
    ],
    // senate.c
    &[
        "sim_senate_init",
        "sim_senate_bloc_seats",
        "sim_senate_has_majority",
        "sim_senate_support_seats",
        "sim_impeach_senate_votes",
        "sim_impeach_would_pass",
        "sim_senate_renewal_due",
        "sim_senate_renewal_in",
        "sim_senate_renew",
    ],
];

const PREFIX: &str = "ref_";

/// The `static inline` functions of `sim_state.h` have no symbol: wrappers give them one. The sizes let the
/// tests check that the host C layout is the one of the Rust structures.
const SHIM: &str = r#"#include "sim/sim_state.h"
#include "sim/regions.h"
#include "sim/parliament.h"
#include "sim/events.h"
#include "sim/laws.h"
#include "sim/actions.h"
#include "sim/institutions.h"
#include "sim/election.h"
#include "sim/sim.h"
u32 ref_sizeof_sim_setup(void) { return (u32)sizeof(SimSetup); }
u32 ref_sizeof_turn_report(void) { return (u32)sizeof(TurnReport); }
u32 ref_sizeof_election_result(void) { return (u32)sizeof(ElectionResult); }
void ref_sim_gauge_add(u8 *g, s16 d) { sim_gauge_add(g, d); }
#include "sim/budget.h"
u32 ref_sizeof_budget_plan(void) { return (u32)sizeof(BudgetPlan); }
u32 ref_sizeof_legislative_result(void) { return (u32)sizeof(LegislativeResult); }
u32 ref_sizeof_ref_result(void) { return (u32)sizeof(RefResult); }
u32 ref_sizeof_event_def(void) { return (u32)sizeof(EventDef); }
u32 ref_evt_count(void) { return (u32)EVT_COUNT; }
u32 ref_sizeof_law_def(void) { return (u32)sizeof(LawDef); }
u32 ref_loi_count(void) { return (u32)LOI_COUNT; }
void ref_law_mask_set(LawMask *m, u8 id) { law_mask_set(m, id); }
u32 ref_sizeof_vote_result(void) { return (u32)sizeof(VoteResult); }
s16 ref_sim_clamp(s32 v, s16 lo, s16 hi) { return sim_clamp(v, lo, hi); }
s16 ref_sim_abs16(s16 v) { return sim_abs16(v); }
u8 ref_law_mask_get(const LawMask *m, u8 id) { return law_mask_get(m, id); }
u32 ref_sizeof_country(void) { return (u32)sizeof(Country); }
u32 ref_sizeof_region_profile(void) { return (u32)sizeof(RegionProfile); }
u32 ref_sizeof_effect(void) { return (u32)sizeof(Effect); }
"#;

fn c_files(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let mut files: Vec<PathBuf> = entries
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "c"))
        .collect();
    files.sort();
    files
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rerun-if-env-changed=MP_REF_DIR");
    println!("cargo:rerun-if-changed=build.rs");
    // A relative MP_REF_DIR is relative to the repository root; an absolute one replaces it.
    let ref_dir = match std::env::var("MP_REF_DIR") {
        Ok(d) => manifest.join("../..").join(d),
        Err(_) => manifest.join("../../out/ref"),
    };
    let src = ref_dir.join("src");
    if !src.join("sim").is_dir() {
        panic!(
            "reference C tree not found at {}: run `make ref` first (it extracts tag v4.1 of mega-president \
             into out/ref); lancer make ref",
            ref_dir.display()
        );
    }
    let shim = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("shim.c");
    std::fs::write(&shim, SHIM).unwrap();

    let mut build = cc::Build::new();
    build
        .include(&src)
        .std("c99")
        .opt_level(1)
        .warnings(true)
        .extra_warnings(true)
        .flag_if_supported("-Wno-unused-parameter");
    for s in RENAMED.iter().copied().flatten() {
        build.define(s, format!("{PREFIX}{s}").as_str());
    }
    for dir in ["sim", "content"] {
        println!("cargo:rerun-if-changed={}", src.join(dir).display());
        for f in c_files(&src.join(dir)) {
            build.file(f);
        }
    }
    build.file(shim);
    build.compile("mp_reference_c");
}
