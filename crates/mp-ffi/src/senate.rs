//! Exports of `sim/senate.h`.

use mp_core::senate;
use mp_core::sim_state::{Country, GRP_COUNT};

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_senate_init(c: *mut Country) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/senate.h contract).
    senate::sim_senate_init(unsafe { &mut *c });
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_senate_bloc_seats(c: *const Country) -> u16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/senate.h contract).
    senate::sim_senate_bloc_seats(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_senate_has_majority(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/senate.h contract).
    senate::sim_senate_has_majority(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_senate_support_seats(c: *const Country) -> u16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/senate.h contract).
    senate::sim_senate_support_seats(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_impeach_senate_votes(c: *const Country) -> u16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/senate.h contract).
    senate::sim_impeach_senate_votes(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_impeach_would_pass(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/senate.h contract).
    senate::sim_impeach_would_pass(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_senate_renewal_due(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/senate.h contract).
    senate::sim_senate_renewal_due(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country`; `turns_per_year != 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_senate_renewal_in(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/senate.h contract).
    senate::sim_senate_renewal_in(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call. `before` is null, or points to
/// `GRP_COUNT` writable `u16` outside `*c`; they may be uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_senate_renew(c: *mut Country, before: *mut u16) {
    // `sim_end_turn` passes a field of an uninitialised `TurnReport` (sim.c:373, 437): the core
    // fills a local copy, no reference to the caller's memory is made.
    let mut seats = [0u16; GRP_COUNT as usize];
    let wanted = !before.is_null();
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/senate.h contract).
    senate::sim_senate_renew(unsafe { &mut *c }, wanted.then_some(&mut seats));
    if wanted {
        // SAFETY: `before` is not null, so the C caller passes an aligned array of `GRP_COUNT`
        // writable `u16` (sim/senate.h contract); nothing is read from it.
        unsafe { before.cast::<[u16; GRP_COUNT as usize]>().write(seats) };
    }
}

#[cfg(test)]
mod tests {
    use super::sim_senate_renew;
    use core::mem::MaybeUninit;
    use mp_core::sim_state::{Country, GRP_COUNT};

    #[test]
    fn renew_accepts_null_and_uninitialised_before() {
        let start = Country {
            opinion: [580, 550, 520, 490, 460],
            senate: [34, 71, 94, 95, 54],
            player_group: 1,
            turn: 12,
            turns_per_year: 4,
            ..Country::default()
        };
        let (mut with, mut without) = (start, start);
        let mut before = MaybeUninit::<[u16; GRP_COUNT as usize]>::uninit();
        // SAFETY: both countries are valid and exclusive; `before` is null or a writable array.
        unsafe {
            sim_senate_renew(&mut with, before.as_mut_ptr().cast());
            sim_senate_renew(&mut without, core::ptr::null_mut());
        }
        // SAFETY: `sim_senate_renew` wrote the whole array.
        assert_eq!(unsafe { before.assume_init() }, start.senate);
        assert_eq!(with, without);
        assert_ne!(with.senate, start.senate);
    }
}
