//! Exports of `src/sim/sim.c` (declared in `sim/sim.h`).

use crate::institutions::write_result;
use crate::parliament::write_vote;
use mp_core::institutions::LegislativeResult;
use mp_core::laws::LAW_OK;
use mp_core::parliament::VoteResult;
use mp_core::sim::{self, SimSetup, TurnReport};
use mp_core::sim_state::{Country, ELEC_COUNT};

/// `extern const u8 elec_weight[ELEC_COUNT]` (sim/sim.h).
// A copy for the same reason as `region_profiles` (see regions.rs).
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static elec_weight: [u8; ELEC_COUNT as usize] = sim::ELEC_WEIGHT;

/// # Safety
/// `c` points to an aligned, writable `Country`, possibly uninitialised, not aliased during the
/// call. `setup` points to a valid `SimSetup` outside `*c`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_init_ex(c: *mut Country, setup: *const SimSetup) {
    let raw = c.cast::<u8>();
    for i in 0..size_of::<Country>() {
        // Every byte, padding included, like the C: the SRAM save copies them all. Volatile, so
        // that LLVM does not turn the loop into a call to `memset`.
        // SAFETY: the C caller passes a writable `Country` (sim/sim.h contract), and `i` is below
        // its size; no reference to it exists yet.
        unsafe { raw.add(i).write_volatile(0) };
    }
    // SAFETY: the C caller passes an exclusive `Country`, whose integers were all set to 0 above,
    // and a valid `SimSetup` outside it (sim/sim.h contract).
    let (c, setup) = unsafe { (&mut *c, &*setup) };
    sim::sim_init_zeroed(c, setup);
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_popularity(c: *const Country) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_popularity(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_core_opinion(c: *const Country) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_core_opinion(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_mandate_turns(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_mandate_turns(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_mandate_over(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_mandate_over(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_election_due(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_election_due(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_game_over(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_game_over(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_quarter_tick(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_quarter_tick(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`; `turns_per_year != 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_year(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_year(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`; `turns_per_year != 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_quarter(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_quarter(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call, with `n_pending <=
/// SIM_MAX_PENDING`. `out` points to a writable `VoteResult` outside `*c`; it may be
/// uninitialised. It is not written if the law is refused.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_propose_law(c: *mut Country, law_id: u8, out: *mut VoteResult) -> u8 {
    let mut v = VoteResult::default();
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/sim.h contract).
    let r = sim::sim_propose_law(unsafe { &mut *c }, law_id, &mut v);
    if r == LAW_OK {
        // SAFETY: the C caller passes an aligned, writable `VoteResult` (sim/sim.h contract).
        unsafe { write_vote(out, &v) };
    }
    r
}

/// # Safety
/// `c` points to a valid `Country`; `turns_per_year != 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_can_force_law(c: *const Country, law_id: u8) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_can_force_law(unsafe { &*c }, law_id)
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call; `turns_per_year != 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_force_law(c: *mut Country, law_id: u8) -> u8 {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/sim.h contract).
    sim::sim_force_law(unsafe { &mut *c }, law_id)
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_tv_flop_chance(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_tv_flop_chance(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_tv_available(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_tv_available(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_tv(c: *mut Country) -> u8 {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/sim.h contract).
    sim::sim_tv(unsafe { &mut *c })
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_change_pm(c: *mut Country, pm: u8) -> u8 {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/sim.h contract).
    sim::sim_change_pm(unsafe { &mut *c }, pm)
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call, with `n_pending <
/// SIM_MAX_PENDING`; `law_id < LOI_COUNT`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_law_adopt(c: *mut Country, law_id: u8, gov: u8) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/sim.h contract).
    sim::sim_law_adopt(unsafe { &mut *c }, law_id, gov);
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_law_cost(c: *const Country, law_id: u8) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_law_cost(unsafe { &*c }, law_id)
}

/// Field by field, not `out.write(*v)`: like the C, the padding (offsets 15, 29 and 41 on the
/// 68000), the end of `matured` and, without a renewal, `senate_before` are untouched.
///
/// # Safety
/// `out` is aligned and writable for a `TurnReport`; it may be uninitialised.
unsafe fn write_report(out: *mut TurnReport, v: &TurnReport) {
    // SAFETY: guaranteed by the caller; only raw pointers to the fields are made, nothing is read.
    // `i` is below the length of `matured` (`take` on an array of this length).
    unsafe {
        (&raw mut (*out).n_matured).write(v.n_matured);
        let matured = (&raw mut (*out).matured).cast::<u8>();
        for (i, &id) in v.matured.iter().take(v.n_matured as usize).enumerate() {
            matured.add(i).write(id);
        }
        (&raw mut (*out).cp_gain).write(v.cp_gain);
        (&raw mut (*out).popularity_before).write(v.popularity_before);
        (&raw mut (*out).popularity_after).write(v.popularity_after);
        (&raw mut (*out).censure).write(v.censure);
        (&raw mut (*out).censure_votes).write(v.censure_votes);
        (&raw mut (*out).new_pm).write(v.new_pm);
        (&raw mut (*out).impeach).write(v.impeach);
        (&raw mut (*out).impeach_votes).write(v.impeach_votes);
        (&raw mut (*out).budget_reconduit).write(v.budget_reconduit);
        (&raw mut (*out).affair).write(v.affair);
        (&raw mut (*out).impeach_senate_votes).write(v.impeach_senate_votes);
        (&raw mut (*out).gov_law).write(v.gov_law);
        (&raw mut (*out).budget_gov).write(v.budget_gov);
        (&raw mut (*out).senate_renewed).write(v.senate_renewed);
        if v.senate_renewed != 0 {
            (&raw mut (*out).senate_before).write(v.senate_before);
        }
        (&raw mut (*out).senate_amend).write(v.senate_amend);
    }
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call, with `turns_per_year != 0`,
/// `n_pending <= SIM_MAX_PENDING`, `orientation < ORIENT_COUNT` and, during a cohabitation,
/// `cohab_group < GRP_COUNT`. `report` is null or points to a writable `TurnReport` outside `*c`,
/// possibly uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_end_turn(c: *mut Country, report: *mut TurnReport) {
    // A local report: no reference to `report`, which may be uninitialised.
    let mut v = TurnReport::default();
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/sim.h contract).
    sim::sim_end_turn(unsafe { &mut *c }, Some(&mut v));
    if !report.is_null() {
        // SAFETY: `report` is not null, so the C caller gives an aligned, writable `TurnReport`
        // (sim/sim.h contract).
        unsafe { write_report(report, &v) };
    }
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_set_theme(c: *mut Country, theme: u8) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/sim.h contract).
    sim::sim_set_theme(unsafe { &mut *c }, theme);
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_theme_bonus(c: *const Country, theme: u8, electorate: u8) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_theme_bonus(unsafe { &*c }, theme, electorate)
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call, with `n_pending <=
/// SIM_MAX_PENDING`. `out` is null or points to a writable `LegislativeResult` outside `*c`,
/// possibly uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_start_second_mandate(c: *mut Country, out: *mut LegislativeResult) {
    // A local result: no reference to `out`, which may be uninitialised.
    let mut v = LegislativeResult::default();
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/sim.h contract).
    sim::sim_start_second_mandate(unsafe { &mut *c }, Some(&mut v));
    if !out.is_null() {
        // SAFETY: `out` is not null, so the C caller gives an aligned, writable
        // `LegislativeResult` (sim/sim.h contract).
        unsafe { write_result(out, &v) };
    }
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_score_first(c: *const Country) -> u16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_score_first(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_score_total(c: *const Country) -> u16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_score_total(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_cp_gain(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_cp_gain(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_cp_turns_to_next(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_cp_turns_to_next(unsafe { &*c })
}

/// # Safety
/// `acc` points to an initialised `s16`, possibly a field of a `Country`, that nothing else
/// accesses during the call; `tpy != 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_step(annual: i32, acc: *mut i16, tpy: i16) -> i16 {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/sim.h contract). The reference
    // covers this field alone, and no Rust reference to its `Country` is live.
    sim::sim_step(annual, unsafe { &mut *acc }, tpy)
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_pillar_progress(c: *const Country) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/sim.h contract).
    sim::sim_pillar_progress(unsafe { &*c })
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::MaybeUninit;
    use core::ptr::null_mut;
    use mp_core::laws::{LAW_ERR_CP, LOI_SMIC};
    use mp_core::sim_state::{DIFF_NORMAL, ORIENT_CENTRE, PM_NONE, PendingLaw, STATUS_DESTITUE};

    const SETUP: SimSetup = SimSetup {
        orientation: ORIENT_CENTRE,
        pm: PM_NONE,
        difficulty: DIFF_NORMAL,
        turns_per_year: 4,
        seed: 2026,
    };

    fn country() -> Country {
        let mut c = Country::default();
        sim::sim_init_ex(&mut c, &SETUP);
        c
    }

    /// `f` on a `T` filled with `fill`, then its bytes (`N`: its size).
    fn bytes_after<T, const N: usize>(fill: u8, f: impl FnOnce(*mut T)) -> [u8; N] {
        const { assert!(N == size_of::<T>()) };
        let mut out = MaybeUninit::<T>::uninit();
        // SAFETY: `out` is writable and all its bytes are initialised before being read.
        unsafe {
            out.as_mut_ptr().write_bytes(fill, 1);
            f(out.as_mut_ptr());
            out.as_ptr().cast::<[u8; N]>().read()
        }
    }

    #[test]
    fn init_overwrites_every_byte() {
        const SIZE: usize = size_of::<Country>();
        // SAFETY: `c` is writable and exclusive, `SETUP` valid.
        let init = |c| unsafe { sim_init_ex(c, &SETUP) };
        let zeros = bytes_after::<_, SIZE>(0, init);
        assert_eq!(bytes_after::<_, SIZE>(0xA5, init), zeros);
        // SAFETY: the bytes come from a `Country`, all set by `sim_init_ex`.
        let got = unsafe { zeros.as_ptr().cast::<Country>().read_unaligned() };
        assert_eq!(got, country());
    }

    #[test]
    fn refused_law_writes_nothing() {
        const SIZE: usize = size_of::<VoteResult>();
        let mut c = country();
        c.cp = 0;
        let want = c;
        let bytes = bytes_after::<_, SIZE>(0xA5, |out| {
            // SAFETY: `c` is exclusive and `out` writable.
            let r = unsafe { sim_propose_law(&mut c, LOI_SMIC, out) };
            assert_eq!(r, LAW_ERR_CP);
        });
        assert_eq!((bytes, c), ([0xA5; SIZE], want));
    }

    #[test]
    fn proposed_law_fills_the_vote() {
        let mut c = country();
        c.cp = 10;
        let mut want_c = c;
        let mut want = VoteResult::default();
        assert_eq!(
            sim::sim_propose_law(&mut want_c, LOI_SMIC, &mut want),
            LAW_OK
        );
        let mut out = MaybeUninit::<VoteResult>::uninit();
        // SAFETY: `c` is exclusive; `out` is writable, and filled by an accepted proposal.
        let got = unsafe {
            assert_eq!(sim_propose_law(&mut c, LOI_SMIC, out.as_mut_ptr()), LAW_OK);
            out.assume_init()
        };
        assert_eq!((got, c), (want, want_c));
    }

    /// Bytes of the report of one end of turn, whose untouched bytes keep the fill: what the C
    /// writes is what does not depend on the fill.
    fn check_report(start: Country, renewed: bool, n_matured: usize) {
        const SIZE: usize = size_of::<TurnReport>();
        let mut want_c = start;
        let mut want = TurnReport::default();
        sim::sim_end_turn(&mut want_c, Some(&mut want));
        assert_eq!(want.n_matured as usize, n_matured);
        assert_eq!(want.senate_renewed != 0, renewed);

        let run = |fill| {
            let mut c = start;
            // SAFETY: `c` is exclusive and `report` writable.
            let bytes = bytes_after::<_, SIZE>(fill, |report| unsafe {
                sim_end_turn(&mut c, report);
            });
            assert_eq!(c, want_c);
            bytes
        };
        let (a, b) = (run(0), run(0xA5));
        // SAFETY: the bytes come from a zeroed `TurnReport`, whose fields are integers.
        let got = unsafe { a.as_ptr().cast::<TurnReport>().read_unaligned() };
        assert_eq!(got, want);

        // Same offsets as on the 68000: nothing in it is aligned on more than 2 bytes.
        let untouched: Vec<usize> = (0..SIZE).filter(|&i| a[i] != b[i]).collect();
        let mut kept: Vec<usize> = (1 + n_matured..9).chain([15, 29]).collect();
        if !renewed {
            kept.extend(30..40);
        }
        kept.push(41);
        assert_eq!(untouched, kept);
        assert!(kept.iter().all(|&i| b[i] == 0xA5));

        let mut c = start;
        // SAFETY: `c` is exclusive; a null `report` is allowed.
        unsafe { sim_end_turn(&mut c, null_mut()) };
        assert_eq!(c, want_c);
    }

    #[test]
    fn end_turn_writes_only_what_the_c_writes() {
        let mut c = country();
        c.n_pending = 2;
        for p in &mut c.pending[..2] {
            *p = PendingLaw {
                law: LOI_SMIC,
                turns_left: 1,
            };
        }
        check_report(c, false, 2);
        let due = (0..20)
            .map(|turn| Country { turn, ..country() })
            .find(|c| {
                let mut c = *c;
                let mut r = TurnReport::default();
                sim::sim_end_turn(&mut c, Some(&mut r));
                r.senate_renewed != 0
            })
            .expect("the Senate is renewed during a mandate");
        check_report(due, true, 0);
        let removed = Country {
            status: STATUS_DESTITUE,
            ..c
        };
        check_report(removed, false, 0);
    }

    #[test]
    fn second_mandate_accepts_null_and_uninitialised_out() {
        let start = country();
        let mut want_c = start;
        let mut want = LegislativeResult::default();
        sim::sim_start_second_mandate(&mut want_c, Some(&mut want));

        let (mut with, mut without) = (start, start);
        let mut out = MaybeUninit::<LegislativeResult>::uninit();
        // SAFETY: both countries are exclusive; `out` is writable or null, and always filled.
        let got = unsafe {
            sim_start_second_mandate(&mut without, null_mut());
            sim_start_second_mandate(&mut with, out.as_mut_ptr());
            out.assume_init()
        };
        assert_eq!((got, with, without), (want, want_c, want_c));
    }

    #[test]
    fn step_updates_a_field_of_a_country() {
        let mut c = country();
        c.acc_growth = 3;
        let mut acc = c.acc_growth;
        let want = sim::sim_step(-10, &mut acc, 4);
        // SAFETY: the field is initialised and accessed by nothing else.
        let got = unsafe { sim_step(-10, &raw mut c.acc_growth, 4) };
        assert_eq!((got, c.acc_growth), (want, acc));
    }
}
