//! Exports of `sim/laws.h`.

use mp_core::laws::{self, LAW_DEFS, LOI_COUNT, LawDef};
use mp_core::sim_state::{Country, SIM_MAX_PENDING};

/// The laws (`extern const LawDef law_defs[LOI_COUNT]`), byte for byte the same data as the C
/// table; read-only, so it stays in ROM. `cohab.c` and the C tests index it directly.
// The copy is the price of mp-core being `forbid(unsafe_code)`: `no_mangle` is an unsafe attribute.
#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static law_defs: [LawDef; LOI_COUNT as usize] = LAW_DEFS;

/// `const LawDef *law_get(u8 id)`: the address in `law_defs` as an integer, 0 (null) if `id` is
/// invalid.
// An integer comes back in d0, where GCC reads the pointer (ADR 0003, ADR 0006).
#[unsafe(no_mangle)]
pub extern "C" fn law_get(id: u8) -> usize {
    match law_defs.get(id as usize) {
        // Exposed: the C caller turns it back into a pointer and reads through it.
        Some(law) => core::ptr::from_ref(law).expose_provenance(),
        None => 0,
    }
}

/// # Safety
/// `c` points to a valid `Country` and `law` to a valid `LawDef`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn law_delay_turns(c: *const Country, law: *const LawDef) -> u8 {
    // SAFETY: the C caller passes valid pointers, `law` not null (sim/laws.h contract).
    let (c, law) = unsafe { (&*c, &*law) };
    laws::law_delay_turns(c, law)
}

/// # Safety
/// `c` points to a valid `Country` and `law` to a valid `LawDef`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn law_cost(c: *const Country, law: *const LawDef) -> u8 {
    // SAFETY: the C caller passes valid pointers, `law` not null (sim/laws.h contract).
    let (c, law) = unsafe { (&*c, &*law) };
    laws::law_cost(c, law)
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn law_is_adopted(c: *const Country, id: u8) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/laws.h contract).
    laws::law_is_adopted(unsafe { &*c }, id)
}

/// # Safety
/// `c` points to a valid `Country` with `n_pending <= SIM_MAX_PENDING`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn law_pending_turns(c: *const Country, id: u8) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/laws.h contract).
    laws::law_pending_turns(unsafe { &*c }, id)
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn law_can_propose(c: *const Country, id: u8) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/laws.h contract).
    laws::law_can_propose(unsafe { &*c }, id)
}

/// # Safety
/// `c` points to a valid `Country` with `n_pending <= SIM_MAX_PENDING`, not aliased during the
/// call; `out` points to `SIM_MAX_PENDING` writable bytes outside `*c`, possibly uninitialised.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn law_process_pending(c: *mut Country, out: *mut u8) -> u8 {
    // A local buffer: `out` may be uninitialised (no reference to it), and like the C only its
    // first `n` bytes are written.
    let mut matured = [0u8; SIM_MAX_PENDING];
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/laws.h contract).
    let n = laws::law_process_pending(unsafe { &mut *c }, &mut matured);
    for (i, &id) in matured.iter().take(n as usize).enumerate() {
        // SAFETY: the C caller gives `SIM_MAX_PENDING` writable bytes at `out`, and `i` is below
        // that (`take` on an array of this length).
        unsafe { out.add(i).write(id) };
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use mp_core::laws::{LOI_IS, LOI_SMIC};
    use mp_core::sim_state::PendingLaw;

    #[test]
    fn get_returns_an_address_in_law_defs_or_zero() {
        for id in 0..=u8::MAX {
            let want = law_defs
                .get(id as usize)
                .map_or(0, |l| core::ptr::from_ref(l).addr());
            assert_eq!(law_get(id), want, "id {id}");
        }
    }

    #[test]
    fn process_pending_writes_only_the_matured_ids() {
        let mut c = Country {
            n_pending: 3,
            ..Country::default()
        };
        for (i, (law, turns_left)) in [(LOI_SMIC, 1), (LOI_IS, 2), (200, 0)]
            .into_iter()
            .enumerate()
        {
            c.pending[i] = PendingLaw { law, turns_left };
        }
        let mut out = [99u8; SIM_MAX_PENDING];
        // SAFETY: `c` and `out` are local, valid and distinct; `out` has `SIM_MAX_PENDING` bytes.
        let n = unsafe { law_process_pending(&mut c, out.as_mut_ptr()) };
        assert_eq!(n, 2);
        assert_eq!(out, [LOI_SMIC, 200, 99, 99, 99, 99, 99, 99]);
    }
}
