//! Translation of `src/sim/events.c` / `events.h` (reference tag v4.1).
//!
//! The data (`events_data.c`) stays in C: the functions that need it take the table as a
//! parameter.

use crate::effects::sim_apply_effects;
use crate::sim::sim_popularity;
use crate::sim_state::*;

/// Number of events (`events_ids.h`, generated).
pub const EVT_COUNT: u8 = 51;
pub const EVENT_MAX_CHOICES: usize = 3;
pub const EVENT_MAX_EFFECTS: usize = 6;
/// Events that fit in `events_done` and `events_done_hi`.
pub const EVENT_CAPACITY: u8 = 64;

const _: () = assert!(EVT_COUNT <= EVENT_CAPACITY);

// Variable tested by a condition (`EVV_*`, events.h). `EVV_NONE`: unconditional event.
pub const EVV_NONE: u8 = 0;
pub const EVV_TENSION: u8 = 1;
pub const EVV_SCANDALE: u8 = 2;
pub const EVV_DEFIANCE: u8 = 3;
pub const EVV_CP: u8 = 4;
pub const EVV_POPULARITE: u8 = 5;
pub const EVV_CHOMAGE: u8 = 6;
pub const EVV_DETTE: u8 = 7;
pub const EVV_CROISSANCE: u8 = 8;
pub const EVV_SOCIAL: u8 = 9;
pub const EVV_ECONOMIE: u8 = 10;
pub const EVV_TECHNOLOGIE: u8 = 11;
pub const EVV_ECOLOGIE: u8 = 12;
pub const EVV_SECURITE: u8 = 13;

// Condition operator (`EVO_*`, events.h).
pub const EVO_GT: u8 = 0;
pub const EVO_GE: u8 = 1;
pub const EVO_LT: u8 = 2;
pub const EVO_LE: u8 = 3;

/// `SIM_TURNS_PER_YEAR_V0` (sim.h:19).
const TURNS_PER_YEAR_V0: u8 = 4;

/// Condition of an event; `value` is in internal units.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventCond {
    pub var: u8,
    pub op: u8,
    pub value: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventChoice {
    pub n_effects: u8,
    pub effects: [Effect; EVENT_MAX_EFFECTS],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventDef {
    pub id: u8,
    pub weight: u8,
    pub cond: EventCond,
    pub n_choices: u8,
    pub choices: [EventChoice; EVENT_MAX_CHOICES],
}

/// `event_defs` (events.h).
pub type EventDefs = [EventDef; EVT_COUNT as usize];

/// `None` if `id` is invalid.
pub fn event_get(defs: &EventDefs, id: u8) -> Option<&EventDef> {
    defs.get(id as usize)
}

/// Value of a condition variable, in internal units; 0 if unknown.
pub fn events_var_value(c: &Country, var: u8) -> i16 {
    match var {
        EVV_TENSION => c.gauges[JAUGE_TENSION as usize] as i16,
        EVV_SCANDALE => c.gauges[JAUGE_SCANDALE as usize] as i16,
        EVV_DEFIANCE => c.gauges[JAUGE_DEFIANCE as usize] as i16,
        EVV_CP => c.cp as i16,
        EVV_POPULARITE => sim_popularity(c),
        EVV_CHOMAGE => c.unemployment,
        EVV_DETTE => c.debt,
        EVV_CROISSANCE => c.growth,
        EVV_SOCIAL => c.pillars[PIL_SOCIAL as usize],
        EVV_ECONOMIE => c.pillars[PIL_ECONOMIE as usize],
        EVV_TECHNOLOGIE => c.pillars[PIL_TECHNOLOGIE as usize],
        EVV_ECOLOGIE => c.pillars[PIL_ECOLOGIE as usize],
        EVV_SECURITE => c.pillars[PIL_SECURITE as usize],
        _ => 0,
    }
}

/// 1 if the condition of the event holds (always without a condition).
pub fn events_cond_ok(c: &Country, e: &EventDef) -> u8 {
    if e.cond.var == EVV_NONE {
        return 1;
    }
    let v = events_var_value(c, e.cond.var);
    (match e.cond.op {
        EVO_GT => v > e.cond.value,
        EVO_GE => v >= e.cond.value,
        EVO_LT => v < e.cond.value,
        _ => v <= e.cond.value, // unknown operators too (events.c:41)
    }) as u8
}

// events.c:45-55: ids from EVENT_CAPACITY up are undefined in C (shift of 32 or more); the
// wrapping shifts only avoid a panic.

/// "Already drawn" bit of an event.
pub fn events_done_get(c: &Country, id: u8) -> u8 {
    if id < 32 {
        (c.events_done.wrapping_shr(id as u32) & 1) as u8
    } else {
        (c.events_done_hi.wrapping_shr(id as u32 - 32) & 1) as u8
    }
}

/// Sets the "already drawn" bit of an event.
pub fn events_done_set(c: &mut Country, id: u8) {
    if id < 32 {
        c.events_done |= 1u32.wrapping_shl(id as u32);
    } else {
        c.events_done_hi |= 1u32.wrapping_shl(id as u32 - 32);
    }
}

/// 1 if the event can be drawn now: condition true and not the previous one; an unconditional
/// event is drawn once per mandate, a conditional one can come back.
pub fn events_eligible(defs: &EventDefs, c: &Country, id: u8) -> u8 {
    let Some(e) = event_get(defs, id) else {
        return 0;
    };
    // last_event is id + 1, compared as int (events.c:61).
    if c.last_event as i32 == id as i32 + 1 {
        return 0;
    }
    if e.cond.var == EVV_NONE && events_done_get(c, id) != 0 {
        return 0;
    }
    events_cond_ok(c, e)
}

/// Chance (in %) of an event this turn: 100 at 4 turns a year, 33 at 12.
pub fn events_chance_pct(c: &Country) -> u8 {
    let tpy = if c.turns_per_year != 0 {
        c.turns_per_year
    } else {
        TURNS_PER_YEAR_V0
    };
    let pct = (100 * TURNS_PER_YEAR_V0 as i32 / tpy as i32) as u16;
    (if pct > 100 { 100 } else { pct }) as u8
}

/// Draws the event of the turn from `c.rng` and marks it: its id, or -1 if there is none.
pub fn events_draw(defs: &EventDefs, c: &mut Country) -> i16 {
    if c.turn == 0 {
        return -1; // never on the very first turn, and no random draw
    }
    let roll = c.rng.below(100) as u8;
    if roll >= events_chance_pct(c) {
        return -1;
    }

    let mut total: u16 = 0;
    // The draw below does not change what is eligible: each condition is evaluated once.
    let mut eligible = [false; EVT_COUNT as usize];
    for ((i, e), ok) in (0..EVT_COUNT).zip(defs).zip(&mut eligible) {
        *ok = events_eligible(defs, c, i) != 0;
        if *ok {
            total = total.wrapping_add(e.weight as u16);
        }
    }
    if total == 0 {
        return -1;
    }

    let mut pick = c.rng.below(total);
    for ((i, e), ok) in (0..EVT_COUNT).zip(defs).zip(eligible) {
        if !ok {
            continue;
        }
        if pick < e.weight as u16 {
            events_done_set(c, i);
            c.last_event = i + 1;
            return i as i16;
        }
        pick = pick.wrapping_sub(e.weight as u16);
    }
    -1 // unreachable
}

/// Applies the effects of a choice: 1 if done, 0 if the id or the choice is invalid.
pub fn events_choose(defs: &EventDefs, c: &mut Country, event_id: u8, choice: u8) -> u8 {
    let Some(e) = event_get(defs, event_id) else {
        return 0;
    };
    if choice >= e.n_choices {
        return 0;
    }
    // Counts beyond the arrays read out of bounds in C; the generated table has none.
    let Some(ch) = e.choices.get(choice as usize) else {
        return 0;
    };
    let n = (ch.n_effects as usize).min(EVENT_MAX_EFFECTS);
    sim_apply_effects(c, &ch.effects[..n]);
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::EFF_CP;
    use crate::rng::Rng;

    /// Table where no event is eligible on the default country (tension 0).
    fn closed() -> EventDefs {
        let mut defs = [EventDef::default(); EVT_COUNT as usize];
        for e in &mut defs {
            e.weight = 1;
            e.cond = EventCond {
                var: EVV_TENSION,
                op: EVO_GT,
                value: 100,
            };
        }
        defs
    }

    fn open(e: &mut EventDef) {
        e.cond = EventCond::default();
    }

    fn country() -> Country {
        Country {
            turn: 1,
            turns_per_year: 4,
            rng: Rng { state: 12345 },
            ..Country::default()
        }
    }

    #[test]
    fn get_checks_the_id() {
        let defs = closed();
        assert!(event_get(&defs, 0).is_some());
        assert!(event_get(&defs, EVT_COUNT - 1).is_some());
        assert!(event_get(&defs, EVT_COUNT).is_none());
        assert!(event_get(&defs, 255).is_none());
    }

    #[test]
    fn variables() {
        let mut c = country();
        c.gauges = [1, 2, 3];
        c.cp = 4;
        c.opinion = [500; 5];
        c.unemployment = 6;
        c.debt = 7;
        c.growth = -8;
        c.pillars = [9, 10, 11, 12, 13, 14];
        let got: [i16; 16] = core::array::from_fn(|v| events_var_value(&c, v as u8));
        assert_eq!(got, [0, 1, 2, 3, 4, 500, 6, 7, -8, 9, 10, 11, 12, 13, 0, 0]);
        assert_eq!(events_var_value(&c, 255), 0);
    }

    #[test]
    fn operators_around_the_threshold() {
        let mut c = country();
        let mut e = EventDef::default();
        e.cond.var = EVV_DETTE;
        e.cond.value = -5;
        for (op, want) in [
            (EVO_GT, [0, 0, 1]),
            (EVO_GE, [0, 1, 1]),
            (EVO_LT, [1, 0, 0]),
            (EVO_LE, [1, 1, 0]),
            (4, [1, 1, 0]),
            (255, [1, 1, 0]),
        ] {
            e.cond.op = op;
            let got = [-6, -5, -4].map(|debt| {
                c.debt = debt;
                events_cond_ok(&c, &e)
            });
            assert_eq!(got, want, "op {op}");
        }
        e.cond.var = EVV_NONE;
        assert_eq!(events_cond_ok(&c, &e), 1);
    }

    #[test]
    fn done_bits() {
        for (id, lo, hi) in [
            (0, 1, 0),
            (31, 1 << 31, 0),
            (32, 0, 1),
            (50, 0, 1 << 18),
            (63, 0, 1 << 31),
        ] {
            let mut c = country();
            assert_eq!(events_done_get(&c, id), 0);
            events_done_set(&mut c, id);
            assert_eq!((c.events_done, c.events_done_hi), (lo, hi), "id {id}");
            assert_eq!(events_done_get(&c, id), 1);
        }
    }

    #[test]
    fn eligibility() {
        let mut defs = closed();
        open(&mut defs[3]);
        let mut c = country();
        assert_eq!(events_eligible(&defs, &c, 3), 1);
        assert_eq!(events_eligible(&defs, &c, 4), 0);
        assert_eq!(events_eligible(&defs, &c, EVT_COUNT), 0);
        c.last_event = 4;
        assert_eq!(events_eligible(&defs, &c, 3), 0);
        c.last_event = 0;
        events_done_set(&mut c, 3);
        assert_eq!(events_eligible(&defs, &c, 3), 0);
        // A conditional event comes back.
        c.gauges[0] = 101;
        events_done_set(&mut c, 4);
        assert_eq!(events_eligible(&defs, &c, 4), 1);
        // 255 + 1 does not wrap to 0.
        c.last_event = 0;
        assert_eq!(events_eligible(&defs, &c, 255), 0);
    }

    #[test]
    fn chance() {
        let got = [0, 1, 3, 4, 5, 12, 255].map(|tpy| {
            events_chance_pct(&Country {
                turns_per_year: tpy,
                ..Country::default()
            })
        });
        assert_eq!(got, [100, 100, 100, 100, 80, 33, 1]);
    }

    #[test]
    fn first_turn_draws_nothing() {
        let mut defs = closed();
        open(&mut defs[0]);
        let mut c = country();
        c.turn = 0;
        let before = c;
        assert_eq!(events_draw(&defs, &mut c), -1);
        assert_eq!(c, before);
    }

    #[test]
    fn failed_roll_or_nothing_eligible_draws_once() {
        let mut once = country().rng;
        once.below(100);

        let mut c = country();
        assert_eq!(events_draw(&closed(), &mut c), -1);
        assert_eq!(c.rng, once);
        assert_eq!(c.last_event, 0);

        // At 255 turns a year the chance is 1 %; this seed rolls higher.
        let mut defs = closed();
        open(&mut defs[0]);
        let mut c = country();
        c.turns_per_year = 255;
        let mut r = c.rng;
        assert!(r.below(100) >= 1);
        assert_eq!(events_draw(&defs, &mut c), -1);
        assert_eq!(c.rng, once);
        assert_eq!((c.events_done, c.last_event), (0, 0));
    }

    #[test]
    fn draw_follows_weights_and_marks() {
        let mut defs = closed();
        for (i, w) in [(2, 3), (40, 5), (50, 2)] {
            open(&mut defs[i]);
            defs[i].weight = w;
        }
        let mut seen = [0u32; 3];
        for seed in 1..2000 {
            let mut c = country();
            c.rng.seed(seed);
            let mut r = c.rng;
            r.below(100);
            let pick = r.below(10);
            let want = match pick {
                0..3 => 2,
                3..8 => 40,
                _ => 50,
            };
            assert_eq!(events_draw(&defs, &mut c), want);
            assert_eq!(c.rng, r);
            assert_eq!(c.last_event as i16, want + 1);
            assert_eq!(events_done_get(&c, want as u8), 1);
            seen[[2, 40, 50].iter().position(|&i| i == want).unwrap()] += 1;
        }
        assert!(seen.iter().all(|&n| n > 0));
    }

    #[test]
    fn last_event_is_excluded_from_the_total() {
        let mut defs = closed();
        open(&mut defs[0]);
        open(&mut defs[50]);
        let mut c = country();
        c.last_event = 51;
        assert_eq!(events_draw(&defs, &mut c), 0);
        assert_eq!(c.last_event, 1);
    }

    #[test]
    fn choose_applies_only_valid_choices() {
        let mut defs = closed();
        defs[7].n_choices = 2;
        for (k, ch) in defs[7].choices.iter_mut().enumerate() {
            ch.n_effects = 2;
            ch.effects = [Effect {
                key: EFF_CP,
                value: k as i8 + 1,
            }; EVENT_MAX_EFFECTS];
        }
        let mut c = country();
        let before = c;
        assert_eq!(events_choose(&defs, &mut c, EVT_COUNT, 0), 0);
        assert_eq!(events_choose(&defs, &mut c, 7, 2), 0);
        assert_eq!(events_choose(&defs, &mut c, 7, 255), 0);
        assert_eq!(events_choose(&defs, &mut c, 6, 0), 0);
        assert_eq!(c, before);
        assert_eq!(events_choose(&defs, &mut c, 7, 1), 1);
        assert_eq!(c.cp, 4);
    }
}
