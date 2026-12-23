//! Cases of `sim`, the game turn. `TurnReport`, `VoteResult`, `LegislativeResult` and the `SimSetup` input lie in the
//! output area of the state, filled beforehand: what a side leaves unwritten (padding of the report, end of `matured`,
//! refused law) must keep its filling. The previews take a `const Country *`: a Rust side that wrote would differ.
//!
//! Where the C is undefined, kept out (see the header of `mp-diff/tests/sim.rs`): `turns_per_year == 0` for the year,
//! the quarter, the forced adoption and a running turn; in a running turn `orientation >= 3`, `n_pending > 8`,
//! `cohab_group >= 5`, a Senate count of 12 000 or more; `n_pending > 8` at the second mandate; `sim_law_adopt` on an
//! unknown law or a full queue.

use super::{OUT_FILL, Outcome, Sweep, bound_states};
use crate::{Bench, COUNTRY_WORDS, Func, RANDOM_CASES, State};
use mp_core::institutions::LegislativeResult;
use mp_core::laws::LOI_COUNT;
use mp_core::parliament::{GROUP_SEATS_START, VoteResult};
use mp_core::sim::{ART49_CP, SimSetup, TV_CP, TurnReport};
use mp_core::sim_state::{
    BUD_LINES, Country, ELEC_COUNT, GRP_COUNT, IMPEACH_DEFENSE, IMPEACH_NONE, JAUGE_DEFIANCE,
    JAUGE_SCANDALE, ORIENT_COUNT, PM_COUNT, PendingLaw, SIM_MAX_PENDING, STATUS_DESTITUE,
    STATUS_PLAYING, THEME_COUNT,
};

sides! {
    sim_init_ex / ref_sim_init_ex(c: *mut Country, setup: *const SimSetup);
    sim_popularity / ref_sim_popularity(c: *const Country) -> i16;
    sim_core_opinion / ref_sim_core_opinion(c: *const Country) -> i16;
    sim_mandate_turns / ref_sim_mandate_turns(c: *const Country) -> u8;
    sim_mandate_over / ref_sim_mandate_over(c: *const Country) -> u8;
    sim_election_due / ref_sim_election_due(c: *const Country) -> u8;
    sim_game_over / ref_sim_game_over(c: *const Country) -> u8;
    sim_quarter_tick / ref_sim_quarter_tick(c: *const Country) -> u8;
    sim_year / ref_sim_year(c: *const Country) -> u8;
    sim_quarter / ref_sim_quarter(c: *const Country) -> u8;
    sim_propose_law / ref_sim_propose_law(c: *mut Country, law_id: u8, out: *mut VoteResult) -> u8;
    sim_can_force_law / ref_sim_can_force_law(c: *const Country, law_id: u8) -> u8;
    sim_force_law / ref_sim_force_law(c: *mut Country, law_id: u8) -> u8;
    sim_tv_flop_chance / ref_sim_tv_flop_chance(c: *const Country) -> u8;
    sim_tv_available / ref_sim_tv_available(c: *const Country) -> u8;
    sim_tv / ref_sim_tv(c: *mut Country) -> u8;
    sim_change_pm / ref_sim_change_pm(c: *mut Country, pm: u8) -> u8;
    sim_law_adopt / ref_sim_law_adopt(c: *mut Country, law_id: u8, gov: u8);
    sim_law_cost / ref_sim_law_cost(c: *const Country, law_id: u8) -> u8;
    sim_end_turn / ref_sim_end_turn(c: *mut Country, report: *mut TurnReport);
    sim_set_theme / ref_sim_set_theme(c: *mut Country, theme: u8);
    sim_theme_bonus / ref_sim_theme_bonus(c: *const Country, theme: u8, electorate: u8) -> i16;
    sim_start_second_mandate / ref_sim_start_second_mandate(c: *mut Country, out: *mut LegislativeResult);
    sim_score_first / ref_sim_score_first(c: *const Country) -> u16;
    sim_score_total / ref_sim_score_total(c: *const Country) -> u16;
    sim_cp_gain / ref_sim_cp_gain(c: *const Country) -> u8;
    sim_cp_turns_to_next / ref_sim_cp_turns_to_next(c: *const Country) -> u8;
    sim_step / ref_sim_step(annual: i32, acc: *mut i16, tpy: i16) -> i16;
    sim_pillar_progress / ref_sim_pillar_progress(c: *const Country) -> i16;
}

unsafe extern "C" {
    static elec_weight: [u8; ELEC_COUNT as usize];
    static ref_elec_weight: [u8; ELEC_COUNT as usize];
}

const ELEC_WEIGHT: Func = Func::named("elec_weight");
const INIT: Func = Func::named("sim_init_ex");
const POPULARITY: Func = Func::named("sim_popularity");
const CORE_OPINION: Func = Func::named("sim_core_opinion");
const MANDATE_TURNS: Func = Func::named("sim_mandate_turns");
const MANDATE_OVER: Func = Func::named("sim_mandate_over");
const ELECTION_DUE: Func = Func::named("sim_election_due");
const GAME_OVER: Func = Func::named("sim_game_over");
const QUARTER_TICK: Func = Func::named("sim_quarter_tick");
const YEAR: Func = Func::named("sim_year");
const QUARTER: Func = Func::named("sim_quarter");
const PROPOSE: Func = Func::named("sim_propose_law");
const CAN_FORCE: Func = Func::named("sim_can_force_law");
const FORCE: Func = Func::named("sim_force_law");
const FLOP_CHANCE: Func = Func::named("sim_tv_flop_chance");
const TV_AVAILABLE: Func = Func::named("sim_tv_available");
const TV: Func = Func::named("sim_tv");
const CHANGE_PM: Func = Func::named("sim_change_pm");
const LAW_ADOPT: Func = Func::named("sim_law_adopt");
const LAW_COST: Func = Func::named("sim_law_cost");
const END_TURN: Func = Func::named("sim_end_turn");
const SET_THEME: Func = Func::named("sim_set_theme");
const THEME_BONUS: Func = Func::named("sim_theme_bonus");
const SECOND_MANDATE: Func = Func::named("sim_start_second_mandate");
const SCORE_FIRST: Func = Func::named("sim_score_first");
const SCORE_TOTAL: Func = Func::named("sim_score_total");
const CP_GAIN: Func = Func::named("sim_cp_gain");
const CP_TURNS: Func = Func::named("sim_cp_turns_to_next");
const STEP: Func = Func::named("sim_step");
const PILLAR_PROGRESS: Func = Func::named("sim_pillar_progress");

/// Returned value of a function, as compared by the bench.
trait Ret {
    fn word(self) -> u32;
}

impl Ret for () {
    fn word(self) -> u32 {
        0
    }
}

macro_rules! ret_int {
    ($($t:ty),*) => {$(
        impl Ret for $t {
            fn word(self) -> u32 {
                self as u32
            }
        }
    )*};
}
ret_int!(u8, u16, i16);

/// One case of `$reference` against `$name`, their arguments built from the `Country` and the output area.
macro_rules! cmp {
    ($b:expr, $func:expr, $args:expr, $before:expr, $reference:ident / $name:ident,
     |$c:ident, $o:ident: $out:ty| ($($arg:expr),*)) => {
        $b.case(
            $func,
            $args,
            $before,
            |s| {
                let ($c, $o) = s.country_and_out::<$out>();
                // SAFETY: `$c` is valid and exclusive, `$o` an aligned, initialized area outside it (integers only);
                // the arguments are within the domain of the function.
                Ret::word(unsafe { $reference($($arg),*) })
            },
            |s| {
                let ($c, $o) = s.country_and_out::<$out>();
                // SAFETY: as above.
                Ret::word(unsafe { $name($($arg),*) })
            },
        )
    };
}

/// A function of `Country` alone.
macro_rules! call {
    ($b:ident, $before:ident, $func:ident, $reference:ident / $name:ident) => {
        cmp!(
            $b,
            $func,
            [0; 3],
            $before,
            $reference / $name,
            |c, _o: u32| (c)
        )?
    };
}

fn filled(before: &State) -> State {
    let mut s = *before;
    s.0[COUNTRY_WORDS..].fill(OUT_FILL);
    s
}

/// Every function that only reads the `Country`; `turns_per_year` is not 0.
fn previews(b: &mut Bench, s: &State) -> Outcome {
    call!(b, s, POPULARITY, ref_sim_popularity / sim_popularity);
    call!(b, s, CORE_OPINION, ref_sim_core_opinion / sim_core_opinion);
    call!(
        b,
        s,
        MANDATE_TURNS,
        ref_sim_mandate_turns / sim_mandate_turns
    );
    call!(b, s, MANDATE_OVER, ref_sim_mandate_over / sim_mandate_over);
    call!(b, s, ELECTION_DUE, ref_sim_election_due / sim_election_due);
    call!(b, s, GAME_OVER, ref_sim_game_over / sim_game_over);
    call!(b, s, QUARTER_TICK, ref_sim_quarter_tick / sim_quarter_tick);
    call!(b, s, YEAR, ref_sim_year / sim_year);
    call!(b, s, QUARTER, ref_sim_quarter / sim_quarter);
    call!(
        b,
        s,
        FLOP_CHANCE,
        ref_sim_tv_flop_chance / sim_tv_flop_chance
    );
    call!(b, s, TV_AVAILABLE, ref_sim_tv_available / sim_tv_available);
    call!(b, s, SCORE_FIRST, ref_sim_score_first / sim_score_first);
    call!(b, s, SCORE_TOTAL, ref_sim_score_total / sim_score_total);
    call!(b, s, CP_GAIN, ref_sim_cp_gain / sim_cp_gain);
    call!(
        b,
        s,
        CP_TURNS,
        ref_sim_cp_turns_to_next / sim_cp_turns_to_next
    );
    call!(
        b,
        s,
        PILLAR_PROGRESS,
        ref_sim_pillar_progress / sim_pillar_progress
    );
    Ok(())
}

/// The setup lies in the output area, filled around it; the `Country` of `before` is what `sim_init_ex` overwrites.
fn init(b: &mut Bench, before: &State, setup: SimSetup) -> Outcome {
    let mut s = filled(before);
    let (_, out) = s.country_and_out::<SimSetup>();
    // SAFETY: the output area, exclusively borrowed, holds an aligned `SimSetup`.
    unsafe { out.write(setup) };
    let args = [
        u32::from_be_bytes([
            setup.orientation,
            setup.pm,
            setup.difficulty,
            setup.turns_per_year,
        ]),
        setup.seed,
        0,
    ];
    cmp!(
        b,
        INIT,
        args,
        &s,
        ref_sim_init_ex / sim_init_ex,
        |c, o: SimSetup| (c, o)
    )
}

fn propose(b: &mut Bench, s: &State, id: u8) -> Outcome {
    cmp!(
        b,
        PROPOSE,
        [id as u32, 0, 0],
        &filled(s),
        ref_sim_propose_law / sim_propose_law,
        |c, o: VoteResult| (c, id, o)
    )
}

/// `turns_per_year` is not 0.
fn force(b: &mut Bench, s: &State, id: u8) -> Outcome {
    let args = [id as u32, 0, 0];
    cmp!(
        b,
        CAN_FORCE,
        args,
        s,
        ref_sim_can_force_law / sim_can_force_law,
        |c, _o: u32| (c, id)
    )?;
    cmp!(
        b,
        FORCE,
        args,
        s,
        ref_sim_force_law / sim_force_law,
        |c, _o: u32| (c, id)
    )
}

fn law_cost(b: &mut Bench, s: &State, id: u8) -> Outcome {
    cmp!(
        b,
        LAW_COST,
        [id as u32, 0, 0],
        s,
        ref_sim_law_cost / sim_law_cost,
        |c, _o: u32| (c, id)
    )
}

/// The law is brought back to a known one, and a full queue loses its last entry.
fn law_adopt(b: &mut Bench, s: &State, id: u8, gov: u8) -> Outcome {
    let id = id % LOI_COUNT;
    let s = s.restrict(|c| c.n_pending = c.n_pending.min(SIM_MAX_PENDING as u8 - 1));
    cmp!(
        b,
        LAW_ADOPT,
        [id as u32, gov as u32, 0],
        &s,
        ref_sim_law_adopt / sim_law_adopt,
        |c, _o: u32| (c, id, gov)
    )
}

fn tv(b: &mut Bench, s: &State) -> Outcome {
    cmp!(b, TV, [0; 3], s, ref_sim_tv / sim_tv, |c, _o: u32| (c))
}

fn change_pm(b: &mut Bench, s: &State, pm: u8) -> Outcome {
    cmp!(
        b,
        CHANGE_PM,
        [pm as u32, 0, 0],
        s,
        ref_sim_change_pm / sim_change_pm,
        |c, _o: u32| (c, pm)
    )
}

fn set_theme(b: &mut Bench, s: &State, theme: u8) -> Outcome {
    cmp!(
        b,
        SET_THEME,
        [theme as u32, 0, 0],
        s,
        ref_sim_set_theme / sim_set_theme,
        |c, _o: u32| (c, theme)
    )
}

fn theme_bonus(b: &mut Bench, s: &State, theme: u8, e: u8) -> Outcome {
    cmp!(
        b,
        THEME_BONUS,
        [theme as u32, e as u32, 0],
        s,
        ref_sim_theme_bonus / sim_theme_bonus,
        |c, _o: u32| (c, theme, e)
    )
}

/// The accumulator is a field of the `Country`, as in the C. `tpy != 0`, and `acc + annual` fits in an `s32`.
fn step(b: &mut Bench, s: &State, annual: i32, acc: i16, tpy: i16) -> Outcome {
    let s = s.restrict(|c| c.acc_growth = acc);
    cmp!(
        b,
        STEP,
        [annual as u32, tpy as u32, 0],
        &s,
        ref_sim_step / sim_step,
        |c, _o: u32| (annual, &raw mut c.acc_growth, tpy)
    )
}

#[derive(Clone, Copy)]
enum Report {
    Null,
    Filled,
    Zeroed,
}

/// The domain of a running turn; a finished game takes any value.
fn bound(c: &mut Country) {
    if c.status != STATUS_PLAYING {
        return;
    }
    c.turns_per_year = c.turns_per_year.max(1);
    c.orientation %= ORIENT_COUNT;
    c.n_pending %= SIM_MAX_PENDING as u8 + 1;
    c.cohab_group %= GRP_COUNT;
    for v in &mut c.senate {
        *v %= 12_000;
    }
}

fn end_turn(b: &mut Bench, s: &State, report: Report) -> Outcome {
    let mut s = filled(&s.restrict(bound));
    if let Report::Zeroed = report {
        s.0[COUNTRY_WORDS..].fill(0);
    }
    let null = matches!(report, Report::Null);
    let c = s.country();
    let args = [report as u32, c.turn as u32, c.turns_per_year as u32];
    cmp!(
        b,
        END_TURN,
        args,
        &s,
        ref_sim_end_turn / sim_end_turn,
        |c, o: TurnReport| (c, if null { core::ptr::null_mut() } else { o })
    )
}

fn end_turns(b: &mut Bench, s: &State) -> Outcome {
    for report in [Report::Filled, Report::Zeroed, Report::Null] {
        end_turn(b, s, report)?;
    }
    Ok(())
}

/// `player_group` indexes a group and the queue holds at most 8 laws.
fn second_mandate(b: &mut Bench, s: &State, with_out: bool) -> Outcome {
    let s = filled(&s.restrict(|c| {
        c.player_group %= GRP_COUNT;
        c.n_pending = c.n_pending.min(SIM_MAX_PENDING as u8);
    }));
    let c = { s }.country().n_pending;
    cmp!(
        b,
        SECOND_MANDATE,
        [with_out as u32, c as u32, 0],
        &s,
        ref_sim_start_second_mandate / sim_start_second_mandate,
        |c, o: LegislativeResult| (c, if with_out { o } else { core::ptr::null_mut() })
    )
}

/// A running game at the start of the mandate: nothing pending, no procedure nor cohabitation, a mild climate.
fn open(c: &mut Country) {
    c.status = STATUS_PLAYING;
    c.turns_per_year = 4;
    c.turn = 1;
    c.mandate = 0;
    c.orientation = 1;
    c.player_group = 2;
    c.pm = 0;
    c.cohab = 0;
    c.cp = 10;
    c.art49_year = 0;
    c.tv_turn = 0;
    c.tv_fatigue = 0;
    c.budget_done = 0;
    c.bud_amend_line = 0;
    c.impeach = IMPEACH_NONE;
    c.impeach_def = 0;
    c.impeach_cool = 0;
    c.n_pending = 0;
    c.laws_adopted.w = [0; 2];
    c.gauges = [10; _];
    c.relation = [55; _];
    c.relation_base = [55; _];
    c.seats = GROUP_SEATS_START;
    c.senate = [70; _];
}

/// Every combination of valid and invalid settings, then every value of each one.
fn inits(b: &mut Bench, base: &State) -> Outcome {
    for orientation in [0, 1, 2, ORIENT_COUNT, u8::MAX] {
        for pm in [0, 1, 2, PM_COUNT, PM_COUNT + 1, u8::MAX] {
            for difficulty in [0, 1, 2, 3, u8::MAX] {
                for turns_per_year in [0, 1, 4, 12, 13, u8::MAX] {
                    for seed in [0, 1, 0x8000_0000, u32::MAX] {
                        init(
                            b,
                            base,
                            SimSetup {
                                orientation,
                                pm,
                                difficulty,
                                turns_per_year,
                                seed,
                            },
                        )?;
                    }
                }
            }
        }
    }
    for v in 0..=u8::MAX {
        for field in 0..4 {
            let mut s = SimSetup {
                orientation: 1,
                pm: 1,
                difficulty: 1,
                turns_per_year: 12,
                seed: v as u32,
            };
            match field {
                0 => s.orientation = v,
                1 => s.pm = v,
                2 => s.difficulty = v,
                _ => s.turns_per_year = v,
            }
            init(b, base, s)?;
        }
    }
    Ok(())
}

/// Each law under each reason to refuse it, then adopted and rejected; proposed and forced.
fn laws(b: &mut Bench, base: &State) -> Outcome {
    let base = base.restrict(open);
    let setups: [fn(&mut Country); 12] = [
        |c| c.relation = [100; _],
        |c| c.relation = [0; _],
        |c| c.status = STATUS_DESTITUE,
        |c| c.laws_adopted.w = [u32::MAX; 2],
        |c| c.cohab = 1,
        |c| c.cp = 0,
        |c| c.cp = ART49_CP,
        |c| c.n_pending = SIM_MAX_PENDING as u8,
        |c| c.n_pending = SIM_MAX_PENDING as u8 + 1,
        |c| c.n_pending = u8::MAX,
        // The forced adoption already used this year.
        |c| c.art49_year = 1,
        |c| {
            c.pm = 2;
            c.cp = 5;
        },
    ];
    for setup in setups {
        let s = base.restrict(setup);
        for id in (0..LOI_COUNT + 2).chain([u8::MAX]) {
            propose(b, &s, id)?;
            force(b, &s, id)?;
            law_cost(b, &s, id)?;
        }
    }
    // Around the cost of the forced adoption.
    for cp in 0..=15 {
        let s = base.restrict(|c| c.cp = cp);
        for id in [0, 1, 7, LOI_COUNT - 1] {
            force(b, &s, id)?;
        }
    }
    Ok(())
}

/// Every reason to refuse a television appearance, then both results over many seeds and fatigues.
fn televisions(b: &mut Bench, base: &State) -> Outcome {
    let base = base.restrict(open);
    for status in [STATUS_PLAYING, STATUS_DESTITUE] {
        for cp in [0, TV_CP - 1, TV_CP, 15] {
            for turn in [0, 5, u8::MAX] {
                for tv_turn in [0, turn, turn.wrapping_add(1)] {
                    let s = base.restrict(|c| {
                        c.status = status;
                        c.cp = cp;
                        c.turn = turn;
                        c.tv_turn = tv_turn;
                    });
                    tv(b, &s)?;
                }
            }
        }
    }
    for fatigue in [0, 1, 3, 4, 9, 10, 11, u8::MAX] {
        for seed in 1..=16_u32 {
            let s = base.restrict(|c| {
                c.tv_fatigue = fatigue;
                c.rng.state = seed.wrapping_mul(0x0101_0101);
            });
            tv(b, &s)?;
        }
    }
    Ok(())
}

/// Second mandate with 0 to 8 laws still pending, with and without a result, won or lost.
fn second_mandates(b: &mut Bench, base: &State) -> Outcome {
    let base = base.restrict(open);
    for n in 0..=SIM_MAX_PENDING as u8 {
        for opinion in [0, 500, 1000] {
            for cohab in [0, 1] {
                for first in [0, 17, LOI_COUNT - 8] {
                    let s = base.restrict(|c| {
                        c.n_pending = n;
                        c.opinion = [opinion; _];
                        c.cohab = cohab;
                        c.cohab_group = 3;
                        c.laws_adopted.w = [u32::MAX; 2];
                        for (i, p) in c.pending.iter_mut().enumerate() {
                            *p = PendingLaw {
                                law: first + i as u8,
                                turns_left: 2,
                            };
                        }
                    });
                    second_mandate(b, &s, true)?;
                    second_mandate(b, &s, false)?;
                }
            }
        }
    }
    Ok(())
}

/// One situation of the end of turn after the other.
fn turns(b: &mut Bench, base: &State) -> Outcome {
    let base = base.restrict(open);
    // Every turn of both lengths, hence each end of quarter, of year, of mandate and of Senate term.
    for turns_per_year in [4, 12] {
        for turn in (0..=61).chain([u8::MAX - 1, u8::MAX]) {
            for mandate in [0, 1] {
                let s = base.restrict(|c| {
                    c.turns_per_year = turns_per_year;
                    c.turn = turn;
                    c.mandate = mandate;
                });
                end_turn(b, &s, Report::Filled)?;
            }
        }
    }
    // Game already over.
    for status in [STATUS_DESTITUE, 2, u8::MAX] {
        for turns_per_year in [0, 4, 12] {
            end_turns(
                b,
                &base.restrict(|c| {
                    c.status = status;
                    c.turns_per_year = turns_per_year;
                }),
            )?;
        }
    }
    // Removal voted during the turn, also at a renewal of the Senate.
    for turn in [1, 11] {
        for relation in [0, 30, 50] {
            end_turns(
                b,
                &base.restrict(|c| {
                    c.turn = turn;
                    c.impeach = IMPEACH_DEFENSE;
                    c.impeach_cool = 0;
                    c.gauges = [100; _];
                    c.relation = [relation; _];
                    c.relation_base = [relation; _];
                }),
            )?;
        }
    }
    // Procedure started, or not because of the cooldown.
    for cool in [0, 1, 4] {
        end_turns(
            b,
            &base.restrict(|c| {
                c.impeach_cool = cool;
                c.gauges = [100; _];
            }),
        )?;
    }
    for seed in 1..=32_u32 {
        // Affairs.
        let s = base.restrict(|c| {
            c.gauges[JAUGE_SCANDALE as usize] = 100;
            c.tv_fatigue = 3;
            c.grace_pm = seed as u8;
            c.rng.state = seed.wrapping_mul(0x1234_5677);
        });
        end_turn(b, &s, Report::Filled)?;
        // Law of the government of a cohabitation.
        let s = base.restrict(|c| {
            c.cohab = 1;
            c.cohab_group = (seed % GRP_COUNT as u32) as u8;
            c.rng.state = seed.wrapping_mul(0x7654_3211);
        });
        end_turn(b, &s, Report::Filled)?;
    }
    // End of a budget year: carried over, imposed by the opposition, amended by the Senate.
    for done in [0, 1] {
        for cohab in [0, 1] {
            for line in 0..=BUD_LINES as u8 {
                for cp in [0, 10] {
                    end_turns(
                        b,
                        &base.restrict(|c| {
                            c.turn = 3;
                            c.budget_done = done;
                            c.cohab = cohab;
                            c.cohab_group = 0;
                            c.cp = cp;
                            c.bud_amend_line = line;
                            c.bud_amend_from = -1;
                            c.budget_lvl = [1, -1, 0, 2, -2, 1];
                        }),
                    )?;
                }
            }
        }
    }
    // Censure tabled, rejected or adopted.
    for defiance in [59, 60, 100] {
        for relation in [0, 39, 40, 49, 50] {
            for seats in [[150, 100, 80, 120, 127], [200, 90, 50, 120, 117]] {
                end_turns(
                    b,
                    &base.restrict(|c| {
                        c.gauges[JAUGE_DEFIANCE as usize] = defiance;
                        c.relation = [relation; _];
                        c.seats = seats;
                    }),
                )?;
            }
        }
    }
    // Renewal of half of the Senate.
    for turns_per_year in [4, 12] {
        for year in [3, 6, 9] {
            for senate in [0, 35, 70, 348] {
                for mandate in [0, 1] {
                    end_turns(
                        b,
                        &base.restrict(|c| {
                            c.turns_per_year = turns_per_year;
                            c.turn = (turns_per_year * year - 1) % (turns_per_year * 5);
                            c.mandate = mandate;
                            c.senate = [senate; _];
                        }),
                    )?;
                }
            }
        }
    }
    // Laws reaching maturity, a few unknown ones among them.
    for n in 0..=SIM_MAX_PENDING as u8 {
        for turns_left in [0, 1, 2] {
            for first in [0, 16, 32, LOI_COUNT - 4] {
                end_turns(
                    b,
                    &base.restrict(|c| {
                        c.n_pending = n;
                        for (i, p) in c.pending.iter_mut().enumerate() {
                            *p = PendingLaw {
                                law: first + i as u8,
                                turns_left,
                            };
                        }
                    }),
                )?;
            }
        }
    }
    Ok(())
}

/// [`Sweep::game_state`], then the fields it leaves wild and `sim` reads: mostly a running game able to act.
fn state(sw: &mut Sweep) -> State {
    let mut s = sw.game_state();
    let c = s.country();
    let r = sw.next();
    if r & 3 != 0 {
        c.status = STATUS_PLAYING;
        c.cohab = ((r >> 2) & 7 == 0) as u8;
        c.cp = sw.below(16) as u8;
        c.laws_adopted.w[0] &= sw.next() & sw.next();
        c.laws_adopted.w[1] &= sw.next() & sw.next();
    }
    if r & 0x60 != 0 {
        c.impeach = ((r >> 7) & 7 == 0) as u8;
        c.impeach_def = (r >> 10) as u8 & 7;
        c.impeach_cool = (r >> 13) as u8 & (r >> 15) as u8 & 3;
        c.dissolve_turn = 0;
        c.art49_year = if r & 0x10000 != 0 {
            (c.turn / c.turns_per_year).wrapping_add(1)
        } else {
            0
        };
        c.tv_turn = if r & 0x60000 == 0x60000 {
            c.turn.wrapping_add(1)
        } else {
            0
        };
        c.tv_fatigue = sw.below(12) as u8;
        c.budget_done = (r >> 19) as u8 & 1;
        c.bud_amend_line = sw.below(BUD_LINES as u32 + 1) as u8;
        c.bud_amend_from = sw.below(5) as i8 - 2;
        c.cohab_def_adj = sw.below(5) as i8 - 2;
        c.theme = sw.below(THEME_COUNT as u32 + 1) as u8;
        c.unemployment_start = 200 + sw.below(2301) as i16;
        for v in &mut c.pillars_start {
            *v = sw.below(1001) as i16;
        }
    }
    // A quarter of the states in crisis.
    if r >> 30 == 0 {
        c.gauges[JAUGE_SCANDALE as usize] = 60 + sw.below(41) as u8;
        c.gauges[JAUGE_DEFIANCE as usize] = 55 + sw.below(46) as u8;
        for v in &mut c.relation {
            *v = sw.below(60) as u8;
        }
    }
    s
}

/// `before` pushed, now and then, towards the turns that seldom come up.
fn turn_state(sw: &mut Sweep, before: &State) -> State {
    let r = sw.next();
    before.restrict(|c| {
        let tpy = c.turns_per_year;
        if tpy == 4 || tpy == 12 {
            match r & 7 {
                // End of a year, of the mandate, of a Senate term.
                0 => c.turn = tpy * (1 + (r >> 8) as u8 % 5) - 1,
                1 => c.turn = tpy * 3 - 1,
                _ => {}
            }
        }
        if r & 0xF8 == 0 {
            c.turn = u8::MAX;
        }
        if (r >> 16) & 7 == 0 {
            c.n_pending = SIM_MAX_PENDING as u8;
            for (i, p) in c.pending.iter_mut().enumerate() {
                p.turns_left = (r >> (20 + i)) as u8 & 1;
            }
        }
        // A finished game whose turn length is 0.
        if c.status != STATUS_PLAYING && r >> 31 == 0 {
            c.turns_per_year = 0;
        }
    })
}

fn bounds(b: &mut Bench) -> Outcome {
    for before in &bound_states() {
        previews(b, before)?;
        tv(b, before)?;
        for id in [0, LOI_COUNT - 1, LOI_COUNT, u8::MAX] {
            propose(b, before, id)?;
            force(b, before, id)?;
            law_cost(b, before, id)?;
            law_adopt(b, before, id, 0)?;
            law_adopt(b, before, id, u8::MAX)?;
        }
        for x in [
            0,
            1,
            2,
            PM_COUNT,
            THEME_COUNT,
            ELEC_COUNT,
            127,
            128,
            u8::MAX,
        ] {
            change_pm(b, before, x)?;
            set_theme(b, before, x)?;
            for e in [0, ELEC_COUNT - 1, ELEC_COUNT, u8::MAX] {
                theme_bonus(b, before, x, e)?;
            }
        }
        for status in [STATUS_PLAYING, STATUS_DESTITUE] {
            end_turns(b, &before.restrict(|c| c.status = status))?;
        }
        second_mandate(b, before, true)?;
        second_mandate(b, before, false)?;
    }
    // `acc + annual` at both ends of an `s32`, without `i32::MIN / -1`.
    let zero = State::ZERO;
    for annual in [-i32::MAX + 32_768, -1001, -1, 0, 1, 1001, i32::MAX - 32_767] {
        for acc in [i16::MIN, -1, 0, 1, i16::MAX] {
            for tpy in [i16::MIN, -1, 1, 4, 12, i16::MAX] {
                step(b, &zero, annual, acc, tpy)?;
            }
        }
    }
    Ok(())
}

pub fn run(b: &mut Bench) -> Outcome {
    for i in 0..ELEC_COUNT as usize {
        b.case(
            ELEC_WEIGHT,
            [i as u32, 0, 0],
            &State::ZERO,
            // SAFETY: a constant table of `ELEC_COUNT` bytes.
            |_| unsafe { ref_elec_weight[i] as u32 },
            // SAFETY: as above.
            |_| unsafe { elec_weight[i] as u32 },
        )?;
    }
    bounds(b)?;
    let mut sw = Sweep(0x51A1_0F2B);
    let base = sw.game_state();
    inits(b, &base)?;
    laws(b, &base)?;
    televisions(b, &base)?;
    second_mandates(b, &base)?;
    turns(b, &base)?;
    for i in 0..RANDOM_CASES {
        let before = state(&mut sw);
        let r = sw.next();
        previews(b, &before)?;
        // Mostly valid settings.
        let setup = SimSetup {
            orientation: (r & 3) as u8,
            pm: ((r >> 2) & 7) as u8,
            difficulty: ((r >> 5) & 3) as u8,
            turns_per_year: if r & 0x80 != 0 {
                12
            } else {
                (r >> 8) as u8 & 7
            },
            seed: sw.next(),
        };
        init(b, &before, setup)?;
        // The 40 laws and two unknown ones.
        let id = sw.below(LOI_COUNT as u32 + 2) as u8;
        propose(b, &before, id)?;
        force(b, &before, id)?;
        law_cost(b, &before, id)?;
        law_adopt(b, &before, id, (r >> 11) as u8 & 1)?;
        tv(b, &before)?;
        change_pm(b, &before, sw.below(PM_COUNT as u32 + 2) as u8)?;
        set_theme(b, &before, sw.below(THEME_COUNT as u32 + 2) as u8)?;
        theme_bonus(
            b,
            &before,
            sw.below(THEME_COUNT as u32 + 1) as u8,
            sw.below(ELEC_COUNT as u32 + 1) as u8,
        )?;
        second_mandate(b, &before, i & 1 == 0)?;
        let tpy = (sw.next() as i16).max(-i16::MAX) | 1;
        step(
            b,
            &before,
            sw.next() as i32 >> 1,
            sw.next() as i16,
            if i & 1 == 0 { tpy } else { 4 },
        )?;
        let report = match i & 7 {
            0 => Report::Null,
            1 => Report::Zeroed,
            _ => Report::Filled,
        };
        let s = turn_state(&mut sw, &before);
        end_turn(b, &s, report)?;
    }
    Ok(())
}
