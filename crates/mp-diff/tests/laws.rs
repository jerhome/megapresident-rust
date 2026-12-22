//! Differential tests of `laws`: C reference against `mp_core::laws`; return value, the whole `Country` and the
//! `out` bytes compared after every call. The 40 entries of `law_defs` are compared field by field, and
//! `law_get` as an index in its own table.
//!
//! Domain where the C is defined:
//! - `law_pending_turns`, `law_process_pending`: `n_pending <= 8`;
//! - everything else: every value (`law_can_propose` only compares `n_pending`; a law unknown in the queue is
//!   removed without effect).

use mp_core::laws::*;
use mp_core::sim_state::*;
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, compare, refc};

const MODULE: &str = "laws";

/// Compares one return value.
fn same<T: PartialEq + std::fmt::Debug>(
    calls: &mut Calls,
    function: &'static str,
    input: impl FnOnce() -> String,
    c: T,
    rust: T,
) {
    calls.tick(function);
    check(compare(MODULE, function, input, "return", c, rust));
}

#[test]
fn table_and_sizes() {
    let size = core::mem::size_of::<LawDef>() as u32;
    assert_eq!(refc::laws::sizes(), [size, u32::from(LOI_COUNT)]);
    for (i, (c, rust)) in refc::laws::defs().iter().zip(&LAW_DEFS).enumerate() {
        let input = || format!("law={i}");
        // No `..`: a field added to `LawDef` must be listed here.
        macro_rules! fields {
            ($($f:ident),*) => {{
                let LawDef { $($f),* } = *c;
                $(check(compare(MODULE, "law_defs", input, stringify!($f), $f, rust.$f));)*
            }};
        }
        fields!(
            id,
            cost,
            delay_q,
            orientation,
            n_effects,
            n_immediate,
            effects,
            immediate,
            sovereign
        );
    }
}

fn get(calls: &mut Calls, id: u8) {
    let rust = law_get(id).and_then(|l| LAW_DEFS.iter().position(|d| core::ptr::eq(d, l)));
    let input = || format!("id={id}");
    same(calls, "law_get", input, refc::laws::get(id), rust);
}

fn cost(calls: &mut Calls, c: &Country, law: &LawDef) {
    let input = || format!("pm={}, law={law:?}", c.pm);
    let (a, b) = (refc::laws::cost(c, law), law_cost(c, law));
    same(calls, "law_cost", input, a, b);
}

fn delay(calls: &mut Calls, c: &Country, law: &LawDef) -> u8 {
    let input = || format!("turns_per_year={}, law={law:?}", c.turns_per_year);
    let (a, b) = (refc::laws::delay_turns(c, law), law_delay_turns(c, law));
    same(calls, "law_delay_turns", input, a, b);
    a
}

fn adopted(calls: &mut Calls, c: &Country, id: u8) {
    let input = || format!("id={id}, mask={:x?}", c.laws_adopted.w);
    let (a, b) = (refc::laws::is_adopted(c, id), law_is_adopted(c, id));
    same(calls, "law_is_adopted", input, a, b);
}

fn pending(calls: &mut Calls, c: &Country, id: u8) -> u8 {
    let input = || format!("id={id}, n={}, pending={:?}", c.n_pending, c.pending);
    let (a, b) = (refc::laws::pending_turns(c, id), law_pending_turns(c, id));
    same(calls, "law_pending_turns", input, a, b);
    a
}

fn can_propose(calls: &mut Calls, seen: &mut Calls, c: &Country, id: u8) {
    let input = || format!("id={id}, country={c:?}");
    let a = refc::laws::can_propose(c, id);
    let b = law_can_propose(c, id);
    same(calls, "law_can_propose", input, a, b);
    seen.tick(match a {
        LAW_OK => "ok",
        LAW_ERR_ID => "err id",
        LAW_ERR_CP => "err cp",
        LAW_ERR_ADOPTED => "err adopted",
        LAW_ERR_FULL => "err full",
        LAW_ERR_STATE => "err state",
        LAW_ERR_COHAB => "err cohab",
        other => panic!("unexpected code {other}"),
    });
}

/// Applies the pending laws on both sides, from the same noise in `out`; returns their number.
fn process(calls: &mut Calls, c: &mut Country, rust: &mut Country, noise: u8) -> u8 {
    let start = *c;
    let (mut out_c, mut out_rust) = ([noise; 8], [noise; 8]);
    let a = refc::laws::process_pending(c, &mut out_c);
    let b = law_process_pending(rust, &mut out_rust);
    let input = || format!("noise={noise}, before={start:?}");
    same(calls, "law_process_pending", input, a, b);
    let name = "law_process_pending";
    check(compare(MODULE, name, input, "out", out_c, out_rust));
    // Bytes past the count are left as they were.
    assert_eq!(out_rust[usize::from(a)..], [noise; 8][usize::from(a)..]);
    // The whole queue is compared, the stale entries past `n_pending` included.
    check(compare_country(MODULE, name, &input, c, rust));
    a
}

/// A state of the domain, with the fields that the module reads pushed towards their interesting values.
fn state(g: &mut Gen) -> Country {
    let mut c = g.country();
    c.n_pending = match g.below(8) {
        0 => SIM_MAX_PENDING as u8,
        _ => g.below(SIM_MAX_PENDING as u32 + 1) as u8,
    };
    if g.below(2) == 0 {
        c.status = STATUS_PLAYING;
    }
    if g.below(2) == 0 {
        for p in c.pending.iter_mut() {
            // Known and unknown laws, delays 0, 1, 2 and more.
            p.law = match g.below(8) {
                0 => g.any_u8(),
                _ => g.below(u32::from(LOI_COUNT) + 4) as u8,
            };
            p.turns_left = match g.below(8) {
                0 => g.any_u8(),
                _ => g.below(3) as u8,
            };
        }
    }
    c
}

/// An id that is often a law, sometimes anything.
fn law_id(g: &mut Gen) -> u8 {
    match g.below(8) {
        0 => g.any_u8(),
        _ => g.below(u32::from(LOI_COUNT)) as u8,
    }
}

/// A fabricated law: any byte in any field.
fn fabricated(g: &mut Gen) -> LawDef {
    let mut law = LawDef {
        id: g.any_u8(),
        cost: g.any_u8(),
        delay_q: g.any_u8(),
        orientation: g.any_i8(),
        n_effects: g.any_u8(),
        n_immediate: g.any_u8(),
        sovereign: g.any_u8(),
        ..LawDef::default()
    };
    for e in law.effects.iter_mut().chain(law.immediate.iter_mut()) {
        *e = Effect {
            key: g.any_u8(),
            value: g.any_i8(),
        };
    }
    law
}

#[test]
fn cost_and_delay() {
    let mut calls = Calls::default();
    let mut g = Gen::new(61);
    let mut c = g.realistic();
    let (mut zero_delay, mut reduced) = (0u32, 0u32);
    for x in 0..=u8::MAX {
        for y in 0..=u8::MAX {
            let mut law = fabricated(&mut g);
            (law.cost, c.pm) = (x, y);
            cost(&mut calls, &c, &law);
            reduced += u32::from(law_cost(&c, &law) != x);
            (law.delay_q, c.turns_per_year) = (x, y);
            zero_delay += u32::from(delay(&mut calls, &c, &law) == 0);
        }
    }
    for c in bounds() {
        for law in &LAW_DEFS {
            cost(&mut calls, &c, law);
            delay(&mut calls, &c, law);
        }
    }
    // A `u16` delay of 256 or a multiple is cut to 0 (the zero test comes before).
    assert!(zero_delay > 0 && reduced > 0);
    calls.require("laws cost", &["law_cost", "law_delay_turns"], 65_536, 0);
}

#[test]
fn bounds_of_all_arguments() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(62);
    for id in 0..=u8::MAX {
        get(&mut calls, id);
    }
    let mut states: Vec<Country> = bounds().to_vec();
    states.extend((0..2_000).map(|_| g.country()));
    for s in &states {
        for id in 0..=u8::MAX {
            adopted(&mut calls, s, id);
            can_propose(&mut calls, &mut seen, s, id);
        }
        let mut q = *s;
        q.n_pending %= SIM_MAX_PENDING as u8 + 1;
        for id in 0..=u8::MAX {
            pending(&mut calls, &q, id);
        }
        let (mut c, mut rust) = (q, q);
        process(&mut calls, &mut c, &mut rust, g.any_u8());
    }
    // Every CP around the cost, for every law and both profiles of prime minister.
    for law in 0..LOI_COUNT {
        for cp in 0..16 {
            for pm in 0..5 {
                for cohab in [0, 1] {
                    let mut c = g.realistic();
                    (c.cp, c.pm, c.cohab, c.status) = (cp, pm, cohab, STATUS_PLAYING);
                    c.n_pending = if cp % 5 == 0 { 8 } else { 3 };
                    can_propose(&mut calls, &mut seen, &c, law);
                }
            }
        }
    }
    // Queues of 0 to 8 laws, all due, none due, unknown laws.
    let mut counts = [0u32; SIM_MAX_PENDING + 1];
    for n in 0..=SIM_MAX_PENDING as u8 {
        for turns in [0, 1, 2, u8::MAX] {
            for first in [0, 17, 33, LOI_COUNT, u8::MAX - 7] {
                let mut s = g.realistic();
                s.n_pending = n;
                for (i, p) in (0u8..).zip(s.pending.iter_mut()) {
                    (p.law, p.turns_left) = (first.wrapping_add(i), turns);
                }
                let (mut c, mut rust) = (s, s);
                for _ in 0..3 {
                    let done = process(&mut calls, &mut c, &mut rust, 0xAA);
                    counts[usize::from(done)] += 1;
                }
            }
        }
    }
    assert!(counts.iter().all(|&n| n > 0), "counts seen: {counts:?}");
    seen.require(
        "law_can_propose outcomes",
        &[
            "ok",
            "err id",
            "err cp",
            "err adopted",
            "err full",
            "err state",
            "err cohab",
        ],
        1,
        0,
    );
    calls.require(
        "laws bounds",
        &["law_is_adopted", "law_can_propose", "law_pending_turns"],
        500_000,
        1_000_000,
    );
}

/// Turns of one queue: it empties while new laws come in.
#[test]
fn sequences() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut counts = [0u32; SIM_MAX_PENDING + 1];
    let mut waiting = 0u32;
    let mut g = Gen::new(63);
    for _ in 0..10_000 {
        let mut c = state(&mut g);
        let mut rust = c;
        for _ in 0..20 {
            let id = law_id(&mut g);
            adopted(&mut calls, &c, id);
            can_propose(&mut calls, &mut seen, &c, id);
            // A queued law half of the time, else any id.
            let queued = match g.below(2) {
                0 if c.n_pending > 0 => c.pending[g.below(u32::from(c.n_pending)) as usize].law,
                _ => id,
            };
            waiting += u32::from(pending(&mut calls, &c, queued) != 0);
            counts[usize::from(process(&mut calls, &mut c, &mut rust, g.any_u8()))] += 1;
            if usize::from(c.n_pending) < SIM_MAX_PENDING {
                let p = state(&mut g).pending[0];
                for s in [&mut c, &mut rust] {
                    s.pending[usize::from(s.n_pending)] = p;
                    s.n_pending += 1;
                }
            }
        }
    }
    assert!(waiting > 0);
    assert!(
        counts[..SIM_MAX_PENDING].iter().all(|&n| n > 0),
        "counts seen: {counts:?}"
    );
    calls.require(
        "laws sequences",
        &[
            "law_is_adopted",
            "law_can_propose",
            "law_pending_turns",
            "law_process_pending",
        ],
        200_000,
        0,
    );
}
