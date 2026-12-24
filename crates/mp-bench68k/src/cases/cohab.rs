//! Cases of `cohab`. Every state has `cohab_group < GRP_COUNT` and `n_pending <= SIM_MAX_PENDING` (see `mod.rs`).

use super::{Outcome, Sweep, bound_states};
use crate::{Bench, Func, RANDOM_CASES, State};
use mp_core::laws::LOI_COUNT;
use mp_core::sim_state::{Country, GRP_COUNT, PM_NONE, SIM_MAX_PENDING, STATUS_PLAYING};

sides! {
    sim_cohabitation / ref_sim_cohabitation(c: *const Country) -> u8;
    sim_law_sovereign / ref_sim_law_sovereign(law_id: u8) -> u8;
    sim_cohab_camp / ref_sim_cohab_camp(c: *const Country) -> u8;
    sim_cohab_next_law / ref_sim_cohab_next_law(c: *const Country) -> u8;
    cohab_start / ref_cohab_start(c: *mut Country);
    cohab_end / ref_cohab_end(c: *mut Country);
    cohab_government_quarter / ref_cohab_government_quarter(c: *mut Country) -> u8;
}

const COHABITATION: Func = Func::named("sim_cohabitation");
const SOVEREIGN: Func = Func::named("sim_law_sovereign");
const CAMP: Func = Func::named("sim_cohab_camp");
const NEXT_LAW: Func = Func::named("sim_cohab_next_law");
const START: Func = Func::named("cohab_start");
const END: Func = Func::named("cohab_end");
const QUARTER: Func = Func::named("cohab_government_quarter");

fn sovereign(b: &mut Bench, id: u8) -> Outcome {
    b.case(
        SOVEREIGN,
        [id as u32, 0, 0],
        &State::ZERO,
        // SAFETY: no pointer, defined for every id.
        |_| unsafe { ref_sim_law_sovereign(id) as u32 },
        // SAFETY: as above.
        |_| unsafe { sim_law_sovereign(id) as u32 },
    )
}

/// A function of `Country` alone, returning a value.
macro_rules! call {
    ($b:ident, $before:ident, $func:ident, $name:ident, $reference:ident) => {
        $b.case(
            $func,
            [0; 3],
            $before,
            // SAFETY: valid exclusive `Country`, `cohab_group < GRP_COUNT`, `n_pending <= SIM_MAX_PENDING`.
            |s| unsafe { $reference(s.country()) as u32 },
            // SAFETY: as above.
            |s| unsafe { $name(s.country()) as u32 },
        )?
    };
}

fn queries(b: &mut Bench, before: &State) -> Outcome {
    call!(
        b,
        before,
        COHABITATION,
        sim_cohabitation,
        ref_sim_cohabitation
    );
    call!(b, before, CAMP, sim_cohab_camp, ref_sim_cohab_camp);
    call!(
        b,
        before,
        NEXT_LAW,
        sim_cohab_next_law,
        ref_sim_cohab_next_law
    );
    Ok(())
}

fn start(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        START,
        [0; 3],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`.
            unsafe { ref_cohab_start(s.country()) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { cohab_start(s.country()) };
            0
        },
    )
}

fn end(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        END,
        [0; 3],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`.
            unsafe { ref_cohab_end(s.country()) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { cohab_end(s.country()) };
            0
        },
    )
}

fn quarter(b: &mut Bench, before: &State) -> Outcome {
    call!(
        b,
        before,
        QUARTER,
        cohab_government_quarter,
        ref_cohab_government_quarter
    );
    Ok(())
}

/// The state after `cohab_start` or `cohab_end` of the reference.
fn then(before: &State, step: unsafe extern "C" fn(*mut Country)) -> State {
    // SAFETY: valid exclusive `Country`.
    before.restrict(|c| unsafe { step(c) })
}

/// A running cohabitation with an empty queue and no adopted law.
fn governing(c: &mut Country) {
    c.status = STATUS_PLAYING;
    c.cohab = 1;
    c.laws_adopted = Default::default();
    c.n_pending = 0;
}

/// For every government group: no law adopted, all of them, all but one, and a queue full or nearly.
fn choices(b: &mut Bench, base: &State) -> Outcome {
    for group in 0..GRP_COUNT {
        let before = base.restrict(|c| {
            governing(c);
            c.cohab_group = group;
        });
        queries(b, &before)?;
        let all = before.restrict(|c| c.laws_adopted.w = [u32::MAX; 2]);
        queries(b, &all)?;
        quarter(b, &all)?;
        for n in [SIM_MAX_PENDING as u8 - 1, SIM_MAX_PENDING as u8] {
            let queued = before.restrict(|c| c.n_pending = n);
            queries(b, &queued)?;
            for seed in 1..=8 {
                quarter(b, &queued.restrict(|c| c.rng.state = seed * 0x1234_5679))?;
            }
        }
        for id in 0..LOI_COUNT {
            let only = all.restrict(|c| c.laws_adopted.w[(id >> 5) as usize] &= !(1 << (id & 31)));
            queries(b, &only)?;
            for seed in [1, 0x9ABC_DEF0] {
                quarter(b, &only.restrict(|c| c.rng.state = seed))?;
            }
        }
    }
    Ok(())
}

/// Ties of seats for every player group, counters at their end, repeated start and end.
fn starts(b: &mut Bench, base: &State) -> Outcome {
    for player_group in (0..=GRP_COUNT).chain([7, u8::MAX]) {
        for seats in [
            [0; 5],
            [100; 5],
            [u16::MAX; 5],
            [1, 2, 2, 2, 2],
            [2, 2, 1, 2, 2],
            [3, 1, 3, 1, 3],
            [1, 3, 1, 3, 1],
        ] {
            for count in [0, 254, u8::MAX] {
                let before = base.restrict(|c| {
                    c.cohab = 0;
                    c.player_group = player_group;
                    c.seats = seats;
                    c.cohabitations = count;
                    c.gov_laws = count;
                });
                start(b, &before)?;
                end(b, &before)?;
                let started = then(&before, ref_cohab_start);
                start(b, &started)?;
                end(b, &started)?;
                let ended = then(&started, ref_cohab_end);
                end(b, &ended)?;
                start(b, &ended)?;
            }
        }
    }
    for count in [254, u8::MAX] {
        for seed in 1..=16 {
            let before = base.restrict(|c| {
                governing(c);
                c.gov_laws = count;
                c.pm_prev = PM_NONE;
                c.rng.state = seed * 0x0F1E_2D3D;
            });
            quarter(b, &before)?;
        }
    }
    Ok(())
}

pub fn run(b: &mut Bench) -> Outcome {
    for id in 0..=u8::MAX {
        sovereign(b, id)?;
    }
    for before in &bound_states() {
        queries(b, before)?;
        start(b, before)?;
        end(b, before)?;
        quarter(b, before)?;
    }
    let mut sw = Sweep(0xABCD_EF13);
    let base = sw.game_state();
    for cohab in 0..=u8::MAX {
        for group in 0..GRP_COUNT {
            queries(
                b,
                &base.restrict(|c| {
                    c.cohab = cohab;
                    c.cohab_group = group;
                }),
            )?;
        }
    }
    choices(b, &base)?;
    starts(b, &base)?;
    for _ in 0..RANDOM_CASES {
        let mut before = sw.game_state();
        let r = sw.next();
        let c = before.country();
        // Half of the states without any adopted law, and half in cohabitation in a running game.
        if r & 1 != 0 {
            c.laws_adopted = Default::default();
        }
        if r & 2 != 0 {
            c.cohab = 1;
            c.status = STATUS_PLAYING;
        }
        sovereign(b, (r >> 8) as u8)?;
        queries(b, &before)?;
        start(b, &before)?;
        end(b, &before)?;
        quarter(b, &before)?;
    }
    Ok(())
}
