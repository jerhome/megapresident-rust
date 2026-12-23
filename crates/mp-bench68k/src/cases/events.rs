//! Cases of `events`. `event_defs` is not renamed: both sides read the same C table (events_data.c), so `event_get`
//! gives the same address on both.

use super::{Outcome, Sweep, bound_states};
use crate::{Bench, Func, RANDOM_CASES, State};
use mp_core::events::{
    EVENT_CAPACITY, EVO_LE, EVO_LT, EVT_COUNT, EVV_CHOMAGE, EVV_CP, EVV_CROISSANCE, EVV_DEFIANCE,
    EVV_DETTE, EVV_NONE, EVV_POPULARITE, EVV_SCANDALE, EVV_SECURITE, EVV_TENSION, EventDef,
    EventDefs,
};
use mp_core::sim_state::{
    Country, JAUGE_DEFIANCE, JAUGE_SCANDALE, JAUGE_TENSION, PIL_ECOLOGIE, PIL_ECONOMIE,
    PIL_SECURITE, PIL_SOCIAL, PIL_TECHNOLOGIE,
};

// The addresses are declared as integers: GCC reads a pointer in d0 (see `mp-ffi`).
sides! {
    event_get / ref_event_get(id: u8) -> usize;
    events_done_get / ref_events_done_get(c: *const Country, id: u8) -> u8;
    events_done_set / ref_events_done_set(c: *mut Country, id: u8);
    events_var_value / ref_events_var_value(c: *const Country, var: u8) -> i16;
    events_cond_ok / ref_events_cond_ok(c: *const Country, e: *const EventDef) -> u8;
    events_eligible / ref_events_eligible(c: *const Country, id: u8) -> u8;
    events_chance_pct / ref_events_chance_pct(c: *const Country) -> u8;
    events_draw / ref_events_draw(c: *mut Country) -> i16;
    events_choose / ref_events_choose(c: *mut Country, event_id: u8, choice: u8) -> u8;
}

unsafe extern "C" {
    static event_defs: EventDefs;
}

const GET: Func = Func::named("event_get");
const DONE_GET: Func = Func::named("events_done_get");
const DONE_SET: Func = Func::named("events_done_set");
const VAR_VALUE: Func = Func::named("events_var_value");
const COND_OK: Func = Func::named("events_cond_ok");
const ELIGIBLE: Func = Func::named("events_eligible");
const CHANCE_PCT: Func = Func::named("events_chance_pct");
const DRAW: Func = Func::named("events_draw");
const CHOOSE: Func = Func::named("events_choose");

fn get(b: &mut Bench, id: u8) -> Outcome {
    b.case(
        GET,
        [id as u32, 0, 0],
        &State::ZERO,
        // SAFETY: no pointer argument, defined for every id.
        |_| unsafe { ref_event_get(id) as u32 },
        // SAFETY: as above.
        |_| unsafe { event_get(id) as u32 },
    )
}

/// `id < EVENT_CAPACITY`: above, the C shifts by 32 or more.
fn done(b: &mut Bench, before: &State, id: u8) -> Outcome {
    b.case(
        DONE_GET,
        [id as u32, 0, 0],
        before,
        // SAFETY: valid `Country`, `id < EVENT_CAPACITY`.
        |s| unsafe { ref_events_done_get(s.country(), id) as u32 },
        // SAFETY: as above.
        |s| unsafe { events_done_get(s.country(), id) as u32 },
    )?;
    b.case(
        DONE_SET,
        [id as u32, 0, 0],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`, `id < EVENT_CAPACITY`.
            unsafe { ref_events_done_set(s.country(), id) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { events_done_set(s.country(), id) };
            0
        },
    )
}

fn var_value(b: &mut Bench, before: &State, var: u8) -> Outcome {
    b.case(
        VAR_VALUE,
        [var as u32, 0, 0],
        before,
        // SAFETY: valid `Country`; an unknown variable is defined (0).
        |s| unsafe { ref_events_var_value(s.country(), var) as u32 },
        // SAFETY: as above.
        |s| unsafe { events_var_value(s.country(), var) as u32 },
    )
}

fn cond_ok(b: &mut Bench, before: &State, e: &EventDef) -> Outcome {
    b.case(
        COND_OK,
        [e.cond.var as u32, e.cond.op as u32, e.cond.value as u32],
        before,
        // SAFETY: valid `Country` and `EventDef`.
        |s| unsafe { ref_events_cond_ok(s.country(), e) as u32 },
        // SAFETY: as above.
        |s| unsafe { events_cond_ok(s.country(), e) as u32 },
    )
}

/// The value of `var` in this state, according to the reference.
fn value_of(before: &State, var: u8) -> i16 {
    let mut s = *before;
    // SAFETY: valid `Country`.
    unsafe { ref_events_var_value(s.country(), var) }
}

fn eligible(b: &mut Bench, before: &State, id: u8) -> Outcome {
    b.case(
        ELIGIBLE,
        [id as u32, 0, 0],
        before,
        // SAFETY: valid `Country`; an unknown id is defined (0).
        |s| unsafe { ref_events_eligible(s.country(), id) as u32 },
        // SAFETY: as above.
        |s| unsafe { events_eligible(s.country(), id) as u32 },
    )
}

fn chance_pct(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        CHANCE_PCT,
        [0; 3],
        before,
        // SAFETY: valid `Country`; `turns_per_year == 0` is defined.
        |s| unsafe { ref_events_chance_pct(s.country()) as u32 },
        // SAFETY: as above.
        |s| unsafe { events_chance_pct(s.country()) as u32 },
    )
}

fn draw(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        DRAW,
        [0; 3],
        before,
        // SAFETY: valid exclusive `Country`.
        |s| unsafe { ref_events_draw(s.country()) as u32 },
        // SAFETY: as above.
        |s| unsafe { events_draw(s.country()) as u32 },
    )
}

fn choose(b: &mut Bench, before: &State, id: u8, choice: u8) -> Outcome {
    b.case(
        CHOOSE,
        [id as u32, choice as u32, 0],
        before,
        // SAFETY: valid exclusive `Country`; unknown ids and choices are defined (0).
        |s| unsafe { ref_events_choose(s.country(), id, choice) as u32 },
        // SAFETY: as above.
        |s| unsafe { events_choose(s.country(), id, choice) as u32 },
    )
}

/// A game where no condition of the table holds and every event is already drawn: nothing is eligible.
fn quiet(c: &mut Country) {
    c.gauges = [0; _];
    c.cp = 8;
    c.opinion = [600; _];
    c.unemployment = 500;
    c.debt = 500;
    c.growth = 200;
    c.pillars = [500; _];
    c.pillars[PIL_TECHNOLOGIE as usize] = 420;
    c.turn = 1;
    c.turns_per_year = 4;
    c.last_event = 0;
    c.events_done = u32::MAX;
    c.events_done_hi = u32::MAX;
}

/// Writes the variable of a condition.
fn set_var(c: &mut Country, var: u8, value: i16) {
    match var {
        EVV_TENSION => c.gauges[JAUGE_TENSION as usize] = value as u8,
        EVV_SCANDALE => c.gauges[JAUGE_SCANDALE as usize] = value as u8,
        EVV_DEFIANCE => c.gauges[JAUGE_DEFIANCE as usize] = value as u8,
        EVV_CP => c.cp = value as u8,
        EVV_POPULARITE => c.opinion = [value; _],
        EVV_CHOMAGE => c.unemployment = value,
        EVV_DETTE => c.debt = value,
        EVV_CROISSANCE => c.growth = value,
        EVV_NONE => {}
        _ if var <= EVV_SECURITE => {
            const PILLARS: [u8; 5] = [
                PIL_SOCIAL,
                PIL_ECONOMIE,
                PIL_TECHNOLOGIE,
                PIL_ECOLOGIE,
                PIL_SECURITE,
            ];
            c.pillars[PILLARS[(var - EVV_CROISSANCE - 1) as usize] as usize] = value;
        }
        _ => {}
    }
}

/// Every id is made eligible in turn in the [`quiet`] state, then drawn.
fn draw_each_event(b: &mut Bench, base: &State) -> Outcome {
    let silent = base.restrict(quiet);
    draw(b, &silent)?;
    for id in 0..EVT_COUNT {
        // SAFETY: constant table of EVT_COUNT events, never written.
        let cond = unsafe { event_defs[id as usize].cond };
        let before = silent.restrict(|c| {
            if cond.var == EVV_NONE {
                if id < 32 {
                    c.events_done &= !(1 << id);
                } else {
                    c.events_done_hi &= !(1 << (id - 32));
                }
            } else {
                let past = if cond.op == EVO_LT || cond.op == EVO_LE {
                    -1
                } else {
                    1
                };
                set_var(c, cond.var, cond.value + past);
            }
        });
        for seed in [1, 0x1234_5678, 0x9ABC_DEF0, u32::MAX] {
            draw(b, &before.restrict(|c| c.rng.state = seed))?;
        }
    }
    Ok(())
}

fn conditions(b: &mut Bench, before: &State, def: &mut EventDef) -> Outcome {
    // Every variable with the known operators and two unknown ones, then every operator with the known variables:
    // the full product (65 536 pairs) would take the module past its time on the 68000.
    for var in 0..=u8::MAX {
        let value = value_of(before, var);
        for op in 0..=u8::MAX {
            if var > EVV_SECURITE + 1 && op > EVO_LE + 1 && op != u8::MAX {
                continue;
            }
            for delta in [-1, 0, 1] {
                def.cond.var = var;
                def.cond.op = op;
                def.cond.value = value.wrapping_add(delta);
                cond_ok(b, before, def)?;
            }
        }
    }
    Ok(())
}

pub fn run(b: &mut Bench) -> Outcome {
    for id in 0..=u8::MAX {
        get(b, id)?;
    }
    let mut def = EventDef::default();
    for before in &bound_states() {
        for id in 0..EVENT_CAPACITY {
            done(b, before, id)?;
        }
        for var in 0..=u8::MAX {
            var_value(b, before, var)?;
        }
        for value in [i16::MIN, -1, 0, 1, i16::MAX] {
            for op in [0, 1, 2, 3, u8::MAX] {
                def.cond.var = EVV_DETTE;
                def.cond.op = op;
                def.cond.value = value;
                cond_ok(b, before, &def)?;
            }
        }
        chance_pct(b, before)?;
        draw(b, before)?;
        for id in (0..=EVT_COUNT).chain([127, 128, 255]) {
            eligible(b, before, id)?;
            for choice in [0, 1, 2, 3, u8::MAX] {
                choose(b, before, id, choice)?;
            }
        }
    }
    let mut sw = Sweep(0x89AB_CDEF);
    let base = sw.game_state();
    conditions(b, &base, &mut def)?;
    for turns_per_year in 0..=u8::MAX {
        let before = base.restrict(|c| {
            c.turns_per_year = turns_per_year;
            c.turn = 1;
        });
        chance_pct(b, &before)?;
        draw(b, &before)?;
    }
    draw(b, &base.restrict(|c| c.turn = 0))?;
    // The previous event and the "already drawn" bit, for every id.
    let silent = base.restrict(quiet);
    for id in 0..=EVT_COUNT {
        eligible(b, &silent, id)?;
        eligible(b, &silent.restrict(|c| c.last_event = id + 1), id)?;
        eligible(b, &silent.restrict(|c| c.events_done = 0), id)?;
        eligible(b, &silent.restrict(|c| c.events_done_hi = 0), id)?;
    }
    draw_each_event(b, &base)?;
    for i in 0..RANDOM_CASES {
        let mut before = sw.game_state();
        let r = sw.next();
        // `turns_per_year == 0` one time out of sixteen.
        if r & 15 == 0 {
            before.country().turns_per_year = 0;
        }
        // Mostly known ids (0-53), sometimes any byte.
        let id = if r >> 28 == 0 {
            (r >> 8) as u8
        } else {
            sw.below(54) as u8
        };
        get(b, (r >> 16) as u8)?;
        done(b, &before, (r >> 4) as u8 % EVENT_CAPACITY)?;
        // 0-15: the variables and two unknown ones.
        var_value(b, &before, (r >> 12) as u8 & 15)?;
        // A real event and a made-up one in turn.
        if i & 1 == 0 {
            // SAFETY: constant table of EVT_COUNT events, never written.
            cond_ok(b, &before, unsafe {
                &event_defs[id as usize % EVT_COUNT as usize]
            })?;
        } else {
            def.cond.var = (r >> 12) as u8 & 15;
            def.cond.op = (r >> 20) as u8 & 3;
            let delta = sw.below(3) as i16 - 1;
            def.cond.value = value_of(&before, def.cond.var).wrapping_add(delta);
            cond_ok(b, &before, &def)?;
        }
        eligible(b, &before, id)?;
        chance_pct(b, &before)?;
        draw(b, &before)?;
        // 0-3: the three choices and an invalid one.
        choose(b, &before, id, (r >> 24) as u8 & 3)?;
    }
    Ok(())
}
