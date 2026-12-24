//! Translation of `src/sim/sim.c` / `sim.h` (reference tag v4.1): new game, laws, television,
//! prime minister, end of turn, second mandate and scores.

use crate::budget::{budget_quarter_update, budget_year_close};
use crate::cohab::cohab_government_quarter;
use crate::economy::sim_economy_update;
use crate::effects::*;
use crate::election::sim_mandate_score;
// Defined with the rest of election.c (election.c:25-28).
pub use crate::election::sim_player_orientation;
use crate::institutions::{
    CENSURE_NONE, IMP_EV_NONE, LegislativeResult, inst_end_turn_quarter, sim_legislatives,
};
use crate::laws::*;
use crate::opinion::sim_opinion_update;
use crate::parliament::{
    VoteResult, parl_after_vote, parl_end_turn, parl_support_seats, parl_vote,
};
use crate::regions::{sim_region_init, sim_region_update};
use crate::senate::{sim_senate_init, sim_senate_renew, sim_senate_renewal_due};
use crate::sim_state::*;

/// Turns per year unless the setup asks for 12 (sim.h:19).
pub const SIM_TURNS_PER_YEAR_V0: u8 = 4;
pub const SIM_MANDATE_YEARS: u8 = 5;

/// Political capital of the forced adoption, on top of the cost of the law (sim.h:63).
pub const ART49_CP: u8 = 4;
/// Political capital of a television appearance (sim.h:70).
pub const TV_CP: u8 = 2;

// Results of `sim_tv` (sim.h:71).
pub const TV_SUCCES: u8 = 0;
pub const TV_FLOP: u8 = 1;
pub const TV_ERR_CP: u8 = 2;
pub const TV_ERR_USED: u8 = 3;

/// Bonus on the opinion targets at the start of each mandate, in tenths of % (sim.c:47-48).
const GRACE_START: i16 = 120;
const GRACE_START2: i16 = 40;
/// Quarterly erosion of the reshuffle bonus (sim.c:49).
const GRACE_PM_DECAY: u8 = 6;
/// Relations gained on appointing the unifying PM (sim.c:50).
const RASSEMBLEUR_INIT: i32 = 5;

// Forced adoption (sim.c:239-240).
const ART49_DEFIANCE: i8 = 15;
const ART49_REL: i32 = 3;

// Television (sim.c:276-280): % chance of a flop, then opinion points.
const TV_FLOP_BASE: i32 = 15;
const TV_FLOP_STEP: i32 = 20;
const TV_FLOP_MAX: u16 = 90;
const TV_GAIN: i8 = 3;
const TV_LOSS: i8 = 2;

/// Political capital earned every quarter (sim.c:323).
const CP_BASE: u8 = 1;

// Gauges, per quarter (sim.c:343-348).
const SCANDAL_DECAY: u8 = 1;
const DEFIANCE_REF: i32 = 10;
const DEFIANCE_DECAY: i32 = 2;
const AFFAIR_PCT: u16 = 4;
const AFFAIR_MIN: i16 = 6;
const AFFAIR_MAX: i16 = 16;

/// Settings of a new game (`SimSetup`, sim.h:23-29), 8 bytes on the 68000, without padding.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SimSetup {
    pub orientation: u8,
    /// `PM_NONE`: no profile.
    pub pm: u8,
    pub difficulty: u8,
    /// 4 or 12.
    pub turns_per_year: u8,
    pub seed: u32,
}

/// Report of an end of turn (`TurnReport`, sim.h:96-118), 42 bytes on the 68000.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TurnReport {
    pub n_matured: u8,
    /// Laws that took effect; only the first `n_matured` entries are written.
    pub matured: [u8; SIM_MAX_PENDING],
    pub cp_gain: u8,
    pub popularity_before: i16,
    pub popularity_after: i16,
    /// `CENSURE_*`.
    pub censure: u8,
    pub censure_votes: u16,
    /// Prime minister appointed after a censure, `PM_NONE` otherwise.
    pub new_pm: u8,
    /// `IMP_EV_*`.
    pub impeach: u8,
    pub impeach_votes: u16,
    /// 1 if the year closes without an adopted budget.
    pub budget_reconduit: u8,
    /// 1 if an affair broke out.
    pub affair: u8,
    // V2
    pub impeach_senate_votes: u16,
    /// Law adopted by the government of a cohabitation + 1, 0 if none.
    pub gov_law: u8,
    /// 1 if the opposition prime minister imposed the budget.
    pub budget_gov: u8,
    /// 1 if half of the Senate was renewed.
    pub senate_renewed: u8,
    /// Seats before the renewal; only written if `senate_renewed`.
    pub senate_before: [u16; GRP_COUNT as usize],
    // V4
    /// End of year: budget line amended by the Senate and not restored + 1, 0 if none.
    pub senate_amend: u8,
}

/// Starting opinion by orientation (sim.c:5-9).
static OPINION_START: [[i16; ELEC_COUNT as usize]; ORIENT_COUNT as usize] = [
    [580, 530, 400, 480, 600],
    [460, 540, 540, 560, 440],
    [440, 550, 620, 600, 380],
];

/// Starting relation by distance to the player's group (sim.c:12).
static RELATION_BY_DISTANCE: [u8; 4] = [80, 55, 30, 15];

/// Starting seats by difficulty and orientation (sim.c:16-32).
static SEATS_START: [[[u16; GRP_COUNT as usize]; ORIENT_COUNT as usize]; DIFF_COUNT as usize] = [
    [
        [85, 175, 150, 100, 67],
        [65, 150, 195, 110, 57],
        [60, 125, 150, 155, 87],
    ],
    [[75, 140, 160, 120, 82]; ORIENT_COUNT as usize],
    [
        [70, 115, 95, 170, 127],
        [115, 110, 105, 70, 177],
        [120, 170, 90, 105, 92],
    ],
];

/// Starting economy and gauges of a difficulty (sim.c:35-39).
struct DiffParams {
    growth: i16,
    unemployment: i16,
    debt: i16,
    opinion: i16,
    relation: i8,
    cp: u8,
    tension: u8,
    defiance: u8,
}

/// `diff_params` (sim.c:41-45).
static DIFF_PARAMS: [DiffParams; DIFF_COUNT as usize] = [
    DiffParams {
        growth: 170,
        unemployment: 700,
        debt: 1000,
        opinion: 20,
        relation: 5,
        cp: 5,
        tension: 15,
        defiance: 5,
    },
    DiffParams {
        growth: 120,
        unemployment: 750,
        debt: 1100,
        opinion: 0,
        relation: 0,
        cp: 4,
        tension: 20,
        defiance: 10,
    },
    DiffParams {
        growth: 40,
        unemployment: 870,
        debt: 1200,
        opinion: -20,
        relation: -5,
        cp: 3,
        tension: 32,
        defiance: 20,
    },
];

/// New game: resets every field, then `sim_init_zeroed` (sim.c:52-106). The C also zeroes the
/// padding of `Country` (sim.c:58), out of reach here: the export calls
/// `sim_init_zeroed` instead.
#[inline(always)]
pub fn sim_init_ex(c: &mut Country, s: &SimSetup) {
    *c = Country::default();
    sim_init_zeroed(c, s);
}

/// `sim_init_ex` after its zeroing loop (sim.c:60-105): every field of `c` must be 0. Only
/// writes fields, so a caller that zeroed the bytes of `c` keeps a zero padding, like the C.
/// An unknown setting falls back to the default one. 13 draws, in the order of the C.
#[inline(always)]
pub fn sim_init_zeroed(c: &mut Country, s: &SimSetup) {
    let orientation = if s.orientation < ORIENT_COUNT {
        s.orientation
    } else {
        ORIENT_CENTRE
    };
    let diff = if s.difficulty < DIFF_COUNT {
        s.difficulty
    } else {
        DIFF_NORMAL
    };
    let dp = &DIFF_PARAMS[diff as usize];

    c.rng.seed(s.seed);
    c.orientation = orientation;
    c.difficulty = diff;
    c.turns_per_year = if s.turns_per_year == 12 {
        12
    } else {
        SIM_TURNS_PER_YEAR_V0
    };
    c.player_group = GRP_G2 + orientation;
    c.pm = PM_NONE;
    c.theme = THEME_NONE;
    c.budget = BUDGET_EQUILIBRE;
    c.status = STATUS_PLAYING;

    for (e, start) in OPINION_START[orientation as usize].iter().enumerate() {
        c.opinion[e] = start + dp.opinion + c.rng.range(-15, 15);
    }

    c.growth = dp.growth + c.rng.range(-20, 20);
    c.unemployment = dp.unemployment + c.rng.range(-30, 30);
    c.debt = dp.debt;
    for i in 0..PIL_TOTAL as usize {
        c.pillars[i] = 500 + c.rng.range(-20, 20);
    }

    c.pillars_start = c.pillars;
    c.unemployment_start = c.unemployment;
    c.debt_start = c.debt;

    c.gauges[JAUGE_TENSION as usize] = dp.tension;
    c.gauges[JAUGE_SCANDALE as usize] = 0;
    c.gauges[JAUGE_DEFIANCE as usize] = dp.defiance;
    c.cp = dp.cp;
    c.grace = GRACE_START;

    let seats = &SEATS_START[diff as usize][orientation as usize];
    for i in 0..GRP_COUNT as usize {
        // At most 3: the player's group is G2, G3 or G4.
        let dist = sim_abs16(i as i16 - c.player_group as i16);
        let base = RELATION_BY_DISTANCE[dist as usize] as i32 + dp.relation as i32;
        c.relation_base[i] = sim_clamp(base, 0, RELATION_MAX) as u8;
        c.relation[i] = c.relation_base[i];
        c.seats[i] = seats[i];
    }
    sim_senate_init(c);
    c.pm_prev = PM_NONE;
    if s.pm < PM_COUNT {
        sim_change_pm(c, s.pm);
    }
    sim_region_init(c);
}

/// `elec_weight` (sim.c:109): shares of the votes cast, in % (sum = 100).
pub static ELEC_WEIGHT: [u8; ELEC_COUNT as usize] = [26, 22, 12, 28, 12];
/// For `mul16`.
static ELEC_WEIGHT16: [i16; ELEC_COUNT as usize] = widen(ELEC_WEIGHT);

// `inline(always)` below: these functions end up in tail position in their callers (e.g.
// `sim_region_popularity`), and LLVM emits a tail call as BRA.L (68020+), see regions.rs.
/// National popularity in tenths of %: opinions weighted by `ELEC_WEIGHT` (sim.c:111-117).
#[inline(always)]
pub fn sim_popularity(c: &Country) -> i16 {
    let mut p: i32 = 0;
    for e in 0..ELEC_COUNT as usize {
        p += mul16(ELEC_WEIGHT16[e], c.opinion[e]);
    }
    ((p + 50) / 100) as i16
}

/// Opinion of the core electorate of the player's orientation (sim.c:121-130). An unknown
/// orientation counts as `ORIENT_CENTRE`.
pub fn sim_core_opinion(c: &Country) -> i16 {
    let (a, b) = match c.orientation {
        ORIENT_GAUCHE => (ELEC_POPULAIRES, ELEC_JEUNES),
        ORIENT_DROITE => (ELEC_CADRES, ELEC_RETRAITES),
        _ => (ELEC_MOYENNES, ELEC_RETRAITES),
    };
    ((c.opinion[a as usize] as i32 + c.opinion[b as usize] as i32) / 2) as i16
}

/// Number of turns of the mandate, truncated to `u8` (sim.c:132-135).
#[inline(always)]
pub fn sim_mandate_turns(c: &Country) -> u8 {
    (c.turns_per_year as i32 * SIM_MANDATE_YEARS as i32) as u8
}

/// 1 once the last turn of the mandate is played (sim.c:137-140).
#[inline(always)]
pub fn sim_mandate_over(c: &Country) -> u8 {
    (c.turn >= sim_mandate_turns(c)) as u8
}

/// 1 if a presidential election is due: end of the first mandate (sim.c:142-145).
#[inline(always)]
pub fn sim_election_due(c: &Country) -> u8 {
    (c.status == STATUS_PLAYING && c.mandate == 0 && sim_mandate_over(c) != 0) as u8
}

/// 1 if the game is over: impeachment, or end of the second mandate (sim.c:147-151).
#[inline(always)]
pub fn sim_game_over(c: &Country) -> u8 {
    (c.status != STATUS_PLAYING || (c.mandate > 0 && sim_mandate_over(c) != 0)) as u8
}

#[inline(always)]
fn sim_quarter_tick_at(c: &Country, turn: u8) -> u8 {
    if c.turns_per_year <= 4 {
        return 1;
    }
    (turn % 3 == 0) as u8
}

/// 1 if the current turn ends a quarter; always true at 4 turns per year (sim.c:159-162).
#[inline(always)]
pub fn sim_quarter_tick(c: &Country) -> u8 {
    sim_quarter_tick_at(c, c.turn)
}

/// Year of the mandate, from 0 (sim.c:164-167). Like the C, `turns_per_year == 0` is a
/// division by zero (trap on the 68000, panic here).
#[inline(always)]
pub fn sim_year(c: &Country) -> u8 {
    c.turn / c.turns_per_year
}

/// Quarter of the year, from 0, of the turn to play (sim.c:169-172). `turns_per_year == 0` is a
/// division by zero, as in C.
#[inline(always)]
pub fn sim_quarter(c: &Country) -> u8 {
    ((c.turn % c.turns_per_year) as i32 * 4 / c.turns_per_year as i32) as u8
}

/// Returns `(acc + annual) / tpy` and keeps the remainder in `acc` (sim.c:174-180).
/// `tpy == 0` is a division by zero, as in C.
pub fn sim_step(annual: i32, acc: &mut i16, tpy: i16) -> i16 {
    let a = *acc as i32 + annual;
    let d = a / tpy as i32;
    *acc = (a - d * tpy as i32) as i16;
    d as i16
}

/// Mean progress of the pillars since the start (sim.c:182-188). Each difference and the running
/// sum are truncated to 16 bits.
#[inline(always)]
pub fn sim_pillar_progress(c: &Country) -> i16 {
    let mut sum: i16 = 0;
    for (p, start) in c.pillars.iter().zip(&c.pillars_start) {
        sum = sum.wrapping_add(p.wrapping_sub(*start));
    }
    (sum as i32 / PIL_TOTAL as i32) as i16
}

/// Effective cost of a law, 0 if `law_id` is invalid (sim.c:190-194).
#[inline(always)]
pub fn sim_law_cost(c: &Country, law_id: u8) -> u8 {
    law_get(law_id).map_or(0, |law| law_cost(c, law))
}

/// Adopts a law: mask, immediate effects, pending queue (sim.c:196-215). The president gets
/// half of the opinion effects of a government law (`gov != 0`), rounded towards zero. As in C,
/// `law_id` must be valid and the queue not full (a panic here, undefined in C).
#[inline(always)]
pub fn sim_law_adopt(c: &mut Country, law_id: u8, gov: u8) {
    let law = &LAW_DEFS[law_id as usize];
    law_mask_set(&mut c.laws_adopted, law_id);
    let immediate = &law.immediate[..law.n_immediate as usize];
    if gov != 0 {
        for e in immediate {
            let mut v = e.value;
            if e.key == EFF_POP_TOUS || sim_effect_elec(e.key) < ELEC_COUNT {
                v = (v as i32 / 2) as i8;
            }
            sim_apply_effect(c, e.key, v);
        }
    } else {
        sim_apply_effects(c, immediate);
    }
    let turns_left = law_delay_turns(c, law);
    c.pending[c.n_pending as usize] = PendingLaw {
        law: law_id,
        turns_left,
    };
    c.n_pending += 1;
}

/// Proposes a law: `LAW_OK` if the vote took place, adopted or not (sim.c:217-236). `out` is
/// untouched if the law is refused.
#[inline(always)]
pub fn sim_propose_law(c: &mut Country, law_id: u8, out: &mut VoteResult) -> u8 {
    let err = law_can_propose(c, law_id);
    if err != LAW_OK {
        return err;
    }
    let law = &LAW_DEFS[law_id as usize];

    c.cp -= law_cost(c, law);
    parl_vote(c, law.orientation, out);
    parl_after_vote(c, law.orientation, out.adopted, &out.pour);

    if out.adopted != 0 {
        sim_law_adopt(c, law_id, 0);
    } else {
        sim_apply_effect(c, EFF_DEFIANCE, 5);
        sim_apply_effect(c, EFF_POP_TOUS, -1);
    }
    LAW_OK
}

/// `LAW_OK`, or the reason why the law cannot be forced through (sim.c:242-250). "Already used
/// this year" comes before the lack of political capital, but after every other refusal.
#[inline(always)]
pub fn sim_can_force_law(c: &Country, law_id: u8) -> u8 {
    let err = law_can_propose(c, law_id);
    if err != LAW_OK && err != LAW_ERR_CP {
        return err;
    }
    if c.art49_year as i32 == sim_year(c) as i32 + 1 {
        return LAW_ERR_493;
    }
    if (c.cp as i32) < law_cost(c, &LAW_DEFS[law_id as usize]) as i32 + ART49_CP as i32 {
        return LAW_ERR_CP;
    }
    LAW_OK
}

/// Adopts a law without a vote (sim.c:252-273).
#[inline(always)]
pub fn sim_force_law(c: &mut Country, law_id: u8) -> u8 {
    let err = sim_can_force_law(c, law_id);
    if err != LAW_OK {
        return err;
    }
    let law = &LAW_DEFS[law_id as usize];
    c.cp -= law_cost(c, law) + ART49_CP;
    c.art49_year = sim_year(c).wrapping_add(1);
    // Relations move as for an adoption, then the other groups resent the procedure.
    parl_after_vote(c, law.orientation, 1, &[0; GRP_COUNT as usize]);
    for g in 0..GRP_COUNT {
        if g != c.player_group {
            let r = &mut c.relation[g as usize];
            *r = sim_clamp(*r as i32 - ART49_REL, 0, RELATION_MAX) as u8;
        }
    }
    sim_law_adopt(c, law_id, 0);
    sim_apply_effect(c, EFF_DEFIANCE, ART49_DEFIANCE);
    sim_apply_effect(c, EFF_POP_TOUS, -1);
    LAW_OK
}

/// % chance that the next television appearance flops (sim.c:282-286).
#[inline(always)]
pub fn sim_tv_flop_chance(c: &Country) -> u8 {
    let p = (TV_FLOP_BASE + TV_FLOP_STEP * c.tv_fatigue as i32) as u16;
    p.min(TV_FLOP_MAX) as u8
}

/// 1 if already on television this turn. Compared as `int`: never true at turn 255, where
/// `tv_turn` wraps to 0 (sim.c:290, 296 and 299).
#[inline(always)]
fn tv_used(c: &Country) -> bool {
    c.tv_turn as i32 == c.turn as i32 + 1
}

/// 1 if a television appearance is possible this turn (sim.c:288-291).
#[inline(always)]
pub fn sim_tv_available(c: &Country) -> u8 {
    (c.status == STATUS_PLAYING && c.cp >= TV_CP && !tv_used(c)) as u8
}

/// Television appearance: one draw unless refused (sim.c:293-308). A removed president gets
/// `TV_ERR_CP`, unless already on television this turn (`TV_ERR_USED`).
#[inline(always)]
pub fn sim_tv(c: &mut Country) -> u8 {
    if tv_used(c) {
        return TV_ERR_USED;
    }
    if c.cp < TV_CP || c.status != STATUS_PLAYING {
        return TV_ERR_CP;
    }
    c.cp -= TV_CP;
    c.tv_turn = c.turn.wrapping_add(1);
    let flop = c.rng.below(100) < sim_tv_flop_chance(c) as u16;
    if c.tv_fatigue < 10 {
        c.tv_fatigue += 1;
    }
    if flop {
        sim_apply_effect(c, EFF_POP_TOUS, -TV_LOSS);
        return TV_FLOP;
    }
    sim_apply_effect(c, EFF_POP_TOUS, TV_GAIN);
    TV_SUCCES
}

/// Appoints a prime minister: 0 if `pm` is unknown or already in office, or during a
/// cohabitation (sim.c:311-320).
#[inline(always)]
pub fn sim_change_pm(c: &mut Country, pm: u8) -> u8 {
    if pm >= PM_COUNT || pm == c.pm || c.cohab != 0 {
        return 0;
    }
    c.pm = pm;
    if pm == PM_RASSEMBLEUR {
        for r in c.relation.iter_mut() {
            *r = sim_clamp(*r as i32 + RASSEMBLEUR_INIT, 0, RELATION_MAX) as u8;
        }
    }
    1
}

/// Political capital earned at the end of a quarter, 1 to 3 (sim.c:325-332).
#[inline(always)]
pub fn sim_cp_gain(c: &Country) -> u8 {
    let mut g = CP_BASE;
    if sim_popularity(c) >= 500 {
        g += 1;
    }
    if parl_support_seats(c) >= SEATS_MAJORITY {
        g += 1;
    }
    g
}

/// Turns before the next gain of political capital, 1 to 3 (sim.c:335-340).
#[inline(always)]
pub fn sim_cp_turns_to_next(c: &Country) -> u8 {
    let mut n = 1;
    while n < 3 && sim_quarter_tick_at(c, c.turn.wrapping_add(n)) == 0 {
        n += 1;
    }
    n
}

/// Quarterly drift of the gauges, 1 if an affair breaks out (sim.c:350-369). One draw, two with
/// an affair.
#[inline(always)]
fn gauges_quarter(c: &mut Country) -> u8 {
    let mut affair = 0;
    let s = c.gauges[JAUGE_SCANDALE as usize];
    let d = c.gauges[JAUGE_DEFIANCE as usize] as i32;
    let target = DEFIANCE_REF + s as i32 * 3 / 4;
    let d = if d > target + DEFIANCE_DECAY {
        d - DEFIANCE_DECAY
    } else if d + DEFIANCE_DECAY < target {
        d + DEFIANCE_DECAY
    } else {
        target
    };
    let s = s.saturating_sub(SCANDAL_DECAY);
    c.gauges[JAUGE_SCANDALE as usize] = s;
    c.gauges[JAUGE_DEFIANCE as usize] = d as u8;
    if c.rng.below(100) < AFFAIR_PCT + s as u16 / 6 {
        let points = c.rng.range(AFFAIR_MIN, AFFAIR_MAX);
        sim_gauge_add(&mut c.gauges[JAUGE_SCANDALE as usize], points);
        affair = 1;
    }
    c.tv_fatigue = c.tv_fatigue.saturating_sub(1);
    affair
}

/// End of turn (sim.c:371-441). After a removal the country is left unchanged; after the last
/// turn of a mandate the turn is still played. As in C, the report is complete except the end
/// of `matured` and, without a renewal, `senate_before`, which keep their value. A removal
/// during the turn only skips the renewal of the Senate.
///
/// `inline(always)`, like `sim_init_zeroed`: its only caller is the C-ABI wrapper, so the ROM
/// holds a single copy.
///
/// Like the C, `turns_per_year` must not be 0 (a panic here, undefined in C).
#[inline(always)]
pub fn sim_end_turn(c: &mut Country, report: Option<&mut TurnReport>) {
    let mut tmp = TurnReport::default();
    let r = report.unwrap_or(&mut tmp);

    r.popularity_before = sim_popularity(c);
    r.censure = CENSURE_NONE;
    r.censure_votes = 0;
    r.new_pm = PM_NONE;
    r.impeach = IMP_EV_NONE;
    r.impeach_votes = 0;
    r.budget_reconduit = 0;
    r.affair = 0;
    r.cp_gain = 0;
    r.n_matured = 0;
    r.impeach_senate_votes = 0;
    r.gov_law = 0;
    r.budget_gov = 0;
    r.senate_renewed = 0;
    r.senate_amend = 0;
    if c.status != STATUS_PLAYING {
        r.popularity_after = r.popularity_before;
        return;
    }

    // `int` sum: turn 255 gives 256, not 0 (sim.c:397).
    let year_end = (c.turn as i32 + 1) % c.turns_per_year as i32 == 0;
    c.turn = c.turn.wrapping_add(1);
    // Neither `turn` nor `turns_per_year` changes below.
    let quarter = sim_quarter_tick(c) != 0;

    // 1. Laws reaching maturity.
    r.n_matured = law_process_pending(c, &mut r.matured);
    // 2. Budget.
    if quarter {
        budget_quarter_update(c);
    }
    // 3. Economy.
    sim_economy_update(c);
    // 4. Opinion.
    sim_opinion_update(c);
    sim_region_update(c);
    // 5. Parliament, then the government of a cohabitation.
    parl_end_turn(c);
    if quarter {
        r.gov_law = cohab_government_quarter(c);
        c.grace_pm = c.grace_pm.saturating_sub(GRACE_PM_DECAY);
        // 6. Gauges.
        r.affair = gauges_quarter(c);
    }
    // 7. End of the budget year.
    if year_end {
        r.senate_amend = budget_year_close(c, &mut r.budget_reconduit, &mut r.budget_gov);
    }
    if quarter {
        // 8. Political capital. The gain wraps if `cp` was above `CP_MAX` (sim.c:429).
        let before = c.cp;
        let gain = sim_cp_gain(c);
        sim_apply_effect(c, EFF_CP, gain as i8);
        r.cp_gain = c.cp.wrapping_sub(before);
        // 9. Impeachment, censure.
        inst_end_turn_quarter(
            c,
            &mut r.censure,
            &mut r.censure_votes,
            &mut r.new_pm,
            &mut r.impeach,
            &mut r.impeach_votes,
            &mut r.impeach_senate_votes,
        );
    }
    // 10. Renewal of half of the Senate.
    if c.status == STATUS_PLAYING && sim_senate_renewal_due(c) != 0 {
        sim_senate_renew(c, Some(&mut r.senate_before));
        r.senate_renewed = 1;
    }
    r.popularity_after = sim_popularity(c);
}

/// Campaign theme, `THEME_NONE` if unknown (sim.c:445-448).
#[inline(always)]
pub fn sim_set_theme(c: &mut Country, theme: u8) {
    c.theme = if theme < THEME_COUNT {
        theme
    } else {
        THEME_NONE
    };
}

/// Sensitivity of each electorate to each theme, in quarters (sim.c:450-457).
static THEME_WEIGHT: [[u8; ELEC_COUNT as usize]; THEME_COUNT as usize] = [
    [4, 3, 1, 0, 4],
    [2, 3, 2, 4, 0],
    [4, 4, 0, 3, 2],
    [1, 3, 3, 0, 4],
    [2, 2, 0, 4, 0],
];

/// Bonus of a very sensitive electorate, in tenths of % (sim.c:459).
const THEME_BASE: i32 = 20;

/// Record of the president on a theme, in -20..30 (sim.c:461-483). `theme < THEME_COUNT`.
#[inline(always)]
fn theme_credibility(c: &Country, theme: u8) -> i16 {
    let pillar = |p: u8| (c.pillars[p as usize] as i32 - c.pillars_start[p as usize] as i32) / 3;
    let cr = match theme {
        THEME_EMPLOI => (c.unemployment_start as i32 - c.unemployment as i32) / 5,
        THEME_SECURITE => pillar(PIL_SECURITE),
        THEME_POUVOIR_ACHAT => {
            let cut = c.budget_lvl[BUD_SOCIAL] < 0 || c.budget_lvl[BUD_IMPOT_MENAGES] > 0;
            pillar(PIL_SOCIAL) + if cut { -10 } else { 0 }
        }
        THEME_SANTE_RETRAITES => pillar(PIL_SOCIAL),
        _ => pillar(PIL_ECOLOGIE),
    };
    sim_clamp(cr, -20, 30)
}

/// Bonus of a campaign theme with an electorate, in tenths of %; 0 for an unknown theme
/// (`THEME_NONE`) or electorate (sim.c:485-489).
#[inline(always)]
pub fn sim_theme_bonus(c: &Country, theme: u8, e: u8) -> i16 {
    if theme >= THEME_COUNT || e >= ELEC_COUNT {
        return 0;
    }
    let w = THEME_WEIGHT[theme as usize][e as usize] as i32;
    ((THEME_BASE + theme_credibility(c, theme) as i32) * w / 4) as i16
}

/// Starts the second mandate and holds its legislative elections (sim.c:491-518). Like the C,
/// `n_pending` is at most `SIM_MAX_PENDING` (a panic here beyond it).
#[inline(always)]
pub fn sim_start_second_mandate(c: &mut Country, out: Option<&mut LegislativeResult>) {
    c.score_first = sim_mandate_score(c, 1);
    c.mandate = 1;
    c.turn = 0;
    c.pillars_start = c.pillars;
    c.unemployment_start = c.unemployment;
    c.debt_start = c.debt;
    c.grace = GRACE_START2;
    c.theme = THEME_NONE;
    c.events_done = 0;
    c.last_event = 0;
    c.art49_year = 0;
    c.tv_turn = 0;
    c.budget_done = 0;
    c.impeach = IMPEACH_NONE;
    c.impeach_def = 0;
    c.impeach_cool = 0;
    c.events_done_hi = 0;
    c.referendum_done = 0;
    c.reshuffle_year = 0;
    c.grace_pm = 0;
    // The laws still pending will apply but cannot be proposed again.
    c.laws_adopted = LawMask::default();
    for p in &c.pending[..c.n_pending as usize] {
        law_mask_set(&mut c.laws_adopted, p.law);
    }
    sim_legislatives(c, out);
}

/// Score of the first mandate, set at the start of the second one (sim.c:520-523).
#[inline(always)]
pub fn sim_score_first(c: &Country) -> u16 {
    c.score_first
}

/// Score of both mandates, at most 65535 (sim.c:525-529).
#[inline(always)]
pub fn sim_score_total(c: &Country) -> u16 {
    c.score_first.saturating_add(sim_mandate_score(c, 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::{sim_referendum, sim_reshuffle};
    use crate::budget::{
        sim_budget_definitive_reading, sim_budget_due, sim_budget_plan_force, sim_budget_plan_vote,
        sim_budget_preset_plan, sim_cohab_set_defense,
    };
    use crate::election::{ElectionResult, sim_election};
    use crate::institutions::{
        sim_bloc_seats, sim_defend, sim_dissolve, sim_has_majority, sim_impeach_votes, sim_in_bloc,
    };
    use crate::rng::Rng;
    use crate::test_util::{Hash, action_country, country, full, samples, state_country};

    #[test]
    fn samples_match_c() {
        let got = samples().map(|c| {
            (
                sim_popularity(&c),
                sim_core_opinion(&c),
                sim_mandate_turns(&c),
                sim_quarter_tick(&c),
                sim_year(&c),
            )
        });
        // C: 60 turns a year * 5 = 300, truncated to 44.
        assert_eq!(
            got,
            [
                (522, 590, 20, 1, 3),
                (522, 440, 60, 0, 4),
                (271, 0, 44, 1, 4)
            ]
        );
    }

    /// Covers the leaves of `sim` and of `institutions` (one C run for both).
    #[test]
    fn generated_countries_match_c() {
        for (seed, wild, want) in [(2026, false, 0xAC64_0FA8), (2027, true, 0x8804_79CE)] {
            let mut r = Rng { state: seed };
            let mut h = Hash::new();
            for _ in 0..20_000 {
                let c = country(&mut r, wild);
                h.add(sim_popularity(&c) as i32);
                h.add(sim_core_opinion(&c) as i32);
                h.add(sim_mandate_turns(&c) as i32);
                h.add(sim_quarter_tick(&c) as i32);
                h.add(sim_year(&c) as i32);
                h.add(sim_has_majority(&c) as i32);
                h.add(sim_bloc_seats(&c) as i32);
                h.add(sim_impeach_votes(&c) as i32);
                for g in 0..GRP_COUNT {
                    h.add(sim_in_bloc(&c, g) as i32);
                }
            }
            assert_eq!(h.0, want, "wild: {wild}");
        }
    }

    /// Values printed by the C reference (sim.c:169-188, 450-489).
    #[test]
    fn quarter_pillars_and_themes_match_c() {
        let mut c = Country {
            turns_per_year: 12,
            turn: 35,
            unemployment_start: 900,
            unemployment: 700,
            pillars: [560, 500, 500, 620, 440, 500],
            pillars_start: [500; 6],
            ..Country::default()
        };
        assert_eq!(sim_quarter(&c), 3);
        assert_eq!(sim_pillar_progress(&c), 20);
        let table = |c: &Country| -> [[i16; 5]; 5] {
            core::array::from_fn(|t| core::array::from_fn(|e| sim_theme_bonus(c, t as u8, e as u8)))
        };
        assert_eq!(
            table(&c),
            [
                [50, 37, 12, 0, 50],
                [0, 0, 0, 0, 0],
                [40, 40, 0, 30, 20],
                [12, 37, 37, 0, 50],
                [20, 20, 0, 40, 0]
            ]
        );
        c.budget_lvl[BUD_IMPOT_MENAGES] = 1;
        assert_eq!(sim_theme_bonus(&c, THEME_POUVOIR_ACHAT, 0), 30);
        assert_eq!(sim_theme_bonus(&c, THEME_NONE, 0), 0);
        assert_eq!(sim_theme_bonus(&c, 0, ELEC_COUNT), 0);
        // 16-bit truncation of the differences and of the sum.
        c.pillars = [30000, 30000, 0, 0, 0, -32768];
        c.pillars_start = [0, 0, 0, 0, 0, 1];
        assert_eq!(sim_pillar_progress(&c), 4538);
    }

    #[test]
    fn gauge_add_matches_c() {
        let mut g = 95;
        sim_gauge_add(&mut g, 10);
        assert_eq!(g, 100);
        sim_gauge_add(&mut g, -200);
        assert_eq!(g, 0);
        g = 200;
        sim_gauge_add(&mut g, -1);
        assert_eq!(g, 100);
        let mut c = Country {
            turns_per_year: 12,
            turn: 35,
            ..Country::default()
        };
        assert_eq!(sim_quarter(&c), 3);
        c.turns_per_year = 255;
        c.turn = 254;
        assert_eq!(sim_quarter(&c), 3);
    }

    #[test]
    fn mandate_over_at_the_last_turn() {
        let mut c = Country {
            turns_per_year: 4,
            turn: 19,
            ..Country::default()
        };
        assert_eq!(sim_mandate_over(&c), 0);
        c.turn = 20;
        assert_eq!(sim_mandate_over(&c), 1);
    }

    #[test]
    fn adoption_halves_government_opinion() {
        // LOI_SMIC: popular +4, upper -3 (readable units, x10). Its third immediate effect is
        // beyond n_immediate = 2 (laws.c:10-12): the young do not move.
        for (gov, want) in [
            (0, [540, 500, 470, 500, 500]),
            (1, [520, 500, 490, 500, 500]),
        ] {
            let mut c = Country {
                opinion: [500; 5],
                turns_per_year: 4,
                ..Country::default()
            };
            sim_law_adopt(&mut c, LOI_SMIC, gov);
            assert_eq!(c.opinion, want);
            assert_eq!(law_is_adopted(&c, LOI_SMIC), 1);
            assert_eq!(c.n_pending, 1);
            assert_eq!(law_pending_turns(&c, LOI_SMIC), 2);
        }
    }

    #[test]
    fn change_pm() {
        let mut c = Country {
            pm: PM_NONE,
            relation: [0, 50, 96, 100, 200],
            ..Country::default()
        };
        assert_eq!(sim_change_pm(&mut c, PM_COUNT), 0);
        assert_eq!(sim_change_pm(&mut c, PM_RASSEMBLEUR), 1);
        assert_eq!(c.relation, [5, 55, 100, 100, 100]);
        assert_eq!(sim_change_pm(&mut c, PM_RASSEMBLEUR), 0);
        c.cohab = 1;
        assert_eq!(sim_change_pm(&mut c, PM_TECHNOCRATE), 0);
    }

    fn byte(r: &mut Rng) -> u8 {
        (r.next_u32() >> 16) as u8
    }

    fn hash_country(h: &mut Hash, c: &Country) {
        let i16s = [c.growth, c.unemployment, c.debt]
            .into_iter()
            .chain(c.opinion)
            .chain(c.pillars)
            .chain(c.pillars_start)
            .chain([c.unemployment_start, c.debt_start, c.debt_acc, c.grace])
            .chain([c.acc_growth, c.acc_unemp, c.acc_tension])
            .chain(c.acc_opinion);
        for v in i16s {
            h.add(v as i32);
        }
        let u8s = c
            .gauges
            .into_iter()
            .chain(c.relation)
            .chain(c.relation_base);
        for v in u8s.chain([
            c.cp,
            c.turn,
            c.turns_per_year,
            c.orientation,
            c.player_group,
            c.last_event,
            c.n_pending,
            c.pm,
            c.difficulty,
            c.mandate,
            c.theme,
            c.budget,
            c.budget_done,
            c.art49_year,
            c.tv_turn,
            c.tv_fatigue,
            c.dissolve_turn,
            c.impeach,
            c.impeach_def,
            c.impeach_cool,
            c.status,
            c.censures,
            c.cohab,
            c.cohab_group,
            c.pm_prev,
            c.referendum_done,
            c.reshuffle_year,
            c.grace_pm,
            c.gov_laws,
            c.cohabitations,
            c.bud_amend_line,
        ]) {
            h.add(v as i32);
        }
        for v in c.seats.into_iter().chain(c.senate).chain([c.score_first]) {
            h.add(v as i32);
        }
        for v in c.region_gap.into_iter().chain(c.budget_lvl) {
            h.add(v as i32);
        }
        h.add(c.bud_amend_from as i32);
        h.add(c.cohab_def_adj as i32);
        for p in c.pending {
            h.add(p.law as i32);
            h.add(p.turns_left as i32);
        }
        let [w0, w1] = c.laws_adopted.w;
        for v in [w0, w1, c.events_done, c.events_done_hi, c.rng.state] {
            h.add(v as i32);
        }
    }

    fn hash_report(h: &mut Hash, r: &TurnReport) {
        h.add(r.n_matured as i32);
        for v in r.matured {
            h.add(v as i32);
        }
        for v in [
            r.cp_gain as i32,
            r.popularity_before as i32,
            r.popularity_after as i32,
            r.censure as i32,
            r.censure_votes as i32,
            r.new_pm as i32,
            r.impeach as i32,
            r.impeach_votes as i32,
            r.budget_reconduit as i32,
            r.affair as i32,
            r.impeach_senate_votes as i32,
            r.gov_law as i32,
            r.budget_gov as i32,
            r.senate_renewed as i32,
            r.senate_amend as i32,
        ] {
            h.add(v);
        }
        for v in r.senate_before {
            h.add(v as i32);
        }
    }

    fn hash_vote(h: &mut Hash, v: &VoteResult) {
        for g in 0..GRP_COUNT as usize {
            h.add(v.pour[g] as i32);
            h.add(v.score[g] as i32);
        }
        h.add(v.votes_pour as i32);
        h.add(v.votes_contre as i32);
        h.add(v.adopted as i32);
    }

    fn hash_legislatives(h: &mut Hash, l: &LegislativeResult) {
        for g in 0..GRP_COUNT as usize {
            h.add(l.seats_before[g] as i32);
            h.add(l.seats_after[g] as i32);
        }
        for v in [l.bloc_before, l.bloc_after] {
            h.add(v as i32);
        }
        for v in [l.majority, l.won, l.cohab_started, l.cohab_ended] {
            h.add(v as i32);
        }
    }

    // Outputs start with a pattern: the hashes also tell which fields are left untouched.
    fn stale_report() -> TurnReport {
        TurnReport {
            matured: [0xA5; SIM_MAX_PENDING],
            senate_before: [0xA5A5; GRP_COUNT as usize],
            senate_amend: 0xA5,
            affair: 0xA5,
            ..TurnReport::default()
        }
    }

    fn stale_vote() -> VoteResult {
        VoteResult {
            pour: [0x5A; GRP_COUNT as usize],
            score: [0x5A5A; GRP_COUNT as usize],
            votes_pour: 0x5A5A,
            votes_contre: 0x5A5A,
            adopted: 0x5A,
        }
    }

    /// One turn of play: every kind of action, then random effects instead of the events, whose
    /// table is generated in C.
    fn play_turn(r: &mut Rng, h: &mut Hash, c: &mut Country, rash: bool) {
        if sim_budget_due(c) != 0 {
            let mut p = sim_budget_preset_plan(r.below(3) as u8);
            if r.below(2) != 0 {
                for l in p.lvl.iter_mut() {
                    *l = r.range(-3, 3) as i8;
                }
            }
            let mut v = stale_vote();
            match r.below(4) {
                0 => {}
                1 => h.add(sim_budget_plan_force(c, &p) as i32),
                _ => h.add(sim_budget_plan_vote(c, &p, &mut v) as i32),
            }
            hash_vote(h, &v);
            if r.below(2) != 0 {
                h.add(sim_budget_definitive_reading(c) as i32);
            }
        }
        for _ in 0..r.below(3) {
            let id = r.below(LOI_COUNT as u16 + 1) as u8;
            h.add(sim_law_cost(c, id) as i32);
            h.add(sim_can_force_law(c, id) as i32);
            let mut v = stale_vote();
            let err = if r.below(if rash { 2 } else { 6 }) == 0 {
                sim_force_law(c, id)
            } else {
                sim_propose_law(c, id, &mut v)
            };
            h.add(err as i32);
            hash_vote(h, &v);
        }
        if r.below(3) == 0 {
            h.add(sim_tv_flop_chance(c) as i32);
            h.add(sim_tv_available(c) as i32);
            h.add(sim_tv(c) as i32);
        }
        if r.below(12) == 0 {
            let id = r.below(LOI_COUNT as u16) as u8;
            h.add(sim_referendum(c, id, None) as i32);
        }
        if r.below(8) == 0 {
            let pm = r.below(4) as u8;
            h.add(sim_reshuffle(c, pm) as i32);
        }
        if r.below(16) == 0 {
            h.add(sim_dissolve(c, None) as i32);
        }
        sim_cohab_set_defense(c, r.range(-1, 1) as i8);
        if !rash {
            for d in 0..DEFENSE_COUNT {
                let g = r.below(5) as u8;
                h.add(sim_defend(c, d, g) as i32);
            }
        }
        for _ in 0..r.below(3) {
            let key = r.below(EFF_COUNT as u16) as u8;
            let v = r.range(-6, 6) as i8;
            sim_apply_effect(c, key, v);
        }
        if rash {
            sim_apply_effect(c, EFF_SCANDALE, 3);
            sim_apply_effect(c, EFF_DEFIANCE, 4);
        }
        h.add(sim_cp_gain(c) as i32);
        h.add(sim_cp_turns_to_next(c) as i32);
        let mut rep = stale_report();
        sim_end_turn(c, Some(&mut rep));
        hash_report(h, &rep);
        hash_country(h, c);
    }

    /// Hash of a whole game, folded after every turn. The second mandate is played whatever the
    /// result of the election.
    fn play(seed: u32) -> u32 {
        let mut r = Rng { state: seed };
        let mut h = Hash::new();
        let s = SimSetup {
            orientation: r.below(4) as u8,
            pm: r.below(5) as u8,
            difficulty: r.below(4) as u8,
            turns_per_year: if r.below(2) != 0 { 12 } else { 4 },
            seed: r.next_u32(),
        };
        let rash = r.below(3) == 0;
        let mut c = Country {
            cohab: 1,
            events_done: u32::MAX,
            ..Country::default()
        };
        sim_init_ex(&mut c, &s);
        hash_country(&mut h, &c);
        while sim_game_over(&c) == 0 {
            if sim_election_due(&c) != 0 {
                sim_set_theme(&mut c, r.below(6) as u8);
                let mut e = ElectionResult::default();
                sim_election(&mut c, &mut e);
                h.add(e.round1[0] as i32);
                h.add(e.round2[0] as i32);
                h.add(e.elected as i32);
                let mut l = LegislativeResult::default();
                sim_start_second_mandate(&mut c, Some(&mut l));
                hash_legislatives(&mut h, &l);
                hash_country(&mut h, &c);
            }
            play_turn(&mut r, &mut h, &mut c, rash);
        }
        h.add(sim_score_first(&c) as i32);
        h.add(sim_score_total(&c) as i32);
        // Still defined once the game is over.
        let mut rep = stale_report();
        sim_end_turn(&mut c, Some(&mut rep));
        hash_report(&mut h, &rep);
        hash_country(&mut h, &c);
        h.0
    }

    /// Whole games of one or two mandates, against the C reference.
    #[test]
    fn games_match_c() {
        let first: [u32; 8] = core::array::from_fn(|i| play(i as u32 + 1));
        assert_eq!(first, FIRST_GAMES);
        let mut h = Hash::new();
        for seed in 1..=800 {
            h.add(play(seed) as i32);
        }
        assert_eq!(h.0, GAMES);
    }

    /// Any state on which the C is defined: `action_country`, or almost any bit pattern.
    fn any_country(r: &mut Rng, wild: bool) -> Country {
        let mut c = if wild {
            state_country(r, true)
        } else {
            action_country(r)
        };
        if wild {
            c.player_group = r.below(5) as u8;
            c.cohab_group = r.below(5) as u8;
            c.cp = byte(r);
            c.turn = byte(r);
            c.mandate = byte(r);
            c.n_pending = r.below(9) as u8;
            for p in c.pending.iter_mut() {
                p.law = byte(r);
                p.turns_left = byte(r);
            }
            for w in c.laws_adopted.w.iter_mut() {
                let a = r.next_u32();
                *w = a & r.next_u32();
            }
            c.cohab_def_adj = byte(r) as i8;
            c.grace_pm = byte(r);
            c.gov_laws = byte(r);
            c.cohabitations = byte(r);
            c.status = (r.below(8) == 0) as u8;
        } else {
            c.turn = r.below(61) as u8;
        }
        for v in c.relation_base.iter_mut() {
            *v = if wild { byte(r) } else { r.below(101) as u8 };
        }
        for v in c.senate.iter_mut() {
            *v = r.below(200);
        }
        c.art49_year = sim_year(&c).wrapping_add(r.below(3) as u8);
        c.tv_turn = c.turn.wrapping_add(r.below(3) as u8);
        c.tv_fatigue = if wild { byte(r) } else { r.below(11) as u8 };
        c.budget_done = r.below(2) as u8;
        c.budget = r.below(4) as u8;
        c.bud_amend_line = r.below(7) as u8;
        c.bud_amend_from = r.range(-2, 2) as i8;
        c.impeach = r.below(2) as u8;
        c.impeach_def = r.below(8) as u8;
        c.impeach_cool = r.below(3) as u8;
        c.censures = byte(r);
        c.score_first = full(r) as u16;
        c.events_done = r.next_u32();
        c.events_done_hi = r.next_u32();
        c.last_event = byte(r);
        c.theme = r.below(6) as u8;
        if r.below(3) == 0 {
            c.gauges[1] = 70 + r.below(31) as u8;
            c.gauges[2] = 60 + r.below(41) as u8;
        }
        c
    }

    /// Every function on generated states; optional outputs absent once out of two.
    #[test]
    fn generated_states_match_c() {
        for (seed, wild, want) in STATES {
            let mut r = Rng { state: seed };
            let mut h = Hash::new();
            for k in 0..70_000u32 {
                let mut c = any_country(&mut r, wild);
                let id = r.below(LOI_COUNT as u16 + 2) as u8;
                let present = r.below(2) != 0;
                match k % 7 {
                    0 => {
                        let s = SimSetup {
                            orientation: byte(&mut r) & 3,
                            pm: byte(&mut r) & 7,
                            difficulty: byte(&mut r) & 3,
                            turns_per_year: r.below(14) as u8,
                            seed: if r.below(8) == 0 { 0 } else { r.next_u32() },
                        };
                        sim_init_ex(&mut c, &s);
                    }
                    1 => {
                        let mut v = stale_vote();
                        h.add(sim_propose_law(&mut c, id, &mut v) as i32);
                        hash_vote(&mut h, &v);
                    }
                    2 => {
                        h.add(sim_can_force_law(&c, id) as i32);
                        h.add(sim_force_law(&mut c, id) as i32);
                    }
                    3 => h.add(sim_tv(&mut c) as i32),
                    4 => {
                        let mut rep = stale_report();
                        sim_end_turn(&mut c, present.then_some(&mut rep));
                        hash_report(&mut h, &rep);
                    }
                    5 => {
                        let mut l = LegislativeResult::default();
                        sim_start_second_mandate(&mut c, present.then_some(&mut l));
                        hash_legislatives(&mut h, &l);
                    }
                    _ => {
                        sim_set_theme(&mut c, id);
                        for v in [
                            sim_law_cost(&c, id),
                            sim_election_due(&c),
                            sim_game_over(&c),
                            sim_tv_flop_chance(&c),
                            sim_tv_available(&c),
                            sim_cp_gain(&c),
                            sim_cp_turns_to_next(&c),
                        ] {
                            h.add(v as i32);
                        }
                        h.add(sim_score_first(&c) as i32);
                        h.add(sim_score_total(&c) as i32);
                    }
                }
                hash_country(&mut h, &c);
            }
            assert_eq!(h.0, want, "wild: {wild}");
        }
    }

    // Printed by the C reference.
    const FIRST_GAMES: [u32; 8] = [
        0x5465_DEB9,
        0x9027_31E4,
        0x2A3B_161D,
        0xA9B6_5B7D,
        0x5B31_1B40,
        0x066A_9C53,
        0xA045_A239,
        0x4B60_083F,
    ];
    const GAMES: u32 = 0xD927_8091;
    const STATES: [(u32, bool, u32); 2] = [(91, false, 0x3E72_6D4B), (92, true, 0xDAF3_CBE9)];

    /// `sim_init_zeroed` on a zeroed country is `sim_init_ex` on any country.
    #[test]
    fn init_ignores_the_previous_state() {
        let mut r = Rng { state: 5 };
        for _ in 0..200 {
            let s = SimSetup {
                orientation: byte(&mut r) & 3,
                pm: byte(&mut r) & 7,
                difficulty: byte(&mut r) & 3,
                turns_per_year: 12,
                seed: r.next_u32(),
            };
            let mut a = any_country(&mut r, true);
            let mut b = Country::default();
            sim_init_ex(&mut a, &s);
            sim_init_zeroed(&mut b, &s);
            assert_eq!(a, b);
        }
    }

    #[test]
    fn refusals_change_nothing() {
        let mut c = Country {
            cp: 15,
            turns_per_year: 4,
            turn: 4,
            art49_year: 2,
            tv_turn: 5,
            ..Country::default()
        };
        let before = c;
        let mut v = stale_vote();
        assert_eq!(sim_propose_law(&mut c, LOI_COUNT, &mut v), LAW_ERR_ID);
        assert_eq!(sim_force_law(&mut c, LOI_COUNT), LAW_ERR_ID);
        assert_eq!(sim_force_law(&mut c, LOI_SMIC), LAW_ERR_493);
        assert_eq!(sim_tv(&mut c), TV_ERR_USED);
        assert_eq!((c, v), (before, stale_vote()));
        // The yearly limit is checked before the political capital, the queue before both.
        c.cp = 0;
        assert_eq!(sim_can_force_law(&c, LOI_SMIC), LAW_ERR_493);
        c.art49_year = 1;
        assert_eq!(sim_can_force_law(&c, LOI_SMIC), LAW_ERR_CP);
        c.cp = 15;
        c.art49_year = 2;
        c.n_pending = 8;
        assert_eq!(sim_can_force_law(&c, LOI_SMIC), LAW_ERR_FULL);
    }

    #[test]
    fn end_turn_after_removal_keeps_the_state() {
        let mut c = Country {
            status: STATUS_DESTITUE,
            opinion: [400; 5],
            ..Country::default()
        };
        let before = c;
        let mut rep = stale_report();
        sim_end_turn(&mut c, Some(&mut rep));
        assert_eq!(c, before);
        let want = TurnReport {
            popularity_before: 400,
            popularity_after: 400,
            new_pm: PM_NONE,
            matured: [0xA5; SIM_MAX_PENDING],
            senate_before: [0xA5A5; GRP_COUNT as usize],
            ..TurnReport::default()
        };
        assert_eq!(rep, want);
    }

    /// Same sizes on the PC and on the 68000: no `u32` after a field of 2 bytes.
    #[test]
    fn structure_sizes() {
        assert_eq!(size_of::<TurnReport>(), 42);
        assert_eq!(size_of::<SimSetup>(), 8);
    }

    #[test]
    fn step_matches_c() {
        // (annual, acc, tpy) -> (result, new acc); the 5th result is truncated to 16 bits.
        for (annual, mut acc, tpy, want) in [
            (7, 0, 4, (1, 3)),
            (-7, 0, 4, (-1, -3)),
            (-1, -2, 12, (0, -3)),
            (100, -5, 12, (7, 11)),
            (-200_000, 3, 1, (-3389, 0)),
            (3, 1, 4, (1, 0)),
        ] {
            let d = sim_step(annual, &mut acc, tpy);
            assert_eq!((d, acc), want);
        }
        let mut r = Rng { state: 7 };
        let mut h = Hash::new();
        for k in 0..20_000 {
            let mut acc = full(&mut r);
            let annual = r.next_u32() as i32 >> (k % 16 + 1);
            let tpy = 1 + r.below(255) as i16;
            h.add(sim_step(annual, &mut acc, tpy) as i32);
            h.add(acc as i32);
        }
        assert_eq!(h.0, 0xF35E_3C01);
    }
}
