//! Exports of `sim/actions.h`.

use mp_core::actions::{self, RFD_OK, RefResult};
use mp_core::sim_state::Country;

/// Field by field, not `out.write(*v)`: like the C, the padding (offset 13) is untouched.
///
/// # Safety
/// `out` is aligned and writable for a `RefResult`; it may be uninitialised.
unsafe fn write_result(out: *mut RefResult, v: &RefResult) {
    // SAFETY: guaranteed by the caller; only raw pointers to the fields are made, nothing is read.
    unsafe {
        (&raw mut (*out).yes_elec).write(v.yes_elec);
        (&raw mut (*out).yes).write(v.yes);
        (&raw mut (*out).adopted).write(v.adopted);
    }
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_referendum_check(c: *const Country, law_id: u8) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/actions.h contract).
    actions::sim_referendum_check(unsafe { &*c }, law_id)
}

/// # Safety
/// `c` points to a valid `Country`. `out` points to a writable `RefResult` outside `*c`; it may
/// be uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_referendum_preview(
    c: *const Country,
    law_id: u8,
    out: *mut RefResult,
) {
    let mut v = RefResult::default();
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/actions.h contract).
    actions::sim_referendum_preview(unsafe { &*c }, law_id, &mut v);
    // SAFETY: the C caller passes an aligned, writable, non-null `RefResult` (sim/actions.h
    // contract).
    unsafe { write_result(out, &v) };
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call. `out` is null or points to a
/// writable `RefResult` outside `*c`, possibly uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_referendum(c: *mut Country, law_id: u8, out: *mut RefResult) -> u8 {
    // A local result: no reference to `out`, and a refusal must not write to it.
    let mut v = RefResult::default();
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/actions.h contract).
    let err = actions::sim_referendum(unsafe { &mut *c }, law_id, Some(&mut v));
    if err == RFD_OK && !out.is_null() {
        // SAFETY: `out` is not null, so the C caller gives an aligned, writable `RefResult`
        // (sim/actions.h contract).
        unsafe { write_result(out, &v) };
    }
    err
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_reshuffle_check(c: *const Country, pm: u8) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/actions.h contract).
    actions::sim_reshuffle_check(unsafe { &*c }, pm)
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sim_reshuffle(c: *mut Country, pm: u8) -> u8 {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/actions.h contract).
    actions::sim_reshuffle(unsafe { &mut *c }, pm)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{MaybeUninit, size_of};
    use mp_core::laws::{LOI_COUNT, LOI_SMIC};

    const SIZE: usize = size_of::<RefResult>();

    fn country() -> Country {
        Country {
            opinion: [500; 5],
            turns_per_year: 4,
            cp: 10,
            ..Country::default()
        }
    }

    /// `f` on an `out` filled with 0xA5, then its bytes.
    fn bytes_after(f: impl FnOnce(*mut RefResult)) -> [u8; SIZE] {
        let mut out = MaybeUninit::<RefResult>::uninit();
        // SAFETY: `out` is a writable `RefResult`; the bytes are all initialised before being
        // read, and read as bytes, since a typed copy would not keep the padding.
        unsafe {
            out.as_mut_ptr().write_bytes(0xA5, 1);
            f(out.as_mut_ptr());
            out.as_ptr().cast::<[u8; SIZE]>().read()
        }
    }

    fn check_result(bytes: [u8; SIZE], want: &RefResult) {
        // SAFETY: the bytes come from a `RefResult` whose fields were all written.
        let got = unsafe { bytes.as_ptr().cast::<RefResult>().read_unaligned() };
        assert_eq!(got, *want);
        assert_eq!(bytes[13], 0xA5);
    }

    #[test]
    fn preview_writes_every_field_and_no_padding() {
        let c = country();
        for law in [LOI_SMIC, LOI_COUNT] {
            let mut want = RefResult::default();
            actions::sim_referendum_preview(&c, law, &mut want);
            // SAFETY: `c` is valid and `out` writable.
            let bytes = bytes_after(|out| unsafe { sim_referendum_preview(&c, law, out) });
            check_result(bytes, &want);
        }
    }

    #[test]
    fn referendum_writes_out_only_when_held() {
        let mut c = country();
        let mut want_c = c;
        let mut want = RefResult::default();
        assert_eq!(
            actions::sim_referendum(&mut want_c, LOI_SMIC, Some(&mut want)),
            RFD_OK
        );
        let mut held = c;
        // SAFETY: `held` is exclusive and `out` writable.
        let bytes = bytes_after(|out| unsafe {
            assert_eq!(sim_referendum(&mut held, LOI_SMIC, out), RFD_OK);
        });
        check_result(bytes, &want);
        assert_eq!(held, want_c);

        // SAFETY: `c` is exclusive; a null `out` is allowed.
        let err = unsafe { sim_referendum(&mut c, LOI_SMIC, core::ptr::null_mut()) };
        assert_eq!((err, c), (RFD_OK, want_c));

        // Already used: refused, nothing written.
        // SAFETY: `c` is exclusive and `out` writable.
        let bytes = bytes_after(|out| unsafe {
            assert_ne!(sim_referendum(&mut c, LOI_SMIC, out), RFD_OK);
        });
        assert_eq!(bytes, [0xA5; SIZE]);
    }
}
