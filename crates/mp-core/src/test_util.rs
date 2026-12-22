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
