//! Cases of `laws`. Each side has its own `law_defs`: entries are compared byte by byte and `law_get` by its offset
//! from the start of its table. The `LawDef` of `law_delay_turns` and `law_cost`, the law found by `law_get` and the
//! ids of `law_process_pending` are in the output area of the state.

use super::{OUT_FILL, Outcome, Sweep, bound_states};
use crate::{Bench, COUNTRY_WORDS, Func, RANDOM_CASES, State};
use mp_core::laws::{LOI_COUNT, LOI_IS, LOI_POLICE, LOI_SMIC, LawDef};
use mp_core::sim_state::{
    Country, PM_REFORMATEUR, PendingLaw, SIM_MAX_PENDING, STATUS_DESTITUE, STATUS_PLAYING,
};

const LAWS: usize = LOI_COUNT as usize;

// The address of `law_get` is declared as an integer: GCC reads a pointer in d0 (see `mp-ffi`).
sides! {
    law_get / ref_law_get(id: u8) -> usize;
    law_delay_turns / ref_law_delay_turns(c: *const Country, law: *const LawDef) -> u8;
    law_cost / ref_law_cost(c: *const Country, law: *const LawDef) -> u8;
    law_is_adopted / ref_law_is_adopted(c: *const Country, id: u8) -> u8;
    law_pending_turns / ref_law_pending_turns(c: *const Country, id: u8) -> u8;
    law_can_propose / ref_law_can_propose(c: *const Country, id: u8) -> u8;
    law_process_pending / ref_law_process_pending(c: *mut Country, out: *mut u8) -> u8;
}

unsafe extern "C" {
    static law_defs: [LawDef; LAWS];
    static ref_law_defs: [LawDef; LAWS];
}

const LAW_TABLE: Func = Func::named("law_defs");
const GET: Func = Func::named("law_get");
const DELAY_TURNS: Func = Func::named("law_delay_turns");
const COST: Func = Func::named("law_cost");
const IS_ADOPTED: Func = Func::named("law_is_adopted");
const PENDING_TURNS: Func = Func::named("law_pending_turns");
const CAN_PROPOSE: Func = Func::named("law_can_propose");
const PROCESS_PENDING: Func = Func::named("law_process_pending");

/// Writes the law to the output area of the state.
fn put(s: &mut State, law: &LawDef) {
    let (_, out) = s.country_and_out::<LawDef>();
    // SAFETY: `out` is an aligned, exclusively borrowed place for a `LawDef`.
    unsafe { out.write(*law) };
}

/// Offset of the law in its table, -1 for a null address; the law read there goes to the output area.
fn found(s: &mut State, address: usize, table: *const LawDef) -> u32 {
    if address == 0 {
        return u32::MAX;
    }
    // SAFETY: a non null answer of `law_get` is the address of a `LawDef` of its table.
    put(s, unsafe { &*core::ptr::with_exposed_provenance(address) });
    address.wrapping_sub(table.addr()) as u32
}

fn get(b: &mut Bench, before: &State, id: u8) -> Outcome {
    b.case(
        GET,
        [id as u32, 0, 0],
        before,
        |s| {
            // SAFETY: no pointer argument, defined for every id; only the address of the table is taken.
            let (address, table) = unsafe { (ref_law_get(id), (&raw const ref_law_defs).cast()) };
            found(s, address, table)
        },
        |s| {
            // SAFETY: as above.
            let (address, table) = unsafe { (law_get(id), (&raw const law_defs).cast()) };
            found(s, address, table)
        },
    )
}

/// `law_delay_turns` and `law_cost`, the law being in the output area of `before`.
fn delay_cost(b: &mut Bench, before: &State, law: &LawDef) -> Outcome {
    let mut before = *before;
    put(&mut before, law);
    let args = [law.cost as u32, law.delay_q as u32, law.id as u32];
    b.case(
        DELAY_TURNS,
        args,
        &before,
        |s| {
            let (c, law) = s.country_and_out::<LawDef>();
            // SAFETY: valid `Country` and `LawDef` (bytes only).
            unsafe { ref_law_delay_turns(c, law) as u32 }
        },
        |s| {
            let (c, law) = s.country_and_out::<LawDef>();
            // SAFETY: as above.
            unsafe { law_delay_turns(c, law) as u32 }
        },
    )?;
    b.case(
        COST,
        args,
        &before,
        |s| {
            let (c, law) = s.country_and_out::<LawDef>();
            // SAFETY: valid `Country` and `LawDef`.
            unsafe { ref_law_cost(c, law) as u32 }
        },
        |s| {
            let (c, law) = s.country_and_out::<LawDef>();
            // SAFETY: as above.
            unsafe { law_cost(c, law) as u32 }
        },
    )
}

/// A query on `Country` and a law id.
macro_rules! query {
    ($b:ident, $before:ident, $id:ident, $func:ident, $name:ident, $reference:ident) => {
        $b.case(
            $func,
            [$id as u32, 0, 0],
            $before,
            // SAFETY: valid `Country`, `n_pending <= SIM_MAX_PENDING`; every id is defined.
            |s| unsafe { $reference(s.country(), $id) as u32 },
            // SAFETY: as above.
            |s| unsafe { $name(s.country(), $id) as u32 },
        )?
    };
}

fn queries(b: &mut Bench, before: &State, id: u8) -> Outcome {
    query!(
        b,
        before,
        id,
        IS_ADOPTED,
        law_is_adopted,
        ref_law_is_adopted
    );
    query!(
        b,
        before,
        id,
        PENDING_TURNS,
        law_pending_turns,
        ref_law_pending_turns
    );
    query!(
        b,
        before,
        id,
        CAN_PROPOSE,
        law_can_propose,
        ref_law_can_propose
    );
    Ok(())
}

/// The whole output area is compared: the bytes of `out` beyond the answer must keep their filling.
fn process(b: &mut Bench, before: &State) -> Outcome {
    let mut before = *before;
    before.0[COUNTRY_WORDS..].fill(OUT_FILL);
    let n = before.country().n_pending;
    b.case(
        PROCESS_PENDING,
        [n as u32, 0, 0],
        &before,
        |s| {
            let (c, out) = s.country_and_out::<[u8; SIM_MAX_PENDING]>();
            // SAFETY: valid exclusive `Country`, `n_pending <= SIM_MAX_PENDING`; `out` has that many bytes outside it.
            unsafe { ref_law_process_pending(c, out.cast()) as u32 }
        },
        |s| {
            let (c, out) = s.country_and_out::<[u8; SIM_MAX_PENDING]>();
            // SAFETY: as above.
            unsafe { law_process_pending(c, out.cast()) as u32 }
        },
    )
}

/// A game where the first law can be proposed.
fn open(c: &mut Country) {
    c.status = STATUS_PLAYING;
    c.laws_adopted = Default::default();
    c.cohab = 0;
    c.cp = 15;
    c.n_pending = 0;
}

/// The seven answers of `law_can_propose`, and their priority: each obstacle alone, then all of them.
fn answers(b: &mut Bench, base: &State) -> Outcome {
    let open = base.restrict(open);
    let obstacles: [fn(&mut Country); 6] = [
        |c| c.status = STATUS_DESTITUE,
        |c| c.laws_adopted.w = [u32::MAX; 2],
        |c| c.cohab = 1,
        |c| c.cp = 0,
        |c| c.n_pending = SIM_MAX_PENDING as u8,
        |c| c.pm = PM_REFORMATEUR,
    ];
    for id in [LOI_SMIC, LOI_IS, LOI_POLICE, LOI_COUNT, u8::MAX] {
        queries(b, &open, id)?;
        for first in 0..obstacles.len() {
            queries(b, &open.restrict(obstacles[first]), id)?;
            let rest = open.restrict(|c| {
                for o in &obstacles[first..] {
                    o(c);
                }
            });
            queries(b, &rest, id)?;
        }
        // Just enough political capital, and one point less.
        for cp in 0..=7 {
            for pm in [0, PM_REFORMATEUR] {
                let before = open.restrict(|c| {
                    c.cp = cp;
                    c.pm = pm;
                });
                queries(b, &before, id)?;
            }
        }
    }
    Ok(())
}

/// Made-up laws: the ends of `cost` and `delay_q`, every turn length (256 turns give 0 once cut to `u8`).
fn made_up(b: &mut Bench, base: &State) -> Outcome {
    let mut law = LawDef::default();
    for cost in [0, 1, 2, u8::MAX] {
        for pm in [0, PM_REFORMATEUR, u8::MAX] {
            law.cost = cost;
            delay_cost(b, &base.restrict(|c| c.pm = pm), &law)?;
        }
    }
    for delay_q in [0, 1, 2, 63, 64, 127, 128, u8::MAX] {
        law.delay_q = delay_q;
        for turns_per_year in 0..=u8::MAX {
            delay_cost(
                b,
                &base.restrict(|c| c.turns_per_year = turns_per_year),
                &law,
            )?;
        }
    }
    Ok(())
}

/// Queues of 0 to 8 laws, delays 0, 1, 2 and 255, every law and unknown ones.
fn queues(b: &mut Bench, base: &State) -> Outcome {
    for n in 0..=SIM_MAX_PENDING as u8 {
        for turns_left in [0, 1, 2, u8::MAX] {
            let before = base.restrict(|c| {
                c.n_pending = n;
                for (i, p) in c.pending.iter_mut().enumerate() {
                    *p = PendingLaw {
                        law: i as u8,
                        turns_left,
                    };
                }
            });
            process(b, &before)?;
        }
    }
    for id in (0..=LOI_COUNT).chain([127, 128, 255]) {
        let before = base.restrict(|c| {
            c.n_pending = 3;
            for (i, p) in c.pending.iter_mut().enumerate() {
                *p = PendingLaw {
                    law: id,
                    // The middle one stays.
                    turns_left: 1 + (i as u8 & 1),
                };
            }
        });
        process(b, &before)?;
    }
    Ok(())
}

pub fn run(b: &mut Bench) -> Outcome {
    for i in 0..LAWS {
        b.case(
            LAW_TABLE,
            [i as u32, 0, 0],
            &State::ZERO,
            |s| {
                // SAFETY: constant table of LOI_COUNT laws, never written.
                put(s, unsafe { &ref_law_defs[i] });
                0
            },
            |s| {
                // SAFETY: as above.
                put(s, unsafe { &law_defs[i] });
                0
            },
        )?;
    }
    for id in 0..=u8::MAX {
        get(b, &State::ZERO, id)?;
    }
    for before in &bound_states() {
        for id in 0..=u8::MAX {
            queries(b, before, id)?;
        }
        for id in 0..LOI_COUNT {
            // SAFETY: constant table of LOI_COUNT laws, never written.
            delay_cost(b, before, unsafe { &ref_law_defs[id as usize] })?;
        }
        process(b, before)?;
    }
    let mut sw = Sweep(0x9ABC_DEF1);
    let base = sw.game_state();
    answers(b, &base)?;
    made_up(b, &base)?;
    queues(b, &base)?;
    for i in 0..RANDOM_CASES {
        let mut before = sw.game_state();
        let r = sw.next();
        // Half of the states without any adopted law, else one answer out of two is "already adopted".
        if r & 1 != 0 {
            before.country().laws_adopted = Default::default();
        }
        // Mostly the laws and four unknown ids, sometimes any byte.
        let id = if r >> 28 == 0 {
            (r >> 8) as u8
        } else {
            sw.below(44) as u8
        };
        get(b, &before, id)?;
        // A real law and one of any bytes in turn.
        if i & 1 == 0 {
            // SAFETY: constant table of LOI_COUNT laws, never written.
            delay_cost(b, &before, unsafe { &ref_law_defs[id as usize % LAWS] })?;
        } else {
            let law = LawDef {
                id,
                cost: (r >> 4) as u8 & 15,
                delay_q: (r >> 16) as u8,
                ..LawDef::default()
            };
            delay_cost(b, &before, &law)?;
        }
        queries(b, &before, id)?;
        process(b, &before)?;
    }
    Ok(())
}
