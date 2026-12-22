//! Shared by the unit tests of the leaf functions: the hashes they expect were printed by a C
//! program running the reference (`src/sim/*.c` at v4.1) on the same generated inputs.

use crate::rng::Rng;
use crate::sim_state::*;

/// FNV-1a over 32-bit words.
pub struct Hash(pub u32);

impl Hash {
    pub fn new() -> Self {
        Hash(2_166_136_261)
    }

    pub fn add(&mut self, v: i32) {
        self.0 = (self.0 ^ v as u32).wrapping_mul(16_777_619);
    }
}

pub fn full(r: &mut Rng) -> i16 {
    (r.next_u32() >> 16) as i16
}

fn byte(r: &mut Rng) -> u8 {
    (r.next_u32() >> 16) as u8
}

/// Country with plausible fields, or any bit pattern if `wild`.
pub fn country(r: &mut Rng, wild: bool) -> Country {
    let mut c = Country::default();
    for o in c.opinion.iter_mut() {
        *o = if wild { full(r) } else { r.range(0, 1000) };
    }
    for g in c.gauges[1..].iter_mut().chain(c.relation.iter_mut()) {
        *g = if wild { byte(r) } else { r.below(101) as u8 };
    }
    for s in c.seats.iter_mut() {
        *s = if wild { full(r) as u16 } else { r.below(300) };
    }
    c.turn = byte(r);
    if wild {
        c.turns_per_year = 1 + r.below(255) as u8;
        c.orientation = byte(r);
        c.player_group = r.below(8) as u8;
    } else {
        c.turns_per_year = if r.below(2) != 0 { 12 } else { 4 };
        c.orientation = r.below(3) as u8;
        c.player_group = 1 + c.orientation;
    }
    c
}

/// `country` plus every field read by `opinion` and `economy`. Stays where the C is defined:
/// orientation < 3 and `debt - debt_start` at most 46 370.
pub fn state_country(r: &mut Rng, wild: bool) -> Country {
    let mut c = country(r, wild);
    let pick = |r: &mut Rng, lo: i16, hi: i16| if wild { full(r) } else { r.range(lo, hi) };
    c.growth = pick(r, -800, 800);
    c.unemployment = pick(r, 200, 2500);
    c.debt = pick(r, 0, 3000);
    c.debt_start = pick(r, 0, 3000);
    if c.debt as i32 - c.debt_start as i32 > 46_370 {
        c.debt_start = c.debt;
    }
    for p in c.pillars.iter_mut() {
        *p = pick(r, 0, 1000);
    }
    c.grace = pick(r, 0, 120);
    c.debt_acc = pick(r, -119, 119);
    c.acc_growth = pick(r, -11, 11);
    c.acc_unemp = pick(r, -11, 11);
    c.acc_tension = pick(r, -11, 11);
    for a in c.acc_opinion.iter_mut() {
        *a = pick(r, -11, 11);
    }
    c.gauges[0] = if wild { byte(r) } else { r.below(101) as u8 };
    c.orientation = r.below(3) as u8;
    for l in c.budget_lvl.iter_mut() {
        *l = if wild {
            byte(r) as i8
        } else {
            r.range(-2, 2) as i8
        };
    }
    c.pm = r.below(5) as u8;
    c.mandate = r.below(2) as u8;
    c.cohab = r.below(2) as u8;
    c.grace_pm = if wild { byte(r) } else { r.below(40) as u8 };
    c.rng.state = r.next_u32();
    c
}

/// Three countries for `opinion` and `economy`: A neutral, B in cohabitation during a second
/// mandate with a deficit budget, C booming.
pub fn named_cases() -> [Country; 3] {
    let a = Country {
        opinion: [500; 5],
        pillars: [500; 6],
        unemployment: 750,
        growth: 110,
        debt: 1100,
        debt_start: 1100,
        gauges: [20, 0, 0],
        turns_per_year: 4,
        orientation: ORIENT_GAUCHE,
        pm: PM_NONE,
        grace: 120,
        rng: Rng { state: 1 },
        ..Country::default()
    };
    let mut b = a;
    b.orientation = ORIENT_DROITE;
    b.pm = PM_TECHNOCRATE;
    b.mandate = 1;
    b.turn = 59;
    b.turns_per_year = 12;
    b.cohab = 1;
    b.debt = 1400;
    b.unemployment = 1200;
    b.growth = -300;
    b.pillars[0] = 77;
    b.gauges[1] = 55;
    b.gauges[2] = 61;
    b.budget_lvl = [2, 0, 0, 0, 0, -2];
    b.grace_pm = 15;
    let mut c = a;
    c.pm = PM_TECHNOCRATE;
    c.debt = 1300;
    c.debt_start = 1000;
    c.growth = 800;
    c.unemployment = 200;
    c.pillars = [1000; 6];
    c.budget_lvl = [2; 6];
    [a, b, c]
}

/// Three hand-made countries: A (4 turns a year), B (12), C (out-of-range orientation).
pub fn samples() -> [Country; 3] {
    let a = Country {
        opinion: [580, 530, 400, 480, 601],
        relation: [55, 80, 55, 30, 15],
        seats: [75, 140, 160, 120, 82],
        turn: 13,
        turns_per_year: 4,
        orientation: ORIENT_GAUCHE,
        player_group: GRP_G2,
        ..Country::default()
    };
    let mut b = a;
    b.orientation = ORIENT_DROITE;
    b.player_group = GRP_G4;
    b.turns_per_year = 12;
    b.turn = 59;
    b.gauges = [0, 80, 41];
    let mut c = b;
    c.orientation = 200;
    c.player_group = GRP_G3;
    c.turns_per_year = 60;
    c.turn = 255;
    c.opinion[1] = -1;
    c.opinion[3] = 0;
    c.gauges[1] = 100;
    [a, b, c]
}

/// `state_country` plus every field read by `cohab` and `actions`, within the bounds the C
/// needs (`cohab_group` and `player_group` < 5, `n_pending` <= 8).
pub fn action_country(r: &mut Rng) -> Country {
    let mut c = state_country(r, false);
    c.turn = r.below(70) as u8;
    c.player_group = r.below(5) as u8;
    c.cohab = (r.below(3) == 0) as u8;
    c.cohab_group = r.below(5) as u8;
    c.pm = r.below(5) as u8;
    c.pm_prev = r.below(4) as u8;
    c.cp = r.below(16) as u8;
    c.status = (r.below(8) == 0) as u8;
    c.referendum_done = (r.below(8) == 0) as u8;
    c.reshuffle_year = r.below(6) as u8;
    c.cohab_def_adj = 1;
    for s in c.seats.iter_mut() {
        *s = r.below(4) * 50;
    }
    c.n_pending = r.below(9) as u8;
    for p in c.pending.iter_mut() {
        p.law = r.below(40) as u8;
        p.turns_left = r.below(8) as u8;
    }
    for w in c.laws_adopted.w.iter_mut() {
        let a = r.next_u32();
        *w = a & r.next_u32();
    }
    if r.below(8) == 0 {
        c.laws_adopted.w = [u32::MAX; 2];
        let id = r.below(40);
        c.laws_adopted.w[(id >> 5) as usize] ^= 1 << (id & 31);
    }
    c.gov_laws = if r.below(4) == 0 {
        255
    } else {
        r.below(10) as u8
    };
    c.cohabitations = if r.below(4) == 0 {
        255
    } else {
        r.below(10) as u8
    };
    c
}

/// Every field written by `cohab` and `actions`.
pub fn hash_state(h: &mut Hash, c: &Country) {
    for v in c.opinion.iter().chain(&c.pillars) {
        h.add(*v as i32);
    }
    h.add(c.growth as i32);
    h.add(c.unemployment as i32);
    h.add(c.debt as i32);
    for v in c.gauges.iter().chain(&c.relation) {
        h.add(*v as i32);
    }
    for v in [
        c.cp,
        c.pm,
        c.pm_prev,
        c.cohab,
        c.cohab_group,
        c.cohab_def_adj as u8,
        c.cohabitations,
        c.gov_laws,
        c.referendum_done,
        c.reshuffle_year,
        c.grace_pm,
        c.n_pending,
    ] {
        h.add(v as i32);
    }
    for p in &c.pending {
        h.add(p.law as i32);
        h.add(p.turns_left as i32);
    }
    h.add(c.laws_adopted.w[0] as i32);
    h.add(c.laws_adopted.w[1] as i32);
    h.add(c.rng.state as i32);
}
