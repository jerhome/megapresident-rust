//! Cases of `institutions`. The `LegislativeResult`, or the six outputs of `inst_end_turn_quarter`, are in the output
//! area of the state, filled beforehand: what a side leaves unwritten (refused dissolution, event that did not happen)
//! must keep its filling. The previews take a `const Country *`: a Rust side that wrote would differ from the C.

use super::{OUT_FILL, Outcome, Sweep, bound_states};
use crate::{Bench, COUNTRY_WORDS, Func, RANDOM_CASES, State};
use mp_core::institutions::{DEFENSE_NEGOCIER_CP, DEFENSE_TV_CP, LegislativeResult};
use mp_core::parliament::GROUP_SEATS_START;
use mp_core::sim_state::{
    Country, DEFENSE_COUNT, GRP_COUNT, IMPEACH_DEFENSE, IMPEACH_NONE, JAUGE_DEFIANCE,
    JAUGE_SCANDALE, PM_OPPOSITION, SEATS_TOTAL, STATUS_DESTITUE, STATUS_PLAYING,
};

/// The six outputs of `inst_end_turn_quarter`, side by side in the output area.
#[repr(C)]
struct Quarter {
    censure: u8,
    new_pm: u8,
    impeach: u8,
    censure_votes: u16,
    impeach_votes: u16,
    impeach_senate_votes: u16,
}

sides! {
    sim_in_bloc / ref_sim_in_bloc(c: *const Country, group: u8) -> u8;
    sim_bloc_seats / ref_sim_bloc_seats(c: *const Country) -> u16;
    sim_has_majority / ref_sim_has_majority(c: *const Country) -> u8;
    sim_legislatives / ref_sim_legislatives(c: *mut Country, out: *mut LegislativeResult);
    sim_can_dissolve / ref_sim_can_dissolve(c: *const Country) -> u8;
    sim_dissolve / ref_sim_dissolve(c: *mut Country, out: *mut LegislativeResult) -> u8;
    sim_opposition_seats / ref_sim_opposition_seats(c: *const Country) -> u16;
    sim_censure_threat / ref_sim_censure_threat(c: *const Country) -> u8;
    sim_censure_votes / ref_sim_censure_votes(c: *const Country) -> u16;
    sim_impeach_pending / ref_sim_impeach_pending(c: *const Country) -> u8;
    sim_impeach_votes / ref_sim_impeach_votes(c: *const Country) -> u16;
    sim_defense_available / ref_sim_defense_available(c: *const Country, defense: u8) -> u8;
    sim_defend / ref_sim_defend(c: *mut Country, defense: u8, group: u8) -> u8;
    inst_end_turn_quarter / ref_inst_end_turn_quarter(c: *mut Country, censure: *mut u8, censure_votes: *mut u16,
        new_pm: *mut u8, impeach: *mut u8, impeach_votes: *mut u16, impeach_senate_votes: *mut u16);
}

const IN_BLOC: Func = Func::named("sim_in_bloc");
const BLOC_SEATS: Func = Func::named("sim_bloc_seats");
const HAS_MAJORITY: Func = Func::named("sim_has_majority");
const LEGISLATIVES: Func = Func::named("sim_legislatives");
const CAN_DISSOLVE: Func = Func::named("sim_can_dissolve");
const DISSOLVE: Func = Func::named("sim_dissolve");
const OPPOSITION_SEATS: Func = Func::named("sim_opposition_seats");
const CENSURE_THREAT: Func = Func::named("sim_censure_threat");
const CENSURE_VOTES: Func = Func::named("sim_censure_votes");
const IMPEACH_PENDING: Func = Func::named("sim_impeach_pending");
const IMPEACH_VOTES: Func = Func::named("sim_impeach_votes");
const DEFENSE_AVAILABLE: Func = Func::named("sim_defense_available");
const DEFEND: Func = Func::named("sim_defend");
const END_TURN: Func = Func::named("inst_end_turn_quarter");

/// A function of `Country` alone, returning a value.
macro_rules! call {
    ($b:ident, $before:ident, $func:ident, $name:ident, $reference:ident) => {
        $b.case(
            $func,
            [0; 3],
            $before,
            // SAFETY: valid exclusive `Country`; every value of its fields is defined.
            |s| unsafe { $reference(s.country()) as u32 },
            // SAFETY: as above.
            |s| unsafe { $name(s.country()) as u32 },
        )?
    };
}

fn filled(before: &State) -> State {
    let mut s = *before;
    s.0[COUNTRY_WORDS..].fill(OUT_FILL);
    s
}

fn in_bloc(b: &mut Bench, before: &State, group: u8) -> Outcome {
    b.case(
        IN_BLOC,
        [group as u32, 0, 0],
        before,
        // SAFETY: valid `Country`; every group is defined.
        |s| unsafe { ref_sim_in_bloc(s.country(), group) as u32 },
        // SAFETY: as above.
        |s| unsafe { sim_in_bloc(s.country(), group) as u32 },
    )
}

fn can_dissolve(b: &mut Bench, before: &State) -> Outcome {
    call!(
        b,
        before,
        CAN_DISSOLVE,
        sim_can_dissolve,
        ref_sim_can_dissolve
    );
    Ok(())
}

/// The functions of `Country` alone that only read it.
fn previews(b: &mut Bench, before: &State) -> Outcome {
    call!(b, before, BLOC_SEATS, sim_bloc_seats, ref_sim_bloc_seats);
    call!(
        b,
        before,
        HAS_MAJORITY,
        sim_has_majority,
        ref_sim_has_majority
    );
    can_dissolve(b, before)?;
    call!(
        b,
        before,
        OPPOSITION_SEATS,
        sim_opposition_seats,
        ref_sim_opposition_seats
    );
    call!(
        b,
        before,
        CENSURE_THREAT,
        sim_censure_threat,
        ref_sim_censure_threat
    );
    call!(
        b,
        before,
        CENSURE_VOTES,
        sim_censure_votes,
        ref_sim_censure_votes
    );
    call!(
        b,
        before,
        IMPEACH_PENDING,
        sim_impeach_pending,
        ref_sim_impeach_pending
    );
    call!(
        b,
        before,
        IMPEACH_VOTES,
        sim_impeach_votes,
        ref_sim_impeach_votes
    );
    Ok(())
}

fn legislatives(b: &mut Bench, before: &State, with_out: bool) -> Outcome {
    b.case(
        LEGISLATIVES,
        [with_out as u32, 0, 0],
        &filled(before),
        |s| {
            let (c, out) = s.country_and_out::<LegislativeResult>();
            let out = if with_out { out } else { core::ptr::null_mut() };
            // SAFETY: valid exclusive `Country`; `out` is null or a writable `LegislativeResult` outside it.
            unsafe { ref_sim_legislatives(c, out) };
            0
        },
        |s| {
            let (c, out) = s.country_and_out::<LegislativeResult>();
            let out = if with_out { out } else { core::ptr::null_mut() };
            // SAFETY: as above.
            unsafe { sim_legislatives(c, out) };
            0
        },
    )
}

fn dissolve(b: &mut Bench, before: &State, with_out: bool) -> Outcome {
    b.case(
        DISSOLVE,
        [with_out as u32, 0, 0],
        &filled(before),
        |s| {
            let (c, out) = s.country_and_out::<LegislativeResult>();
            let out = if with_out { out } else { core::ptr::null_mut() };
            // SAFETY: valid exclusive `Country`; `out` is null or a writable `LegislativeResult` outside it.
            unsafe { ref_sim_dissolve(c, out) as u32 }
        },
        |s| {
            let (c, out) = s.country_and_out::<LegislativeResult>();
            let out = if with_out { out } else { core::ptr::null_mut() };
            // SAFETY: as above.
            unsafe { sim_dissolve(c, out) as u32 }
        },
    )
}

fn defense(b: &mut Bench, before: &State, d: u8, group: u8) -> Outcome {
    b.case(
        DEFENSE_AVAILABLE,
        [d as u32, 0, 0],
        before,
        // SAFETY: valid `Country`; every defence is defined.
        |s| unsafe { ref_sim_defense_available(s.country(), d) as u32 },
        // SAFETY: as above.
        |s| unsafe { sim_defense_available(s.country(), d) as u32 },
    )?;
    b.case(
        DEFEND,
        [d as u32, group as u32, 0],
        before,
        // SAFETY: valid exclusive `Country`; every defence and group is defined.
        |s| unsafe { ref_sim_defend(s.country(), d, group) as u32 },
        // SAFETY: as above.
        |s| unsafe { sim_defend(s.country(), d, group) as u32 },
    )
}

/// `f` with the six outputs of `quarter`.
fn with_outputs(
    s: &mut State,
    f: unsafe extern "C" fn(*mut Country, *mut u8, *mut u16, *mut u8, *mut u8, *mut u16, *mut u16),
) -> u32 {
    let (c, out) = s.country_and_out::<Quarter>();
    // SAFETY: `c` is valid and exclusive; the six outputs are distinct, aligned, initialized fields of the output area,
    // outside `c`.
    unsafe {
        f(
            c,
            &raw mut (*out).censure,
            &raw mut (*out).censure_votes,
            &raw mut (*out).new_pm,
            &raw mut (*out).impeach,
            &raw mut (*out).impeach_votes,
            &raw mut (*out).impeach_senate_votes,
        );
    }
    0
}

fn quarter(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        END_TURN,
        [0; 3],
        &filled(before),
        |s| with_outputs(s, ref_inst_end_turn_quarter),
        |s| with_outputs(s, inst_end_turn_quarter),
    )
}

/// A running game at the start of the mandate, without procedure nor cohabitation.
fn calm(c: &mut Country) {
    c.status = STATUS_PLAYING;
    c.turns_per_year = 4;
    c.turn = 1;
    c.impeach = IMPEACH_NONE;
    c.impeach_def = 0;
    c.impeach_cool = 0;
    c.dissolve_turn = 0;
    c.cohab = 0;
    c.player_group = 1;
    c.pm = 0;
    c.seats = GROUP_SEATS_START;
    c.senate = [70; _];
}

/// Elections won and lost, with and without a running cohabitation, so that one starts and ends.
fn elections(b: &mut Bench, base: &State) -> Outcome {
    for player_group in [0, 1, 2, 4, GRP_COUNT, u8::MAX] {
        for opinion in [0, 420, 1000] {
            for bloc in [0, 1, 2] {
                for cohab in [0, 1] {
                    for seed in [1, 0x9ABC_DEF0] {
                        let before = base.restrict(|c| {
                            calm(c);
                            c.player_group = player_group;
                            c.opinion = [opinion; _];
                            c.cohab = cohab;
                            c.cohab_group = 3;
                            c.rng.state = seed;
                            // The bloc of the player holds nothing, its starting seats, or everything.
                            if bloc != 1 {
                                c.seats = [0; _];
                                if let Some(s) = c.seats.get_mut(player_group as usize) {
                                    *s = if bloc == 2 { SEATS_TOTAL } else { 0 };
                                }
                            }
                        });
                        for with_out in [true, false] {
                            legislatives(b, &before, with_out)?;
                            dissolve(b, &before, with_out)?;
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// Every reason to refuse a dissolution, and the delay after elections, at its ends.
fn dissolutions(b: &mut Bench, base: &State) -> Outcome {
    let open = base.restrict(calm);
    let refusals: [fn(&mut Country); 3] = [
        |c| c.status = STATUS_DESTITUE,
        |c| c.turn = 20,
        |c| c.impeach = IMPEACH_DEFENSE,
    ];
    for refusal in refusals {
        let before = open.restrict(refusal);
        can_dissolve(b, &before)?;
        dissolve(b, &before, true)?;
        dissolve(b, &before, false)?;
    }
    for turns_per_year in [0, 1, 4, 12, 52, u8::MAX] {
        for turn in [0, 1, 4, 5, 12, 13, 19, 20, u8::MAX] {
            for dissolve_turn in [0, 1, 2, 9, u8::MAX] {
                let before = open.restrict(|c| {
                    c.turns_per_year = turns_per_year;
                    c.turn = turn;
                    c.dissolve_turn = dissolve_turn;
                });
                can_dissolve(b, &before)?;
                dissolve(b, &before, turn & 1 != 0)?;
            }
        }
    }
    Ok(())
}

/// Each defence and unknown ones, refused (no procedure, already used, not enough capital, bad group) and accepted.
fn defenses(b: &mut Bench, base: &State) -> Outcome {
    for impeach in [IMPEACH_NONE, IMPEACH_DEFENSE, 2] {
        for used in [0, 1, 2, 4, 7] {
            for cp in [0, DEFENSE_TV_CP - 1, DEFENSE_TV_CP, DEFENSE_NEGOCIER_CP, 15] {
                let before = base.restrict(|c| {
                    calm(c);
                    c.impeach = impeach;
                    c.impeach_def = used;
                    c.cp = cp;
                });
                for d in [0, 1, 2, DEFENSE_COUNT, u8::MAX] {
                    for group in [0, 1, 4, GRP_COUNT, u8::MAX] {
                        defense(b, &before, d, group)?;
                    }
                }
            }
        }
    }
    Ok(())
}

/// Impeachment started, rejected and voted; censure absent, rejected and adopted.
fn quarters(b: &mut Bench, base: &State) -> Outcome {
    // The vote: both chambers, one, or none.
    for relation in [0, 30, 50, 100] {
        for seats in [0, 96, 97, 140] {
            for senate in [0, 57, 58, 70] {
                let before = base.restrict(|c| {
                    calm(c);
                    c.impeach = IMPEACH_DEFENSE;
                    c.impeach_def = 7;
                    c.gauges = [100; _];
                    c.relation = [relation; _];
                    c.relation_base = [relation; _];
                    c.seats = [seats; _];
                    c.senate = [senate; _];
                });
                quarter(b, &before)?;
            }
        }
    }
    // The start, around both thresholds, with the cooldown.
    for scandale in [0, 69, 70, 100] {
        for defiance in [0, 59, 60, 100] {
            for cool in [0, 1, 2, u8::MAX] {
                for turn in [1, 19, 20] {
                    let before = base.restrict(|c| {
                        calm(c);
                        c.turn = turn;
                        c.impeach_cool = cool;
                        c.gauges[JAUGE_SCANDALE as usize] = scandale;
                        c.gauges[JAUGE_DEFIANCE as usize] = defiance;
                    });
                    quarter(b, &before)?;
                }
            }
        }
    }
    // The censure: opposition just under and at the majority, then votes around it.
    for pm in 0..=PM_OPPOSITION {
        for cohab in [0, 1] {
            for defiance in [59, 60, 100] {
                for relation in [0, 39, 40, 49, 50] {
                    for third in [95, 96, 97, 145] {
                        let before = base.restrict(|c| {
                            calm(c);
                            c.pm = pm;
                            c.cohab = cohab;
                            c.censures = if third > 96 { u8::MAX } else { 0 };
                            c.gauges[JAUGE_SCANDALE as usize] = 0;
                            c.gauges[JAUGE_DEFIANCE as usize] = defiance;
                            c.relation = [relation; _];
                            // Three opposition groups for player group 1: groups 0, 2 and 3.
                            c.seats = [third, 0, third, third, 0];
                            if third == 97 {
                                c.seats[0] = 95;
                            }
                        });
                        quarter(b, &before)?;
                    }
                }
            }
        }
    }
    Ok(())
}

/// [`Sweep::game_state`], then the fields only `institutions` reads.
fn state(sw: &mut Sweep) -> State {
    let mut s = sw.game_state();
    let c = s.country();
    let r = sw.next();
    // Half of the states able to act: without this, `impeach` is any byte and the game often over.
    if r & 1 != 0 {
        c.status = STATUS_PLAYING;
        c.turn %= 5 * c.turns_per_year.clamp(1, 51);
    }
    if r & 6 != 0 {
        c.impeach = ((r >> 3) & 3 == 0) as u8;
        c.impeach_def = (r >> 5) as u8 & 7 & (r >> 8) as u8;
        c.impeach_cool = if r & 0x800 != 0 {
            (r >> 12) as u8 & 3
        } else {
            0
        };
        c.dissolve_turn = if r & 0x4000 != 0 {
            (r >> 16) as u8 & 31
        } else {
            0
        };
    }
    // A quarter of the states in crisis: high gauges and a hostile assembly.
    if r >> 30 == 0 {
        c.gauges[JAUGE_SCANDALE as usize] = 60 + sw.below(41) as u8;
        c.gauges[JAUGE_DEFIANCE as usize] = 50 + sw.below(51) as u8;
        for v in &mut c.relation {
            *v = sw.below(60) as u8;
        }
    }
    s
}

pub fn run(b: &mut Bench) -> Outcome {
    for before in &bound_states() {
        previews(b, before)?;
        for group in 0..=u8::MAX {
            in_bloc(b, before, group)?;
        }
        for with_out in [true, false] {
            legislatives(b, before, with_out)?;
            dissolve(b, before, with_out)?;
        }
        for d in [0, 1, 2, DEFENSE_COUNT, 7, 8, u8::MAX] {
            defense(b, before, d, 0)?;
        }
        quarter(b, before)?;
    }
    let mut sw = Sweep(0xCDEF_1357);
    let base = sw.game_state();
    elections(b, &base)?;
    dissolutions(b, &base)?;
    defenses(b, &base)?;
    quarters(b, &base)?;
    for i in 0..RANDOM_CASES {
        let before = state(&mut sw);
        let r = sw.next();
        previews(b, &before)?;
        in_bloc(b, &before, r as u8 & 7)?;
        legislatives(b, &before, i & 1 == 0)?;
        dissolve(b, &before, i & 2 == 0)?;
        // Mostly the three defences and two unknown ones, mostly a real group.
        defense(
            b,
            &before,
            (r >> 8) as u8 % (DEFENSE_COUNT + 2),
            (r >> 16) as u8 & 7,
        )?;
        quarter(b, &before)?;
    }
    Ok(())
}
