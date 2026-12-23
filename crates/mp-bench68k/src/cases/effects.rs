//! Cases of `effects`.

use super::{Outcome, Sweep, bound_states};
use crate::{Bench, Func, RANDOM_CASES, State};
use mp_core::effects::EFF_COUNT;
use mp_core::sim_state::{Country, Effect};

sides! {
    sim_effect_elec / ref_sim_effect_elec(key: u8) -> u8;
    sim_effect_scale / ref_sim_effect_scale(key: u8) -> i16;
    sim_apply_effect / ref_sim_apply_effect(c: *mut Country, key: u8, value: i8);
    sim_apply_effects / ref_sim_apply_effects(c: *mut Country, effects: *const Effect, count: u8);
}

const EFFECT_ELEC: Func = Func::named("sim_effect_elec");
const EFFECT_SCALE: Func = Func::named("sim_effect_scale");
const APPLY_EFFECT: Func = Func::named("sim_apply_effect");
const APPLY_EFFECTS: Func = Func::named("sim_apply_effects");

fn elec(b: &mut Bench, key: u8) -> Outcome {
    b.case(
        EFFECT_ELEC,
        [key as u32, 0, 0],
        &State::ZERO,
        // SAFETY: no pointer, defined for every key.
        |_| unsafe { ref_sim_effect_elec(key) as u32 },
        // SAFETY: as above.
        |_| unsafe { sim_effect_elec(key) as u32 },
    )
}

fn scale(b: &mut Bench, key: u8) -> Outcome {
    b.case(
        EFFECT_SCALE,
        [key as u32, 0, 0],
        &State::ZERO,
        // SAFETY: no pointer, defined for every key.
        |_| unsafe { ref_sim_effect_scale(key) as u32 },
        // SAFETY: as above.
        |_| unsafe { sim_effect_scale(key) as u32 },
    )
}

fn apply(b: &mut Bench, before: &State, key: u8, value: i8) -> Outcome {
    b.case(
        APPLY_EFFECT,
        [key as u32, value as u32, 0],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`; every key and value is defined.
            unsafe { ref_sim_apply_effect(s.country(), key, value) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { sim_apply_effect(s.country(), key, value) };
            0
        },
    )
}

/// The four possible effects are in the arguments, two bytes each (key, value).
fn apply_list(b: &mut Bench, before: &State, list: &[Effect; 4], count: u8) -> Outcome {
    let pack =
        |x: Effect, y: Effect| u32::from_be_bytes([x.key, x.value as u8, y.key, y.value as u8]);
    b.case(
        APPLY_EFFECTS,
        [count as u32, pack(list[0], list[1]), pack(list[2], list[3])],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`; `list` holds 4 effects and `count <= 4`.
            unsafe { ref_sim_apply_effects(s.country(), list.as_ptr(), count) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { sim_apply_effects(s.country(), list.as_ptr(), count) };
            0
        },
    )
}

pub fn run(b: &mut Bench) -> Outcome {
    const VALUES: [i8; 7] = [i8::MIN, -127, -1, 0, 1, 126, i8::MAX];
    for key in 0..=u8::MAX {
        elec(b, key)?;
        scale(b, key)?;
    }
    for before in &bound_states() {
        for key in (0..=EFF_COUNT).chain([127, 128, 255]) {
            for value in VALUES {
                apply(b, before, key, value)?;
            }
        }
        for count in 0..=4 {
            let list = [1, 6, 14, 23].map(|key| Effect { key, value: -128 });
            apply_list(b, before, &list, count)?;
        }
    }
    let mut sw = Sweep(0x2345_6789);
    for _ in 0..RANDOM_CASES {
        let before = sw.state();
        let r = sw.next();
        elec(b, r as u8)?;
        scale(b, r as u8)?;
        // Mostly known keys (0-31), sometimes any byte.
        let mask = if r >> 28 == 0 { 0xFF } else { 0x1F };
        apply(b, &before, (r >> 8) as u8 & mask, (r >> 16) as i8)?;
        let list = [0; 4].map(|_: u8| {
            let e = sw.next();
            Effect {
                key: (e >> 8) as u8 & mask,
                value: (e >> 16) as i8,
            }
        });
        apply_list(b, &before, &list, ((r >> 24) % 5) as u8)?;
    }
    Ok(())
}
