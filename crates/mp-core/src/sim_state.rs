//! Translation of `src/sim/sim_state.h` and of the identifiers of `sim/ids_v1.h`:
//! shared structures (layout checked against GCC m68k, ADR 0003), enumerations and bounds.

use crate::rng::Rng;

/// Law mask: 64 bits as two `u32` (avoids `u64` on the 68000).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LawMask {
    pub w: [u32; 2],
}

/// `law_mask_get` (static inline in `sim/sim_state.h`): bit `id` of the mask, 0 if `id >= 64`.
pub fn law_mask_get(m: &LawMask, id: u8) -> u8 {
    if id < 64 {
        ((m.w[(id >> 5) as usize] >> (id & 31)) & 1) as u8
    } else {
        0
    }
}

/// `law_mask_set` (static inline in `sim/sim_state.h`): no effect if `id >= 64`.
#[inline(always)]
pub fn law_mask_set(m: &mut LawMask, id: u8) {
    if id < 64 {
        m.w[(id >> 5) as usize] |= 1u32 << (id & 31);
    }
}

/// An effect (key, value) in the readable units of contract section 3.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Effect {
    /// `EFF_*` key (`sim/effects.h`).
    pub key: u8,
    pub value: i8,
}

/// An adopted law waiting for its effect.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PendingLaw {
    pub law: u8,
    pub turns_left: u8,
}

// Electorates (ELEC_*). ELEC_AISEES is an alias of ELEC_CADRES (index 2).
pub const ELEC_POPULAIRES: u8 = 0;
pub const ELEC_MOYENNES: u8 = 1;
pub const ELEC_CADRES: u8 = 2;
pub const ELEC_RETRAITES: u8 = 3;
pub const ELEC_JEUNES: u8 = 4;
pub const ELEC_COUNT: u8 = 5;

// Pillars (PIL_*). PIL_TOTAL counts the international pillar too.
pub const PIL_SOCIAL: u8 = 0;
pub const PIL_ECONOMIE: u8 = 1;
pub const PIL_TECHNOLOGIE: u8 = 2;
pub const PIL_ECOLOGIE: u8 = 3;
pub const PIL_SECURITE: u8 = 4;
pub const PIL_COUNT: u8 = 5;
pub const PIL_INTERNATIONAL: u8 = PIL_COUNT;
pub const PIL_TOTAL: u8 = 6;

// Gauges (JAUGE_*).
pub const JAUGE_TENSION: u8 = 0;
pub const JAUGE_SCANDALE: u8 = 1;
pub const JAUGE_DEFIANCE: u8 = 2;
pub const JAUGE_COUNT: u8 = 3;

// Parliamentary groups (GRP_*).
pub const GRP_G1: u8 = 0;
pub const GRP_G2: u8 = 1;
pub const GRP_G3: u8 = 2;
pub const GRP_G4: u8 = 3;
pub const GRP_G5: u8 = 4;
pub const GRP_COUNT: u8 = 5;

// Player orientation (ORIENT_*).
pub const ORIENT_GAUCHE: u8 = 0;
pub const ORIENT_CENTRE: u8 = 1;
pub const ORIENT_DROITE: u8 = 2;
pub const ORIENT_COUNT: u8 = 3;

// Prime ministers (PM_*, `sim/ids_v1.h`; PM_NONE and PM_OPPOSITION, `sim/sim_state.h`).
pub const PM_TECHNOCRATE: u8 = 0;
pub const PM_RASSEMBLEUR: u8 = 1;
pub const PM_REFORMATEUR: u8 = 2;
pub const PM_COUNT: u8 = 3;
pub const PM_NONE: u8 = PM_COUNT;
pub const PM_OPPOSITION: u8 = PM_COUNT + 1;

// Difficulties (DIFF_*, `sim/ids_v1.h`).
pub const DIFF_FACILE: u8 = 0;
pub const DIFF_NORMAL: u8 = 1;
pub const DIFF_DIFFICILE: u8 = 2;
pub const DIFF_COUNT: u8 = 3;

// Campaign themes (THEME_*, `sim/ids_v1.h`; THEME_NONE, `sim/sim_state.h`).
pub const THEME_EMPLOI: u8 = 0;
pub const THEME_SECURITE: u8 = 1;
pub const THEME_POUVOIR_ACHAT: u8 = 2;
pub const THEME_ECOLOGIE: u8 = 3;
pub const THEME_SANTE_RETRAITES: u8 = 4;
pub const THEME_COUNT: u8 = 5;
pub const THEME_NONE: u8 = THEME_COUNT;

// Game status (STATUS_*).
pub const STATUS_PLAYING: u8 = 0;
pub const STATUS_DESTITUE: u8 = 1;
pub const STATUS_COUNT: u8 = 2;

// Impeachment procedure (IMPEACH_*).
pub const IMPEACH_NONE: u8 = 0;
pub const IMPEACH_DEFENSE: u8 = 1;

// Defences during the procedure (DEFENSE_*, bits of `Country::impeach_def`).
pub const DEFENSE_TV: u8 = 0;
pub const DEFENSE_SACRIFICE: u8 = 1;
pub const DEFENSE_NEGOCIER: u8 = 2;
pub const DEFENSE_COUNT: u8 = 3;

// Seats of the Assemblée nationale and of the Sénat.
pub const SEATS_TOTAL: u16 = 577;
pub const SEATS_MAJORITY: u16 = 289;
pub const SENATE_SEATS: u16 = 348;

// Bounds, in internal units.
pub const OPINION_MIN: i16 = 0;
pub const OPINION_MAX: i16 = 1000;
pub const GROWTH_MIN: i16 = -800;
pub const GROWTH_MAX: i16 = 800;
pub const UNEMP_MIN: i16 = 200;
pub const UNEMP_MAX: i16 = 2500;
pub const DEBT_MIN: i16 = 0;
pub const DEBT_MAX: i16 = 3000;
pub const PILLAR_MIN: i16 = 0;
pub const PILLAR_MAX: i16 = 1000;
pub const GAUGE_MAX: i16 = 100;
pub const RELATION_MAX: i16 = 100;
pub const CP_MAX: i16 = 15;

pub const REG_COUNT: usize = 13;
pub const SIM_MAX_PENDING: usize = 8;
// Budget presets (BUDGET_*, `sim/ids_v1.h`); BUDGET_PERSO: custom plan (`Country::budget`).
pub const BUDGET_RIGUEUR: u8 = 0;
pub const BUDGET_EQUILIBRE: u8 = 1;
pub const BUDGET_RELANCE: u8 = 2;
pub const BUDGET_COUNT: u8 = 3;
pub const BUDGET_PERSO: u8 = BUDGET_COUNT;

// Budget lines (`sim/ids_v1.h`): 4 spendings, then 2 taxes; levels -2..+2.
pub const BUD_SOCIAL: usize = 0;
pub const BUD_EDUCATION: usize = 1;
pub const BUD_SECURITE: usize = 2;
pub const BUD_TRANSITION: usize = 3;
pub const BUD_IMPOT_MENAGES: usize = 4;
pub const BUD_IMPOT_ENTREPRISES: usize = 5;
pub const BUD_LINES: usize = 6;
pub const BUD_LVL_MIN: i8 = -2;
pub const BUD_LVL_MAX: i8 = 2;

/// Country state (`Country` in `sim/sim_state.h`), 188 bytes on the 68000.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Country {
    pub opinion: [i16; ELEC_COUNT as usize],
    pub growth: i16,
    pub unemployment: i16,
    pub debt: i16,
    pub pillars: [i16; PIL_TOTAL as usize],
    pub pillars_start: [i16; PIL_TOTAL as usize],
    pub unemployment_start: i16,
    pub debt_start: i16,
    pub debt_acc: i16,
    pub grace: i16,
    pub acc_growth: i16,
    pub acc_unemp: i16,
    pub acc_tension: i16,
    pub acc_opinion: [i16; ELEC_COUNT as usize],
    pub gauges: [u8; JAUGE_COUNT as usize],
    pub cp: u8,
    pub turn: u8,
    pub turns_per_year: u8,
    pub orientation: u8,
    pub player_group: u8,
    pub relation: [u8; GRP_COUNT as usize],
    pub relation_base: [u8; GRP_COUNT as usize],
    pub seats: [u16; GRP_COUNT as usize],
    pub laws_adopted: LawMask,
    pub events_done: u32,
    pub last_event: u8,
    pub n_pending: u8,
    pub pending: [PendingLaw; SIM_MAX_PENDING],
    // V1
    pub pm: u8,
    pub difficulty: u8,
    pub mandate: u8,
    pub theme: u8,
    pub budget: u8,
    pub budget_done: u8,
    pub art49_year: u8,
    pub tv_turn: u8,
    pub tv_fatigue: u8,
    pub dissolve_turn: u8,
    pub impeach: u8,
    pub impeach_def: u8,
    pub impeach_cool: u8,
    pub status: u8,
    pub censures: u8,
    pub score_first: u16,
    // V2
    pub events_done_hi: u32,
    pub senate: [u16; GRP_COUNT as usize],
    pub cohab: u8,
    pub cohab_group: u8,
    pub pm_prev: u8,
    pub referendum_done: u8,
    pub reshuffle_year: u8,
    pub grace_pm: u8,
    pub gov_laws: u8,
    pub cohabitations: u8,
    pub region_gap: [i8; REG_COUNT],
    // V4: detailed budget
    pub budget_lvl: [i8; BUD_LINES],
    pub bud_amend_line: u8,
    pub bud_amend_from: i8,
    pub cohab_def_adj: i8,
    pub rng: Rng,
}

// The 68000 multiplies 16 x 16 bits only (MULS); anything wider is a slow call to `__mulsi3`. LLVM uses
// MULS when both factors are visibly `i16`, which a `u8` read from a table is not: hence tables of `i16` in the hot
// loops, and constants subtracted after the product rather than before.
/// `a * b`, exact.
#[inline(always)]
pub fn mul16(a: i16, b: i16) -> i32 {
    a as i32 * b as i32
}

/// `table` with elements that [`mul16`] can multiply.
pub const fn widen<const N: usize>(table: [u8; N]) -> [i16; N] {
    let mut wide = [0; N];
    let mut i = 0;
    while i < N {
        wide[i] = table[i] as i16;
        i += 1;
    }
    wide
}

/// `sim_clamp`: clamp computed in `i32`, truncated to `i16` on return.
#[inline]
pub fn sim_clamp(v: i32, lo: i16, hi: i16) -> i16 {
    if v < lo as i32 {
        lo
    } else if v > hi as i32 {
        hi
    } else {
        v as i16
    }
}

/// `sim_gauge_add` (sim_state.h:180-183): adds points to a 0..100 gauge.
#[inline(always)]
pub fn sim_gauge_add(gauge: &mut u8, d: i16) {
    *gauge = sim_clamp(*gauge as i32 + d as i32, 0, GAUGE_MAX) as u8;
}

/// `sim_abs16`: like the C, `i16::MIN` stays `i16::MIN`.
#[inline]
pub fn sim_abs16(v: i16) -> i16 {
    v.wrapping_abs()
}
