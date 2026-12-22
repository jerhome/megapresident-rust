//! Exports of `sim/institutions.h`.

use mp_core::institutions::{self, LegislativeResult};
use mp_core::sim_state::Country;

/// Field by field, not `out.write(*v)`: no reference to `out`, and no `memcpy` call. The
/// structure has no padding.
///
/// # Safety
/// `out` is aligned and writable for a `LegislativeResult`; it may be uninitialised.
unsafe fn write_result(out: *mut LegislativeResult, v: &LegislativeResult) {
    // SAFETY: guaranteed by the caller; only raw pointers to the fields are made, nothing is read.
    unsafe {
        (&raw mut (*out).seats_before).write(v.seats_before);
        (&raw mut (*out).seats_after).write(v.seats_after);
        (&raw mut (*out).bloc_before).write(v.bloc_before);
        (&raw mut (*out).bloc_after).write(v.bloc_after);
        (&raw mut (*out).majority).write(v.majority);
        (&raw mut (*out).won).write(v.won);
        (&raw mut (*out).cohab_started).write(v.cohab_started);
        (&raw mut (*out).cohab_ended).write(v.cohab_ended);
    }
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_in_bloc(c: *const Country, group: u8) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/institutions.h contract).
    institutions::sim_in_bloc(unsafe { &*c }, group)
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_bloc_seats(c: *const Country) -> u16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/institutions.h contract).
    institutions::sim_bloc_seats(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_has_majority(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/institutions.h contract).
    institutions::sim_has_majority(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call, with `player_group < GRP_COUNT`
/// if a cohabitation may start. `out` is null or points to a writable `LegislativeResult` outside
/// `*c`, possibly uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_legislatives(c: *mut Country, out: *mut LegislativeResult) {
    // A local result: no reference to `out`, which may be uninitialised.
    let mut v = LegislativeResult::default();
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/institutions.h contract).
    institutions::sim_legislatives(unsafe { &mut *c }, Some(&mut v));
    if !out.is_null() {
        // SAFETY: `out` is not null, so the C caller gives an aligned, writable
        // `LegislativeResult` (sim/institutions.h contract).
        unsafe { write_result(out, &v) };
    }
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_can_dissolve(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/institutions.h contract).
    institutions::sim_can_dissolve(unsafe { &*c })
}

/// # Safety
/// Same contract as `sim_legislatives`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_dissolve(c: *mut Country, out: *mut LegislativeResult) -> u8 {
    // A local result: no reference to `out`, and a refusal must not write to it.
    let mut v = LegislativeResult::default();
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/institutions.h contract).
    let done = institutions::sim_dissolve(unsafe { &mut *c }, Some(&mut v));
    if done != 0 && !out.is_null() {
        // SAFETY: `out` is not null, so the C caller gives an aligned, writable
        // `LegislativeResult` (sim/institutions.h contract).
        unsafe { write_result(out, &v) };
    }
    done
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_opposition_seats(c: *const Country) -> u16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/institutions.h contract).
    institutions::sim_opposition_seats(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_censure_threat(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/institutions.h contract).
    institutions::sim_censure_threat(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_censure_votes(c: *const Country) -> u16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/institutions.h contract).
    institutions::sim_censure_votes(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_impeach_pending(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/institutions.h contract).
    institutions::sim_impeach_pending(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_impeach_votes(c: *const Country) -> u16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/institutions.h contract).
    institutions::sim_impeach_votes(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_defense_available(c: *const Country, defense: u8) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/institutions.h contract).
    institutions::sim_defense_available(unsafe { &*c }, defense)
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_defend(c: *mut Country, defense: u8, group: u8) -> u8 {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/institutions.h contract).
    institutions::sim_defend(unsafe { &mut *c }, defense, group)
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call. The six outputs point to
/// distinct, aligned, writable and already initialised variables outside `*c` (`sim_end_turn`
/// sets them all in its `TurnReport` first, sim.c). Only the outputs of what happened are written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn inst_end_turn_quarter(
    c: *mut Country,
    censure: *mut u8,
    censure_votes: *mut u16,
    new_pm: *mut u8,
    impeach: *mut u8,
    impeach_votes: *mut u16,
    impeach_senate_votes: *mut u16,
) {
    // SAFETY: the C caller passes a valid, exclusive pointer to the `Country`, and six distinct,
    // initialised outputs outside it (the only caller, `sim_end_turn`, sim.c).
    unsafe {
        institutions::inst_end_turn_quarter(
            &mut *c,
            &mut *censure,
            &mut *censure_votes,
            &mut *new_pm,
            &mut *impeach,
            &mut *impeach_votes,
            &mut *impeach_senate_votes,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{MaybeUninit, size_of};
    use mp_core::parliament::GROUP_SEATS_START;

    const SIZE: usize = size_of::<LegislativeResult>();

    fn country() -> Country {
        Country {
            opinion: [500; 5],
            seats: GROUP_SEATS_START,
            turns_per_year: 4,
            player_group: 1,
            ..Country::default()
        }
    }

    /// `f` on an `out` filled with 0xA5, then its bytes.
    fn bytes_after(f: impl FnOnce(*mut LegislativeResult)) -> [u8; SIZE] {
        let mut out = MaybeUninit::<LegislativeResult>::uninit();
        // SAFETY: `out` is writable and all its bytes are initialised before being read.
        unsafe {
            out.as_mut_ptr().write_bytes(0xA5, 1);
            f(out.as_mut_ptr());
            out.as_ptr().cast::<[u8; SIZE]>().read()
        }
    }

    #[test]
    fn dissolve_writes_out_only_when_done() {
        let mut c = country();
        let mut want_c = c;
        let mut want = LegislativeResult::default();
        assert_eq!(institutions::sim_dissolve(&mut want_c, Some(&mut want)), 1);

        let mut held = c;
        // SAFETY: `held` is exclusive and `out` writable.
        let bytes = bytes_after(|out| unsafe {
            assert_eq!(sim_dissolve(&mut held, out), 1);
        });
        // SAFETY: the bytes come from a `LegislativeResult` whose fields were all written.
        let got = unsafe { bytes.as_ptr().cast::<LegislativeResult>().read_unaligned() };
        assert_eq!((got, held), (want, want_c));

        // SAFETY: `c` is exclusive; a null `out` is allowed.
        let done = unsafe { sim_dissolve(&mut c, core::ptr::null_mut()) };
        assert_eq!((done, c), (1, want_c));

        // Once a year: refused, nothing written.
        // SAFETY: `c` is exclusive and `out` writable.
        let bytes = bytes_after(|out| unsafe {
            assert_eq!(sim_dissolve(&mut c, out), 0);
        });
        assert_eq!((bytes, c), ([0xA5; SIZE], want_c));
    }

    #[test]
    fn legislatives_accept_a_null_out() {
        let mut c = country();
        let mut want = c;
        institutions::sim_legislatives(&mut want, None);
        // SAFETY: `c` is exclusive; a null `out` is allowed.
        unsafe { sim_legislatives(&mut c, core::ptr::null_mut()) };
        assert_eq!(c, want);
    }
}
