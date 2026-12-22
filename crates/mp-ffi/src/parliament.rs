//! Exports of `sim/parliament.h`.

use mp_core::parliament::{self, VoteResult};
use mp_core::sim_state::{Country, GRP_COUNT};

/// `extern const s8 group_orientation[GRP_COUNT]` (sim/parliament.h; compared by the 68000 bench).
// The tables are copies for the same reason as `region_profiles` (see regions.rs).
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static group_orientation: [i8; GRP_COUNT as usize] = parliament::GROUP_ORIENTATION;

/// `extern const u16 group_seats_start[GRP_COUNT]` (sim/parliament.h).
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static group_seats_start: [u16; GRP_COUNT as usize] = parliament::GROUP_SEATS_START;

#[unsafe(no_mangle)]
pub extern "C" fn parl_affinity(law_orientation: i8, group_orient: i8) -> i16 {
    parliament::parl_affinity(law_orientation, group_orient)
}

/// # Safety
/// `c` points to a valid `Country`; `group < GRP_COUNT`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn parl_group_score(
    c: *const Country,
    group: u8,
    law_orientation: i8,
) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/parliament.h contract).
    parliament::parl_group_score(unsafe { &*c }, group, law_orientation)
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn parl_threshold(c: *const Country, group: u8) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/parliament.h contract).
    parliament::parl_threshold(unsafe { &*c }, group)
}

/// Field by field, not `out.write(*v)`: like the C, the padding (offsets 5 and 21) is untouched.
///
/// # Safety
/// `out` is aligned and writable for a `VoteResult`; it may be uninitialised.
pub(crate) unsafe fn write_vote(out: *mut VoteResult, v: &VoteResult) {
    // SAFETY: guaranteed by the caller; only raw pointers to the fields are made, nothing is read.
    unsafe {
        (&raw mut (*out).pour).write(v.pour);
        (&raw mut (*out).score).write(v.score);
        (&raw mut (*out).votes_pour).write(v.votes_pour);
        (&raw mut (*out).votes_contre).write(v.votes_contre);
        (&raw mut (*out).adopted).write(v.adopted);
    }
}

/// # Safety
/// `c` points to a valid `Country`. `out` points to a writable `VoteResult` outside `*c`; it may
/// be uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn parl_vote(c: *const Country, law_orientation: i8, out: *mut VoteResult) {
    let mut v = VoteResult::default();
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/parliament.h contract).
    parliament::parl_vote(unsafe { &*c }, law_orientation, &mut v);
    // SAFETY: the C caller passes an aligned, writable `VoteResult` (sim/parliament.h contract),
    // often an uninitialised local.
    unsafe { write_vote(out, &v) };
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call. `v` points to a `VoteResult`
/// outside `*c` whose `adopted` and `pour` are initialised; the other fields may not be.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn parl_after_vote(
    c: *mut Country,
    law_orientation: i8,
    v: *const VoteResult,
) {
    // SAFETY: the C caller passes a valid pointer whose `adopted` and `pour` are initialised (the
    // reference reads only these, and its `sim_force_law` set only these, sim.c:263-264). No
    // `&VoteResult` is made, since the rest may be uninitialised.
    let (adopted, pour) = unsafe {
        (
            (&raw const (*v).adopted).read(),
            (&raw const (*v).pour).read(),
        )
    };
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/parliament.h contract).
    parliament::parl_after_vote(unsafe { &mut *c }, law_orientation, adopted, &pour);
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn parl_end_turn(c: *mut Country) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/parliament.h contract).
    parliament::parl_end_turn(unsafe { &mut *c });
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn parl_support_seats(c: *const Country) -> u16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/parliament.h contract).
    parliament::parl_support_seats(unsafe { &*c })
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{MaybeUninit, size_of};

    fn country() -> Country {
        Country {
            opinion: [580, 530, 400, 480, 601],
            relation: [55, 80, 55, 30, 15],
            seats: group_seats_start,
            turns_per_year: 4,
            player_group: 1,
            gauges: [0, 30, 41],
            ..Country::default()
        }
    }

    #[test]
    fn vote_writes_every_field_and_no_padding() {
        const SIZE: usize = size_of::<VoteResult>();
        let c = country();
        let mut want = VoteResult::default();
        parliament::parl_vote(&c, -40, &mut want);
        let mut out = MaybeUninit::<VoteResult>::uninit();
        // SAFETY: `out` is a writable `VoteResult`, filled with 0xA5 bytes, then voted into.
        let (got, bytes) = unsafe {
            out.as_mut_ptr().write_bytes(0xA5, 1);
            parl_vote(&c, -40, out.as_mut_ptr());
            // Bytes first: a typed copy of `out` would not keep the padding.
            let bytes = out.as_ptr().cast::<[u8; SIZE]>().read();
            (out.assume_init(), bytes)
        };
        assert_eq!(got, want);
        assert_eq!((bytes[5], bytes[21]), (0xA5, 0xA5));
    }

    #[test]
    fn after_vote_reads_only_adopted_and_pour() {
        let mut c = country();
        let mut want = c;
        parliament::parl_after_vote(&mut want, -40, 1, &[0; GRP_COUNT as usize]);
        // Same as the C `sim_force_law` (sim.c:263-265): the other fields stay uninitialised.
        let mut v = MaybeUninit::<VoteResult>::uninit();
        let p = v.as_mut_ptr();
        // SAFETY: `p` is writable, `c` exclusive, and `adopted` and `pour` are set before the call.
        unsafe {
            (&raw mut (*p).adopted).write(1);
            (&raw mut (*p).pour).write([0; GRP_COUNT as usize]);
            parl_after_vote(&mut c, -40, p);
        }
        assert_eq!(c, want);
    }
}
