//! Cases of `senate`. The `before` of `sim_senate_renew` is in the output area of the state.

use super::{OUT_FILL, Outcome, Sweep, bound_states};
use crate::{Bench, COUNTRY_WORDS, Func, RANDOM_CASES, State};
use mp_core::sim_state::{Country, GRP_COUNT};

sides! {
    sim_senate_init / ref_sim_senate_init(c: *mut Country);
    sim_senate_bloc_seats / ref_sim_senate_bloc_seats(c: *const Country) -> u16;
    sim_senate_has_majority / ref_sim_senate_has_majority(c: *const Country) -> u8;
    sim_senate_support_seats / ref_sim_senate_support_seats(c: *const Country) -> u16;
    sim_impeach_senate_votes / ref_sim_impeach_senate_votes(c: *const Country) -> u16;
    sim_impeach_would_pass / ref_sim_impeach_would_pass(c: *const Country) -> u8;
    sim_senate_renewal_due / ref_sim_senate_renewal_due(c: *const Country) -> u8;
    sim_senate_renewal_in / ref_sim_senate_renewal_in(c: *const Country) -> u8;
    sim_senate_renew / ref_sim_senate_renew(c: *mut Country, before: *mut u16);
}

const INIT: Func = Func::named("sim_senate_init");
const BLOC_SEATS: Func = Func::named("sim_senate_bloc_seats");
const HAS_MAJORITY: Func = Func::named("sim_senate_has_majority");
const SUPPORT_SEATS: Func = Func::named("sim_senate_support_seats");
const IMPEACH_VOTES: Func = Func::named("sim_impeach_senate_votes");
const WOULD_PASS: Func = Func::named("sim_impeach_would_pass");
const RENEWAL_DUE: Func = Func::named("sim_senate_renewal_due");
const RENEWAL_IN: Func = Func::named("sim_senate_renewal_in");
const RENEW: Func = Func::named("sim_senate_renew");

/// Most seats of a group for which `sim_senate_renew` is defined: above, `w * total` of `distribute` can overflow
/// its `s32` (weight above 32 768, total up to 65 535).
const SEATS_MAX: u16 = 12_800;

/// Where the C is defined. `turns_per_year != 0` is already true of every state.
fn domain(c: &mut Country) {
    for v in &mut c.senate {
        if *v > SEATS_MAX {
            *v %= SEATS_MAX + 1;
        }
    }
}

fn init(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        INIT,
        [0; 3],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`.
            unsafe { ref_sim_senate_init(s.country()) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { sim_senate_init(s.country()) };
            0
        },
    )
}

/// A function of `Country` alone, returning a value.
macro_rules! query {
    ($b:ident, $before:ident, $func:ident, $name:ident, $reference:ident) => {
        $b.case(
            $func,
            [0; 3],
            $before,
            // SAFETY: valid `Country`, `turns_per_year != 0`.
            |s| unsafe { $reference(s.country()) as u32 },
            // SAFETY: as above.
            |s| unsafe { $name(s.country()) as u32 },
        )?
    };
}

fn queries(b: &mut Bench, before: &State) -> Outcome {
    query!(
        b,
        before,
        BLOC_SEATS,
        sim_senate_bloc_seats,
        ref_sim_senate_bloc_seats
    );
    query!(
        b,
        before,
        HAS_MAJORITY,
        sim_senate_has_majority,
        ref_sim_senate_has_majority
    );
    query!(
        b,
        before,
        SUPPORT_SEATS,
        sim_senate_support_seats,
        ref_sim_senate_support_seats
    );
    query!(
        b,
        before,
        IMPEACH_VOTES,
        sim_impeach_senate_votes,
        ref_sim_impeach_senate_votes
    );
    query!(
        b,
        before,
        WOULD_PASS,
        sim_impeach_would_pass,
        ref_sim_impeach_would_pass
    );
    query!(
        b,
        before,
        RENEWAL_DUE,
        sim_senate_renewal_due,
        ref_sim_senate_renewal_due
    );
    query!(
        b,
        before,
        RENEWAL_IN,
        sim_senate_renewal_in,
        ref_sim_senate_renewal_in
    );
    Ok(())
}

/// `c.rng`, which must not move, is compared with the rest of the state.
fn renew(b: &mut Bench, before: &State, with_before: bool) -> Outcome {
    b.case(
        RENEW,
        [with_before as u32, 0, 0],
        before,
        |s| {
            let (c, out) = s.country_and_out::<[u16; GRP_COUNT as usize]>();
            let out = if with_before {
                out.cast()
            } else {
                core::ptr::null_mut()
            };
            // SAFETY: valid exclusive `Country` in `domain`; `out` is null or `GRP_COUNT` writable `u16` outside it.
            unsafe { ref_sim_senate_renew(c, out) };
            0
        },
        |s| {
            let (c, out) = s.country_and_out::<[u16; GRP_COUNT as usize]>();
            let out = if with_before {
                out.cast()
            } else {
                core::ptr::null_mut()
            };
            // SAFETY: as above.
            unsafe { sim_senate_renew(c, out) };
            0
        },
    )
}

fn all(b: &mut Bench, before: &State) -> Outcome {
    init(b, before)?;
    queries(b, before)?;
    renew(b, before, false)?;
    renew(b, before, true)
}

pub fn run(b: &mut Bench) -> Outcome {
    let mut states = bound_states().map(|s| s.restrict(domain));
    for before in &mut states {
        before.0[COUNTRY_WORDS..].fill(OUT_FILL);
        all(b, before)?;
    }
    let mut sw = Sweep(0x789A_BCDE);
    // The largest seat counts, and the ends of the `u8` fields of the calendar (year 255 wraps in `renewal_in`).
    let base = sw.game_state().restrict(domain);
    for seats in [0, 1, SEATS_MAX - 1, SEATS_MAX] {
        all(b, &base.restrict(|c| c.senate = [seats; _]))?;
    }
    for turn in [0, 1, 11, 12, 254, 255] {
        for turns_per_year in [1, 4, 12, 255] {
            for mandate in [0, 1, 51, 52, 255] {
                let before = base.restrict(|c| {
                    c.turn = turn;
                    c.turns_per_year = turns_per_year;
                    c.mandate = mandate;
                });
                queries(b, &before)?;
            }
        }
    }
    for i in 0..RANDOM_CASES {
        let before = sw.game_state().restrict(domain);
        init(b, &before)?;
        queries(b, &before)?;
        // One renewal per state, with and without `before` in turn: 10 000 of each.
        renew(b, &before, i & 1 == 0)?;
        renew(b, &before.restrict(|c| c.turn ^= 1), i & 1 != 0)?;
    }
    Ok(())
}
