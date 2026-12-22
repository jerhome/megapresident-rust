//! Exports of `sim/events.h`. The data stays in C (`events_data.c`, generated).

use mp_core::events::{self, EventDef, EventDefs};
use mp_core::sim_state::Country;

#[cfg(not(test))]
unsafe extern "C" {
    /// `extern const EventDef event_defs[EVT_COUNT]`
    static event_defs: EventDefs;
}

// The unit tests are linked without the C objects.
#[cfg(test)]
use tests::event_defs;

fn defs() -> &'static EventDefs {
    // SAFETY: events_data.c defines `event_defs` as a constant, never written, of `EVT_COUNT`
    // `EventDef`, all initialised; their layout is checked on both sides (tools/layout).
    #[cfg_attr(test, allow(unused_unsafe))]
    unsafe {
        &event_defs
    }
}

/// `const EventDef *event_get(u8 id)`: the address as an integer, 0 (null) if `id` is invalid.
// An integer comes back in d0, where GCC reads the pointer (ADR 0003, ADR 0006).
#[unsafe(no_mangle)]
pub extern "C" fn event_get(id: u8) -> usize {
    match events::event_get(defs(), id) {
        // Exposed: the C caller turns it back into a pointer and reads through it.
        Some(e) => core::ptr::from_ref(e).expose_provenance(),
        None => 0,
    }
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn events_done_get(c: *const Country, id: u8) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/events.h contract).
    events::events_done_get(unsafe { &*c }, id)
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn events_done_set(c: *mut Country, id: u8) {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/events.h contract).
    events::events_done_set(unsafe { &mut *c }, id);
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn events_var_value(c: *const Country, var: u8) -> i16 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/events.h contract).
    events::events_var_value(unsafe { &*c }, var)
}

/// # Safety
/// `c` points to a valid `Country` and `e` to a valid `EventDef`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn events_cond_ok(c: *const Country, e: *const EventDef) -> u8 {
    // SAFETY: the C caller passes valid pointers, `e` not null (sim/events.h contract).
    let (c, e) = unsafe { (&*c, &*e) };
    events::events_cond_ok(c, e)
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn events_eligible(c: *const Country, id: u8) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/events.h contract).
    events::events_eligible(defs(), unsafe { &*c }, id)
}

/// # Safety
/// `c` points to a valid `Country`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn events_chance_pct(c: *const Country) -> u8 {
    // SAFETY: the C caller passes a valid pointer to a `Country` (sim/events.h contract).
    events::events_chance_pct(unsafe { &*c })
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn events_draw(c: *mut Country) -> i16 {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/events.h contract).
    events::events_draw(defs(), unsafe { &mut *c })
}

/// # Safety
/// `c` points to a valid `Country` not aliased during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn events_choose(c: *mut Country, event_id: u8, choice: u8) -> u8 {
    // SAFETY: the C caller passes a valid, exclusive pointer (sim/events.h contract).
    events::events_choose(defs(), unsafe { &mut *c }, event_id, choice)
}

#[cfg(test)]
mod tests {
    use super::event_get;
    use mp_core::events::{
        EVENT_MAX_CHOICES, EVENT_MAX_EFFECTS, EVT_COUNT, EventChoice, EventCond, EventDef,
        EventDefs,
    };
    use mp_core::sim_state::Effect;

    const NO_CHOICE: EventChoice = EventChoice {
        n_effects: 0,
        effects: [Effect { key: 0, value: 0 }; EVENT_MAX_EFFECTS],
    };

    /// Stands for the C table.
    #[allow(non_upper_case_globals)]
    pub static event_defs: EventDefs = [EventDef {
        id: 0,
        weight: 1,
        cond: EventCond {
            var: 0,
            op: 0,
            value: 0,
        },
        n_choices: 0,
        choices: [NO_CHOICE; EVENT_MAX_CHOICES],
    }; EVT_COUNT as usize];

    #[test]
    fn get_returns_the_address_or_zero() {
        for id in 0..=u8::MAX {
            let want = event_defs
                .get(id as usize)
                .map_or(0, |e| core::ptr::from_ref(e).addr());
            assert_eq!(event_get(id), want, "id {id}");
        }
    }
}
