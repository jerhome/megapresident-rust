//! Exports of `sim/budget.h`.
//!
//! No caller of the reference passes a plan lying inside a `Country` (no `BudgetPlan *` cast
//! exists), nor the same object as input and output: inputs are taken as references. Outputs may
//! be uninitialised, so they are only written through raw pointers.

use crate::parliament::write_vote;
use mp_core::budget::{self, BudgetPlan};
use mp_core::parliament::VoteResult;
use mp_core::sim_state::Country;

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_budget_due(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/budget.h contract).
    budget::sim_budget_due(unsafe { &*c })
}

/// # Safety
/// `out` is writable for a `BudgetPlan` (alignment 1); it may be uninitialised.
unsafe fn write_plan(out: *mut BudgetPlan, v: BudgetPlan) {
    // SAFETY: guaranteed by the caller; only a raw pointer to the field is made, nothing is read.
    let lvl = unsafe { (&raw mut (*out).lvl).cast::<i8>() };
    for (i, l) in v.lvl.into_iter().enumerate() {
        // Volatile: LLVM merges a plain copy with the read of the `Country` into a call to
        // `memmove`, which SGDK does not provide.
        // SAFETY: `i` is below the length of `lvl`, writable as guaranteed by the caller.
        unsafe { lvl.add(i).write_volatile(l) };
    }
}

/// # Safety
/// `out` points to a writable `BudgetPlan`; it may be uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_budget_preset_plan(preset: u8, out: *mut BudgetPlan) {
    // SAFETY: the C caller passes a writable `BudgetPlan` (sim/budget.h contract).
    unsafe { write_plan(out, budget::sim_budget_preset_plan(preset)) };
}

/// # Safety
/// `p` points to an initialised `BudgetPlan`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_budget_plan_preset(p: *const BudgetPlan) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `BudgetPlan` (sim/budget.h contract).
    budget::sim_budget_plan_preset(unsafe { &*p })
}

/// # Safety
/// `c` points to a valid `Country`.
/// `out` points to a writable `BudgetPlan` that no input overlaps; it may be uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_budget_current_plan(c: *const Country, out: *mut BudgetPlan) {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/budget.h contract).
    let v = budget::sim_budget_current_plan(unsafe { &*c });
    // SAFETY: the C caller passes a writable `BudgetPlan` (sim/budget.h contract).
    unsafe { write_plan(out, v) };
}

/// # Safety
/// `p` points to an initialised `BudgetPlan` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_budget_plan_clamp(p: *mut BudgetPlan) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/budget.h contract).
    budget::sim_budget_plan_clamp(unsafe { &mut *p });
}

/// # Safety
/// `c` points to a valid `Country`. `p` points to an initialised `BudgetPlan`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_plan_orientation(c: *const Country, p: *const BudgetPlan) -> i8 {
    // SAFETY: the C caller passes a valid `Country` and `BudgetPlan` (sim/budget.h contract).
    let (c, p) = unsafe { (&*c, &*p) };
    budget::sim_plan_orientation(c, p)
}

/// # Safety
/// `p` points to an initialised `BudgetPlan`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_plan_deficit(p: *const BudgetPlan) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `BudgetPlan` (sim/budget.h contract).
    budget::sim_plan_deficit(unsafe { &*p })
}

/// # Safety
/// `p` points to an initialised `BudgetPlan`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_plan_growth(p: *const BudgetPlan) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `BudgetPlan` (sim/budget.h contract).
    budget::sim_plan_growth(unsafe { &*p })
}

/// # Safety
/// `p` points to an initialised `BudgetPlan`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_plan_tension(p: *const BudgetPlan) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `BudgetPlan` (sim/budget.h contract).
    budget::sim_plan_tension(unsafe { &*p })
}

/// # Safety
/// `p` points to an initialised `BudgetPlan`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_plan_opinion(p: *const BudgetPlan, electorate: u8) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `BudgetPlan` (sim/budget.h contract).
    budget::sim_plan_opinion(unsafe { &*p }, electorate)
}

#[unsafe(no_mangle)]
pub extern "C" fn sim_budget_line_opinion(line: u8, lvl: i8, electorate: u8) -> i16 {
    budget::sim_budget_line_opinion(line, lvl, electorate)
}

/// # Safety
/// `p` points to an initialised `BudgetPlan`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_plan_pillar(p: *const BudgetPlan, pillar: u8) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `BudgetPlan` (sim/budget.h contract).
    budget::sim_plan_pillar(unsafe { &*p }, pillar)
}

/// # Safety
/// `p` points to an initialised `BudgetPlan`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_plan_insincere_malus(p: *const BudgetPlan) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `BudgetPlan` (sim/budget.h contract).
    budget::sim_plan_insincere_malus(unsafe { &*p })
}

/// # Safety
/// `c` points to a valid `Country`. `p` points to an initialised `BudgetPlan`.
/// `out` points to a writable `VoteResult` that no input overlaps; it may be uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_budget_plan_preview(
    c: *const Country,
    p: *const BudgetPlan,
    out: *mut VoteResult,
) {
    let mut v = VoteResult::default();
    // SAFETY: the C caller passes a valid `Country` and `BudgetPlan` (sim/budget.h contract).
    let (c, p) = unsafe { (&*c, &*p) };
    budget::sim_budget_plan_preview(c, p, &mut v);
    // SAFETY: the C caller passes an aligned, writable `VoteResult` (sim/budget.h contract).
    unsafe { write_vote(out, &v) };
}

/// # Safety
/// `c` points to a valid `Country`. `p` points to an initialised `BudgetPlan`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_budget_senate_amend_line(
    c: *const Country,
    p: *const BudgetPlan,
) -> u8 {
    // SAFETY: the C caller passes a valid `Country` and `BudgetPlan` (sim/budget.h contract).
    let (c, p) = unsafe { (&*c, &*p) };
    budget::sim_budget_senate_amend_line(c, p)
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call. `p` points to an initialised `BudgetPlan`.
/// `out` points to a writable `VoteResult` outside `*c` and `*p`; it may be uninitialised. It is
/// not written if the vote is refused.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_budget_plan_vote(
    c: *mut Country,
    p: *const BudgetPlan,
    out: *mut VoteResult,
) -> u8 {
    let mut v = VoteResult::default();
    // SAFETY: the C caller passes a valid, exclusive `Country` and a `BudgetPlan` outside it
    // (sim/budget.h contract).
    let (c, p) = unsafe { (&mut *c, &*p) };
    let r = budget::sim_budget_plan_vote(c, p, &mut v);
    if r == budget::BUDGET_OK {
        // SAFETY: the C caller passes an aligned, writable `VoteResult` (sim/budget.h contract).
        unsafe { write_vote(out, &v) };
    }
    r
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call. `p` points to an initialised `BudgetPlan`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_budget_plan_force(c: *mut Country, p: *const BudgetPlan) -> u8 {
    // SAFETY: the C caller passes a valid, exclusive `Country` and a `BudgetPlan` outside it
    // (sim/budget.h contract).
    let (c, p) = unsafe { (&mut *c, &*p) };
    budget::sim_budget_plan_force(c, p)
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_budget_amended_line(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/budget.h contract).
    budget::sim_budget_amended_line(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call, with `bud_amend_line <= BUD_LINES`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_budget_definitive_reading(c: *mut Country) -> u8 {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/budget.h contract).
    budget::sim_budget_definitive_reading(unsafe { &mut *c })
}

/// # Safety
/// `p` points to an initialised `BudgetPlan` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_budget_reconduct_plan(p: *mut BudgetPlan) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/budget.h contract).
    budget::sim_budget_reconduct_plan(unsafe { &mut *p });
}

/// # Safety
/// `c` points to a valid `Country`.
/// `out` points to a writable `BudgetPlan` that no input overlaps; it may be uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_cohab_plan(c: *const Country, out: *mut BudgetPlan) {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/budget.h contract).
    let v = budget::sim_cohab_plan(unsafe { &*c });
    // SAFETY: the C caller passes a writable `BudgetPlan` (sim/budget.h contract).
    unsafe { write_plan(out, v) };
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_cohab_set_defense(c: *mut Country, adjust: i8) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/budget.h contract).
    budget::sim_cohab_set_defense(unsafe { &mut *c }, adjust);
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn budget_quarter_update(c: *mut Country) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/budget.h contract).
    budget::budget_quarter_update(unsafe { &mut *c });
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call. `p` points to an initialised `BudgetPlan`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn budget_set_current(c: *mut Country, p: *const BudgetPlan) {
    // SAFETY: the C caller passes a valid, exclusive `Country` and a `BudgetPlan` outside it
    // (sim/budget.h contract).
    let (c, p) = unsafe { (&mut *c, &*p) };
    budget::budget_set_current(c, p);
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
/// `reconduit` and `gov` point to distinct writable bytes outside `*c`, possibly uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn budget_year_close(
    c: *mut Country,
    reconduit: *mut u8,
    gov: *mut u8,
) -> u8 {
    // Locals: no reference to the outputs, both of which are always written.
    let (mut r, mut g) = (0, 0);
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/budget.h contract).
    let amended = budget::budget_year_close(unsafe { &mut *c }, &mut r, &mut g);
    // SAFETY: the C caller passes two writable `u8` (sim/budget.h contract).
    unsafe {
        reconduit.write(r);
        gov.write(g);
    }
    amended
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{MaybeUninit, size_of};
    use mp_core::parliament::GROUP_SEATS_START;
    use mp_core::sim_state::{BUDGET_COUNT, BUDGET_RELANCE};

    const SIZE: usize = size_of::<VoteResult>();

    fn country() -> Country {
        Country {
            opinion: [580, 530, 400, 480, 601],
            relation: [55, 80, 55, 30, 15],
            seats: GROUP_SEATS_START,
            turns_per_year: 4,
            turn: 3,
            player_group: 1,
            cp: 6,
            ..Country::default()
        }
    }

    #[test]
    fn plan_outputs_accept_uninitialised_memory() {
        let mut out = MaybeUninit::<BudgetPlan>::uninit();
        for preset in 0..=BUDGET_COUNT {
            // SAFETY: `out` is writable, and fully initialised by the call before being read.
            let got = unsafe {
                sim_budget_preset_plan(preset, out.as_mut_ptr());
                out.assume_init()
            };
            assert_eq!(got, budget::sim_budget_preset_plan(preset));
        }
    }

    #[test]
    fn refused_vote_writes_nothing() {
        let mut c = country();
        c.turn = 0;
        let want = c;
        let p = budget::sim_budget_preset_plan(BUDGET_RELANCE);
        let mut out = [0xA5A5u16; SIZE / 2];
        // SAFETY: `c` is exclusive; `out` is aligned and writable for a `VoteResult`.
        let r = unsafe { sim_budget_plan_vote(&mut c, &p, out.as_mut_ptr().cast()) };
        assert_eq!(r, budget::BUDGET_ERR_NOT_DUE);
        assert_eq!((c, out), (want, [0xA5A5; SIZE / 2]));
    }

    #[test]
    fn vote_leaves_the_padding() {
        let mut c = country();
        let mut want_c = c;
        let p = budget::sim_budget_preset_plan(BUDGET_RELANCE);
        let mut want = VoteResult::default();
        assert_eq!(
            budget::sim_budget_plan_vote(&mut want_c, &p, &mut want),
            budget::BUDGET_OK
        );
        let mut out = MaybeUninit::<VoteResult>::uninit();
        // SAFETY: `c` is exclusive, `out` writable and filled before the call.
        let (got, bytes) = unsafe {
            out.as_mut_ptr().write_bytes(0xA5, 1);
            assert_eq!(
                sim_budget_plan_vote(&mut c, &p, out.as_mut_ptr()),
                budget::BUDGET_OK
            );
            // Bytes first: a typed copy of `out` would not keep the padding.
            let bytes = out.as_ptr().cast::<[u8; SIZE]>().read();
            (out.assume_init(), bytes)
        };
        assert_eq!((got, c), (want, want_c));
        assert_eq!((bytes[5], bytes[21]), (0xA5, 0xA5));
    }
}
