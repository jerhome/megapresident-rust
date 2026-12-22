//! Differential tests of `effects`: C reference against `mp_core::effects`, the whole `Country` compared after
//! every call.
//!
//! Domain: every `Country` value, every key and value (the C is defined everywhere: `s32` sums, `player_group`
//! checked before indexing). Limit: `sim_apply_effects` takes at most 255 effects (`u8` count).

use mp_core::effects::*;
use mp_core::sim_state::{Country, Effect};
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, compare, refc};

const MODULE: &str = "effects";

fn keys(calls: &mut Calls, key: u8) {
    let input = || format!("key={key}");
    calls.tick("sim_effect_elec");
    check(compare(
        MODULE,
        "sim_effect_elec",
        input,
        "return",
        refc::effects::elec(key),
        sim_effect_elec(key),
    ));
    calls.tick("sim_effect_scale");
    check(compare(
        MODULE,
        "sim_effect_scale",
        input,
        "return",
        refc::effects::scale(key),
        sim_effect_scale(key),
    ));
}

/// Both countries take the same effect.
fn apply(calls: &mut Calls, c: &mut Country, rust: &mut Country, key: u8, value: i8) {
    let before = *c;
    refc::effects::apply(c, key, value);
    sim_apply_effect(rust, key, value);
    calls.tick("sim_apply_effect");
    let input = || format!("key={key}, value={value}, before={before:?}");
    check(compare_country(MODULE, "sim_apply_effect", &input, c, rust));
}

fn apply_all(calls: &mut Calls, c: &mut Country, rust: &mut Country, list: &[Effect]) {
    let before = *c;
    refc::effects::apply_all(c, list);
    sim_apply_effects(rust, list);
    calls.tick("sim_apply_effects");
    let input = || format!("effects={list:?}, before={before:?}");
    check(compare_country(
        MODULE,
        "sim_apply_effects",
        &input,
        c,
        rust,
    ));
}

/// Mostly known keys, some unknown ones.
fn key(g: &mut Gen) -> u8 {
    if g.below(8) == 0 {
        g.any_u8()
    } else {
        g.below(u32::from(EFF_COUNT) + 1) as u8
    }
}

fn value(g: &mut Gen) -> i8 {
    match g.below(8) {
        0 => i8::MIN,
        1 => i8::MAX,
        _ => g.any_i8(),
    }
}

/// Every key with every value, on each state at the bounds; every list length.
#[test]
fn bounds_of_all_arguments() {
    let mut calls = Calls::default();
    let mut g = Gen::new(1);
    let states: Vec<Country> = bounds()
        .into_iter()
        .chain([g.realistic(), g.wild()])
        .collect();
    for k in 0..=u8::MAX {
        keys(&mut calls, k);
        for v in i8::MIN..=i8::MAX {
            for s in &states {
                let (mut c, mut rust) = (*s, *s);
                apply(&mut calls, &mut c, &mut rust, k, v);
            }
        }
    }
    let list: Vec<Effect> = (0..255)
        .map(|_| Effect {
            key: key(&mut g),
            value: value(&mut g),
        })
        .collect();
    for n in 0..=list.len() {
        for s in &states {
            let (mut c, mut rust) = (*s, *s);
            apply_all(&mut calls, &mut c, &mut rust, &list[..n]);
        }
    }
    calls.require("effects bounds", &["sim_apply_effect"], 400_000, 0);
}

/// Sequences of effects from random states: each call starts from the state left by the previous one.
#[test]
fn random_sequences() {
    let mut calls = Calls::default();
    let mut g = Gen::new(2);
    for _ in 0..40_000 {
        let mut c = g.country();
        let mut rust = c;
        for _ in 0..32 {
            if g.below(8) == 0 {
                let n = g.below(9) as usize;
                let list: Vec<Effect> = (0..n)
                    .map(|_| Effect {
                        key: key(&mut g),
                        value: value(&mut g),
                    })
                    .collect();
                apply_all(&mut calls, &mut c, &mut rust, &list);
            } else {
                let (k, v) = (key(&mut g), value(&mut g));
                apply(&mut calls, &mut c, &mut rust, k, v);
            }
        }
    }
    calls.require(
        "effects sequences",
        &["sim_apply_effect", "sim_apply_effects"],
        100_000,
        1_000_000,
    );
}
