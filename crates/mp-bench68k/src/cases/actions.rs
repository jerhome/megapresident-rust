//! Cases of `actions`. The `RefResult` is in the output area of the state, filled beforehand: its padding byte (13),
//! and all of it when the referendum is refused, must keep their filling.

use super::{OUT_FILL, Outcome, Sweep, bound_states};
use crate::{Bench, COUNTRY_WORDS, Func, RANDOM_CASES, State};
use mp_core::actions::{REFERENDUM_CP, RESHUFFLE_CP, RefResult};
use mp_core::laws::LOI_COUNT;
use mp_core::sim_state::{
    Country, PM_COUNT, PM_OPPOSITION, SIM_MAX_PENDING, STATUS_DESTITUE, STATUS_PLAYING,
};

sides! {
    sim_referendum_check / ref_sim_referendum_check(c: *const Country, law_id: u8) -> u8;
    sim_referendum_preview / ref_sim_referendum_preview(c: *const Country, law_id: u8, out: *mut RefResult);
    sim_referendum / ref_sim_referendum(c: *mut Country, law_id: u8, out: *mut RefResult) -> u8;
    sim_reshuffle_check / ref_sim_reshuffle_check(c: *const Country, pm: u8) -> u8;
    sim_reshuffle / ref_sim_reshuffle(c: *mut Country, pm: u8) -> u8;
}

const CHECK: Func = Func::named("sim_referendum_check");
const PREVIEW: Func = Func::named("sim_referendum_preview");
const REFERENDUM: Func = Func::named("sim_referendum");
const RESHUFFLE_CHECK: Func = Func::named("sim_reshuffle_check");
const RESHUFFLE: Func = Func::named("sim_reshuffle");

/// A function of `Country` and a byte, returning a value.
macro_rules! call {
    ($b:ident, $before:ident, $arg:ident, $func:ident, $name:ident, $reference:ident) => {
        $b.case(
            $func,
            [$arg as u32, 0, 0],
            $before,
            // SAFETY: valid exclusive `Country`, `n_pending <= SIM_MAX_PENDING`; every argument is defined.
            |s| unsafe { $reference(s.country(), $arg) as u32 },
            // SAFETY: as above.
            |s| unsafe { $name(s.country(), $arg) as u32 },
        )?
    };
}

fn filled(before: &State) -> State {
    let mut s = *before;
    s.0[COUNTRY_WORDS..].fill(OUT_FILL);
    s
}

fn preview(b: &mut Bench, before: &State, id: u8) -> Outcome {
    b.case(
        PREVIEW,
        [id as u32, 0, 0],
        &filled(before),
        |s| {
            let (c, out) = s.country_and_out::<RefResult>();
            // SAFETY: valid `Country`; `out` is an aligned, writable `RefResult` outside it.
            unsafe { ref_sim_referendum_preview(c, id, out) };
            0
        },
        |s| {
            let (c, out) = s.country_and_out::<RefResult>();
            // SAFETY: as above.
            unsafe { sim_referendum_preview(c, id, out) };
            0
        },
    )
}

fn referendum(b: &mut Bench, before: &State, id: u8, with_out: bool) -> Outcome {
    b.case(
        REFERENDUM,
        [id as u32, with_out as u32, 0],
        &filled(before),
        |s| {
            let (c, out) = s.country_and_out::<RefResult>();
            let out = if with_out { out } else { core::ptr::null_mut() };
            // SAFETY: valid exclusive `Country`, `n_pending <= SIM_MAX_PENDING`; `out` is null or a writable `RefResult` outside.
            unsafe { ref_sim_referendum(c, id, out) as u32 }
        },
        |s| {
            let (c, out) = s.country_and_out::<RefResult>();
            let out = if with_out { out } else { core::ptr::null_mut() };
            // SAFETY: as above.
            unsafe { sim_referendum(c, id, out) as u32 }
        },
    )
}

/// Check, preview and both referendums.
fn on_law(b: &mut Bench, before: &State, id: u8) -> Outcome {
    call!(
        b,
        before,
        id,
        CHECK,
        sim_referendum_check,
        ref_sim_referendum_check
    );
    preview(b, before, id)?;
    referendum(b, before, id, true)?;
    referendum(b, before, id, false)
}

fn on_pm(b: &mut Bench, before: &State, pm: u8) -> Outcome {
    call!(
        b,
        before,
        pm,
        RESHUFFLE_CHECK,
        sim_reshuffle_check,
        ref_sim_reshuffle_check
    );
    call!(b, before, pm, RESHUFFLE, sim_reshuffle, ref_sim_reshuffle);
    Ok(())
}

/// A game where both actions are possible.
fn open(c: &mut Country) {
    c.status = STATUS_PLAYING;
    c.turns_per_year = 4;
    c.turn = 1;
    c.referendum_done = 0;
    c.reshuffle_year = 0;
    c.laws_adopted = Default::default();
    c.cohab = 0;
    c.n_pending = 0;
    c.cp = 15;
    c.pm = 0;
}

/// Every refusal of both actions, alone then with all the following ones (priority), and the ends of each rule.
fn refusals(b: &mut Bench, base: &State) -> Outcome {
    let open = base.restrict(open);
    let obstacles: [fn(&mut Country); 8] = [
        |c| c.status = STATUS_DESTITUE,
        |c| c.turn = 20,
        |c| c.cohab = 1,
        |c| c.referendum_done = 1,
        |c| c.reshuffle_year = 1,
        |c| c.laws_adopted.w = [u32::MAX; 2],
        |c| c.n_pending = SIM_MAX_PENDING as u8,
        |c| c.cp = 0,
    ];
    for id in [0, LOI_COUNT - 1, LOI_COUNT, u8::MAX] {
        on_law(b, &open, id)?;
        for first in 0..obstacles.len() {
            on_law(b, &open.restrict(obstacles[first]), id)?;
            let rest = open.restrict(|c| {
                for o in &obstacles[first..] {
                    o(c);
                }
            });
            on_law(b, &rest, id)?;
        }
    }
    // An unknown profile and the one in office too.
    for pm in [0, 1, PM_COUNT, u8::MAX] {
        for first in 0..obstacles.len() {
            on_pm(b, &open.restrict(obstacles[first]), pm)?;
            let rest = open.restrict(|c| {
                for o in &obstacles[first..] {
                    o(c);
                }
            });
            on_pm(b, &rest, pm)?;
        }
    }
    for cp in [
        0,
        RESHUFFLE_CP - 1,
        RESHUFFLE_CP,
        REFERENDUM_CP - 1,
        REFERENDUM_CP,
    ] {
        let before = open.restrict(|c| c.cp = cp);
        on_law(b, &before, 0)?;
        on_pm(b, &before, 1)?;
    }
    // Ends of the calendar; with 0 turns a year the mandate is over before any division.
    for turns_per_year in [0, 1, 4, 12, 51, 52, u8::MAX] {
        for turn in [0, 1, 19, 20, 59, 60, u8::MAX] {
            for reshuffle_year in [0, 1, 5, 6, u8::MAX] {
                let before = open.restrict(|c| {
                    c.turns_per_year = turns_per_year;
                    c.turn = turn;
                    c.reshuffle_year = reshuffle_year;
                });
                on_law(b, &before, 0)?;
                on_pm(b, &before, 1)?;
            }
        }
    }
    Ok(())
}

/// From each prime minister (none and opposition included) to each other, with relations at their bounds.
fn reshuffles(b: &mut Bench, base: &State) -> Outcome {
    for from in 0..=PM_OPPOSITION {
        for to in 0..=PM_OPPOSITION {
            for relation in [0, 50, 90, 99, 100, u8::MAX] {
                let before = base.restrict(|c| {
                    open(c);
                    c.pm = from;
                    c.relation = [relation; _];
                });
                on_pm(b, &before, to)?;
            }
        }
    }
    Ok(())
}

/// Every law, with the people for, against and undecided (where the noise decides).
fn votes(b: &mut Bench, base: &State) -> Outcome {
    for id in 0..LOI_COUNT {
        for opinion in [0, 400, 450, 500, 1000] {
            for seed in [1, 0x1234_5678, 0x9ABC_DEF0] {
                let before = base.restrict(|c| {
                    open(c);
                    c.opinion = [opinion; _];
                    c.rng.state = seed;
                });
                preview(b, &before, id)?;
                referendum(b, &before, id, seed & 1 != 0)?;
            }
        }
    }
    Ok(())
}

pub fn run(b: &mut Bench) -> Outcome {
    for before in &bound_states() {
        for id in 0..=u8::MAX {
            on_law(b, before, id)?;
            on_pm(b, before, id)?;
        }
    }
    let mut sw = Sweep(0xBCDE_F135);
    let base = sw.game_state();
    refusals(b, &base)?;
    reshuffles(b, &base)?;
    votes(b, &base)?;
    for i in 0..RANDOM_CASES {
        let mut before = sw.game_state();
        let r = sw.next();
        let c = before.country();
        // Half of the states where an action has a chance: without this, the mandate is mostly over.
        if r & 1 != 0 {
            c.status = STATUS_PLAYING;
            c.turn %= 5 * c.turns_per_year.min(51);
            c.referendum_done = 0;
            c.laws_adopted = Default::default();
            c.cp = REFERENDUM_CP + (r >> 4) as u8 % 10;
        }
        // Mostly the laws and four unknown ids, sometimes any byte.
        let id = if r >> 28 == 0 {
            (r >> 8) as u8
        } else {
            sw.below(44) as u8
        };
        // 0-7: the profiles, none, opposition and unknown ones.
        let pm = (r >> 16) as u8 & 7;
        let state = &before;
        call!(
            b,
            state,
            id,
            CHECK,
            sim_referendum_check,
            ref_sim_referendum_check
        );
        preview(b, &before, id)?;
        referendum(b, &before, id, i & 1 == 0)?;
        on_pm(b, &before, pm)?;
    }
    Ok(())
}
