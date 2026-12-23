//! Exports of `sim/election.h`.

use mp_core::election::{self, CAND_POOL_COUNT, ELECTION_OPPONENTS, ElectionResult};
use mp_core::sim_state::Country;

/// `extern const s8 cand_orientation[CAND_POOL_COUNT]` (sim/election.h).
// A copy for the same reason as `region_profiles` (see regions.rs).
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static cand_orientation: [i8; CAND_POOL_COUNT as usize] = election::CAND_ORIENTATION;

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_player_orientation(c: *const Country) -> i8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/election.h contract).
    election::sim_player_orientation(unsafe { &*c })
}

/// # Safety
/// `out` points to `ELECTION_OPPONENTS` writable bytes, possibly uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn election_opponents(orientation: u8, out: *mut u8) {
    let mut v = [0u8; ELECTION_OPPONENTS];
    election::election_opponents(orientation, &mut v);
    // SAFETY: the C caller gives `ELECTION_OPPONENTS` writable bytes at `out` (sim/election.h
    // contract); a byte array has no alignment requirement.
    unsafe { out.cast::<[u8; ELECTION_OPPONENTS]>().write(v) };
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_campaign_popularity(c: *const Country) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/election.h contract).
    election::sim_campaign_popularity(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call. `out` points to a writable
/// `ElectionResult` outside `*c`; it may be uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_election(c: *mut Country, out: *mut ElectionResult) {
    let mut v = ElectionResult::default();
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/election.h contract).
    election::sim_election(unsafe { &mut *c }, &mut v);
    // Field by field, not `out.write(v)`: like the C, the padding (offsets 5 and 23) is untouched.
    // SAFETY: the C caller passes an aligned, writable, non-null `ElectionResult`
    // (sim/election.h contract): only raw pointers to its fields are made, nothing is read.
    unsafe {
        (&raw mut (*out).cand).write(v.cand);
        (&raw mut (*out).round1).write(v.round1);
        (&raw mut (*out).finalist).write(v.finalist);
        (&raw mut (*out).round2).write(v.round2);
        (&raw mut (*out).elected).write(v.elected);
    }
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_mandate_score(c: *const Country, reelected: u8) -> u16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/election.h contract).
    election::sim_mandate_score(unsafe { &*c }, reelected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{MaybeUninit, size_of};

    #[test]
    fn election_writes_every_field_and_no_padding() {
        const SIZE: usize = size_of::<ElectionResult>();
        let mut c = Country {
            opinion: [500; 5],
            turns_per_year: 4,
            ..Country::default()
        };
        let mut want_c = c;
        let mut want = ElectionResult::default();
        election::sim_election(&mut want_c, &mut want);
        let mut out = MaybeUninit::<ElectionResult>::uninit();
        // SAFETY: `c` is exclusive; `out` is writable, filled with 0xA5 bytes, then voted into.
        let (got, bytes) = unsafe {
            out.as_mut_ptr().write_bytes(0xA5, 1);
            sim_election(&mut c, out.as_mut_ptr());
            // Bytes first: a typed copy of `out` would not keep the padding.
            let bytes = out.as_ptr().cast::<[u8; SIZE]>().read();
            (out.assume_init(), bytes)
        };
        assert_eq!((got, c), (want, want_c));
        assert_eq!((bytes[5], bytes[23]), (0xA5, 0xA5));
    }

    #[test]
    fn opponents_writes_four_bytes() {
        let mut out = [99u8; ELECTION_OPPONENTS + 1];
        // SAFETY: `out` has more than `ELECTION_OPPONENTS` writable bytes.
        unsafe { election_opponents(1, out.as_mut_ptr()) };
        let mut want = [0u8; ELECTION_OPPONENTS];
        election::election_opponents(1, &mut want);
        assert_eq!(out[..ELECTION_OPPONENTS], want);
        assert_eq!(out[ELECTION_OPPONENTS], 99);
    }
}
