//! Differential tests of `events`: C reference against `mp_core::events`; return value and the whole `Country`
//! compared after every call.
//!
//! The Rust functions take the event table as a parameter: they get the generated table of the C
//! (`ref_event_defs`), as `mp-ffi` does in the ROM. `event_get` is compared as an index in that table.
//!
//! Domain where the C is defined:
//! - `events_done_get`, `events_done_set`: `id < 64` (shift);
//! - `events_cond_ok`: the fabricated `EventDef` keep `n_choices <= 3` and `n_effects <= 6`;
//! - everything else: every value (`turns_per_year == 0` included, the C replaces it).

use mp_core::events::*;
use mp_core::sim_state::*;
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, compare, refc};

const MODULE: &str = "events";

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

fn get(calls: &mut Calls, id: u8) {
    let defs = refc::events::defs();
    let rust = event_get(defs, id).and_then(|e| defs.iter().position(|d| core::ptr::eq(d, e)));
    let input = || format!("id={id}");
    same(calls, "event_get", input, refc::events::get(id), rust);
}

fn var_value(calls: &mut Calls, c: &Country, var: u8) {
    let input = || format!("var={var}, country={c:?}");
    let (a, b) = (refc::events::var_value(c, var), events_var_value(c, var));
    same(calls, "events_var_value", input, a, b);
}

fn cond_ok(calls: &mut Calls, c: &Country, e: &EventDef) -> u8 {
    let input = || format!("e={e:?}, country={c:?}");
    let (a, b) = (refc::events::cond_ok(c, e), events_cond_ok(c, e));
    same(calls, "events_cond_ok", input, a, b);
    a
}

fn done(calls: &mut Calls, start: &Country, id: u8) {
    let input = || format!("id={id}, before={start:?}");
    let (a, b) = (
        refc::events::done_get(start, id),
        events_done_get(start, id),
    );
    same(calls, "events_done_get", input, a, b);
    let (mut c, mut rust) = (*start, *start);
    refc::events::done_set(&mut c, id);
    events_done_set(&mut rust, id);
    calls.tick("events_done_set");
    check(compare_country(
        MODULE,
        "events_done_set",
        &input,
        &c,
        &rust,
    ));
}

fn eligible(calls: &mut Calls, c: &Country, id: u8) -> u8 {
    let input = || format!("id={id}, country={c:?}");
    let a = refc::events::eligible(c, id);
    let b = events_eligible(refc::events::defs(), c, id);
    same(calls, "events_eligible", input, a, b);
    a
}

fn chance(calls: &mut Calls, c: &Country) {
    let input = || format!("turns_per_year={}", c.turns_per_year);
    let (a, b) = (refc::events::chance_pct(c), events_chance_pct(c));
    same(calls, "events_chance_pct", input, a, b);
}

/// What `events_draw` did: the drawn event, or the cause of the -1.
struct Outcomes {
    seen: Calls,
    drawn: [u32; EVT_COUNT as usize],
}

impl Outcomes {
    fn new() -> Self {
        Outcomes {
            seen: Calls::default(),
            drawn: [0; EVT_COUNT as usize],
        }
    }

    fn require_all(&self) {
        self.seen.require(
            "events_draw outcomes",
            &[
                "first turn",
                "failed roll",
                "nothing eligible",
                "event",
                "choice applied",
                "choice refused",
            ],
            1,
            0,
        );
        for (id, n) in self.drawn.iter().enumerate() {
            assert!(*n > 0, "event {id} never drawn");
        }
    }
}

fn draw(calls: &mut Calls, o: &mut Outcomes, c: &mut Country, rust: &mut Country) -> i16 {
    let start = *c;
    let a = refc::events::draw(c);
    let b = events_draw(refc::events::defs(), rust);
    let input = || format!("before={start:?}");
    same(calls, "events_draw", input, a, b);
    check(compare_country(MODULE, "events_draw", &input, c, rust));
    if let Ok(id) = usize::try_from(a) {
        o.drawn[id] += 1;
        o.seen.tick("event");
    } else if start.turn == 0 {
        assert_eq!(c.rng, start.rng);
        o.seen.tick("first turn");
    } else {
        let mut once = start.rng;
        let roll = once.below(100) as u8;
        assert_eq!(c.rng, once);
        o.seen.tick(if roll >= events_chance_pct(&start) {
            "failed roll"
        } else {
            "nothing eligible"
        });
    }
    a
}

fn choose(
    calls: &mut Calls,
    o: &mut Outcomes,
    c: &mut Country,
    rust: &mut Country,
    id: u8,
    choice: u8,
) {
    let start = *c;
    let a = refc::events::choose(c, id, choice);
    let b = events_choose(refc::events::defs(), rust, id, choice);
    let input = || format!("id={id}, choice={choice}, before={start:?}");
    same(calls, "events_choose", input, a, b);
    check(compare_country(MODULE, "events_choose", &input, c, rust));
    o.seen.tick(if a == 0 {
        "choice refused"
    } else {
        "choice applied"
    });
}

#[test]
fn table_and_sizes() {
    let size = core::mem::size_of::<EventDef>() as u32;
    assert_eq!(refc::events::sizes(), [size, u32::from(EVT_COUNT)]);
    for (i, e) in refc::events::defs().iter().enumerate() {
        assert_eq!(usize::from(e.id), i);
        assert!(usize::from(e.n_choices) <= EVENT_MAX_CHOICES, "event {i}");
        for ch in &e.choices {
            assert!(usize::from(ch.n_effects) <= EVENT_MAX_EFFECTS, "event {i}");
        }
    }
}

#[test]
fn bounds_of_all_arguments() {
    let mut calls = Calls::default();
    let mut o = Outcomes::new();
    let mut g = Gen::new(51);
    for id in 0..=u8::MAX {
        get(&mut calls, id);
    }
    let mut states: Vec<Country> = bounds().to_vec();
    states.extend((0..1_000).map(|_| g.country()));
    for (k, s) in states.iter().enumerate() {
        for var in 0..=u8::MAX {
            var_value(&mut calls, s, var);
        }
        for id in 0..64 {
            done(&mut calls, s, id);
        }
        for id in 0..=u8::MAX {
            eligible(&mut calls, s, id);
            // Every choice of the table, one past the last and the bounds.
            for choice in [0, 1, 2, 3, 127, 128, u8::MAX] {
                let (mut c, mut rust) = (*s, *s);
                choose(&mut calls, &mut o, &mut c, &mut rust, id, choice);
            }
        }
        chance(&mut calls, s);
        let (mut c, mut rust) = (*s, *s);
        draw(&mut calls, &mut o, &mut c, &mut rust);
        // Every (id, choice) pair on a few states.
        if k < 8 {
            for id in 0..=u8::MAX {
                for choice in 0..=u8::MAX {
                    let (mut c, mut rust) = (*s, *s);
                    choose(&mut calls, &mut o, &mut c, &mut rust, id, choice);
                }
            }
        }
    }
    calls.require(
        "events bounds",
        &[
            "events_var_value",
            "events_done_set",
            "events_eligible",
            "events_choose",
        ],
        60_000,
        1_000_000,
    );
}

/// A fabricated `EventDef`: noise, counts inside the arrays.
fn fabricated(g: &mut Gen) -> EventDef {
    let mut e = EventDef {
        id: g.any_u8(),
        weight: g.any_u8(),
        n_choices: g.below(EVENT_MAX_CHOICES as u32 + 1) as u8,
        ..EventDef::default()
    };
    for ch in e.choices.iter_mut() {
        ch.n_effects = g.below(EVENT_MAX_EFFECTS as u32 + 1) as u8;
        for f in ch.effects.iter_mut() {
            *f = Effect {
                key: g.any_u8(),
                value: g.any_i8(),
            };
        }
    }
    e
}

/// Every (variable, operator), the threshold at the value and at 1 from it.
#[test]
fn conditions() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(52);
    for var in 0..=u8::MAX {
        for op in 0..=u8::MAX {
            let c = g.country();
            let v = events_var_value(&c, var);
            let mut e = fabricated(&mut g);
            for value in [
                v.wrapping_sub(1),
                v,
                v.wrapping_add(1),
                i16::MIN,
                i16::MAX,
                g.any_i16(),
            ] {
                e.cond = EventCond { var, op, value };
                let r = cond_ok(&mut calls, &c, &e);
                seen.tick(match (op, r) {
                    (EVO_GT, 0) => "gt false",
                    (EVO_GT, _) => "gt true",
                    (EVO_GE, 0) => "ge false",
                    (EVO_GE, _) => "ge true",
                    (EVO_LT, 0) => "lt false",
                    (EVO_LT, _) => "lt true",
                    (EVO_LE, 0) => "le false",
                    (EVO_LE, _) => "le true",
                    (_, 0) => "unknown false",
                    _ => "unknown true",
                });
            }
        }
    }
    // Every variable at the bounds of the state.
    for c in bounds() {
        for var in 0..=u8::MAX {
            for op in [0, 1, 2, 3, 4, u8::MAX] {
                let v = events_var_value(&c, var);
                for value in [v.wrapping_sub(1), v, v.wrapping_add(1)] {
                    let mut e = fabricated(&mut g);
                    e.cond = EventCond { var, op, value };
                    cond_ok(&mut calls, &c, &e);
                }
            }
        }
    }
    seen.require(
        "events_cond_ok outcomes",
        &[
            "gt false",
            "gt true",
            "ge false",
            "ge true",
            "lt false",
            "lt true",
            "le false",
            "le true",
            "unknown false",
            "unknown true",
        ],
        1,
        0,
    );
    calls.require("events conditions", &["events_cond_ok"], 390_000, 0);
}

/// Sets the field of a condition variable.
fn set_var(c: &mut Country, var: u8, v: i16) {
    let gauge = v.clamp(0, 255) as u8;
    match var {
        EVV_TENSION => c.gauges[JAUGE_TENSION as usize] = gauge,
        EVV_SCANDALE => c.gauges[JAUGE_SCANDALE as usize] = gauge,
        EVV_DEFIANCE => c.gauges[JAUGE_DEFIANCE as usize] = gauge,
        EVV_CP => c.cp = gauge,
        EVV_POPULARITE => c.opinion = [v; 5],
        EVV_CHOMAGE => c.unemployment = v,
        EVV_DETTE => c.debt = v,
        EVV_CROISSANCE => c.growth = v,
        EVV_SOCIAL => c.pillars[PIL_SOCIAL as usize] = v,
        EVV_ECONOMIE => c.pillars[PIL_ECONOMIE as usize] = v,
        EVV_TECHNOLOGIE => c.pillars[PIL_TECHNOLOGIE as usize] = v,
        EVV_ECOLOGIE => c.pillars[PIL_ECOLOGIE as usize] = v,
        EVV_SECURITE => c.pillars[PIL_SECURITE as usize] = v,
        _ => {}
    }
}

/// `c` with every condition of the table false.
fn close_conditions(mut c: Country) -> Country {
    let defs = refc::events::defs();
    for var in EVV_TENSION..=EVV_SECURITE {
        let on_var = || defs.iter().filter(move |e| e.cond.var == var);
        let value = on_var()
            .flat_map(|e| [-1, 0, 1].map(|d| e.cond.value + d))
            .chain([0])
            .find(|&v| {
                let mut t = c;
                set_var(&mut t, var, v);
                on_var().all(|e| events_cond_ok(&t, e) == 0)
            })
            .unwrap_or_else(|| panic!("variable {var}: no value closes every condition"));
        set_var(&mut c, var, value);
    }
    c
}

/// Every `turns_per_year`, every event drawn, the three causes of -1.
#[test]
fn draws() {
    let mut calls = Calls::default();
    let mut o = Outcomes::new();
    let mut g = Gen::new(53);
    for tpy in 0..=u8::MAX {
        for turn in 0..=u8::MAX {
            let mut s = g.realistic();
            (s.turns_per_year, s.turn) = (tpy, turn);
            chance(&mut calls, &s);
            let (mut c, mut rust) = (s, s);
            draw(&mut calls, &mut o, &mut c, &mut rust);
        }
    }
    // Each event alone: its condition true, the other ones false, the unconditional ones already drawn.
    for (id, e) in (0..EVT_COUNT).zip(refc::events::defs()) {
        let mut s = close_conditions(g.realistic());
        (s.turns_per_year, s.turn, s.last_event) = (4, 1, 0);
        (s.events_done, s.events_done_hi) = (u32::MAX, u32::MAX);
        for k in 0..8 {
            s.rng.seed(1000 + k);
            let (mut c, mut rust) = (s, s);
            assert_eq!(draw(&mut calls, &mut o, &mut c, &mut rust), -1);
        }
        if e.cond.var == EVV_NONE {
            if id < 32 {
                s.events_done &= !(1 << id);
            } else {
                s.events_done_hi &= !(1 << (id - 32));
            }
        } else {
            set_var(&mut s, e.cond.var, e.cond.value);
            for d in [-1, 1] {
                if events_cond_ok(&s, e) != 0 {
                    break;
                }
                set_var(&mut s, e.cond.var, e.cond.value + d);
            }
        }
        let mut alone = 0;
        for other in 0..EVT_COUNT {
            alone += u32::from(eligible(&mut calls, &s, other));
        }
        assert!(alone >= 1, "event {id} not eligible");
        for k in 0..64 {
            s.rng.seed(2000 + k);
            let (mut c, mut rust) = (s, s);
            draw(&mut calls, &mut o, &mut c, &mut rust);
            // Last one excluded, then drawn again.
            eligible(&mut calls, &c, id);
            draw(&mut calls, &mut o, &mut c, &mut rust);
        }
        for choice in 0..=e.n_choices {
            let (mut c, mut rust) = (s, s);
            choose(&mut calls, &mut o, &mut c, &mut rust, id, choice);
        }
    }
    o.require_all();
    calls.require("events draws", &["events_draw"], 65_000, 0);
}

/// Successive turns of one game: draw, choose, the other variables moving.
#[test]
fn sequences() {
    let mut calls = Calls::default();
    let mut o = Outcomes::new();
    let mut g = Gen::new(54);
    for _ in 0..12_000 {
        let mut c = g.country();
        let mut rust = c;
        for _ in 0..60 {
            let other = g.country();
            for s in [&mut c, &mut rust] {
                s.turn = s.turn.wrapping_add(1);
                if other.cp % 4 == 0 {
                    s.gauges = other.gauges;
                    s.unemployment = other.unemployment;
                    s.debt = other.debt;
                    s.growth = other.growth;
                }
            }
            let id = draw(&mut calls, &mut o, &mut c, &mut rust);
            if let Ok(id) = u8::try_from(id) {
                let choice = g.below(4) as u8;
                choose(&mut calls, &mut o, &mut c, &mut rust, id, choice);
            }
        }
    }
    o.require_all();
    calls.require(
        "events sequences",
        &["events_draw", "events_choose"],
        300_000,
        1_000_000,
    );
}
