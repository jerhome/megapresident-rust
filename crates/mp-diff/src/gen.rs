//! `Country` states for the sweeps: any bit pattern, game values, bounds. `turns_per_year` is never 0 in any of
//! them (the C divides by it). See the documentation of the crate for the index fields.

use std::array::from_fn;

use mp_core::events::EVT_COUNT;
use mp_core::rng::Rng;
use mp_core::sim_state::{Country, LawMask, PendingLaw};

use crate::Sweep;

/// Where the raw fields of a state come from.
trait Source {
    fn i8(&mut self) -> i8;
    fn u8(&mut self) -> u8;
    fn i16(&mut self) -> i16;
    fn u16(&mut self) -> u16;
    fn u32(&mut self) -> u32;
}

/// The bounds of each type.
#[derive(Clone, Copy, Debug)]
pub enum Level {
    Zero,
    One,
    /// Largest signed value; `MAX` of the unsigned types.
    Max,
    /// Smallest signed value; top bit alone for the unsigned types.
    Min,
    /// -1, which is also `MAX` of the unsigned types.
    Ones,
}

pub const LEVELS: [Level; 5] = [Level::Zero, Level::One, Level::Max, Level::Min, Level::Ones];

macro_rules! level {
    ($self:ident, $s:ty, $u:ty) => {
        match $self {
            Level::Zero => (0, 0),
            Level::One => (1, 1),
            Level::Max => (<$s>::MAX, <$u>::MAX),
            Level::Min => (<$s>::MIN, <$s>::MIN as $u),
            Level::Ones => (-1, <$u>::MAX),
        }
    };
}

impl Source for Level {
    fn i8(&mut self) -> i8 {
        level!(self, i8, u8).0
    }
    fn u8(&mut self) -> u8 {
        level!(self, i8, u8).1
    }
    fn i16(&mut self) -> i16 {
        level!(self, i16, u16).0
    }
    fn u16(&mut self) -> u16 {
        level!(self, i16, u16).1
    }
    fn u32(&mut self) -> u32 {
        level!(self, i32, u32).1
    }
}

/// Deterministic generator of states and arguments.
pub struct Gen(pub Sweep);

impl Source for Gen {
    fn i8(&mut self) -> i8 {
        self.0.next_u64() as i8
    }
    fn u8(&mut self) -> u8 {
        self.0.next_u64() as u8
    }
    fn i16(&mut self) -> i16 {
        self.0.next_u64() as i16
    }
    fn u16(&mut self) -> u16 {
        self.0.next_u64() as u16
    }
    fn u32(&mut self) -> u32 {
        self.0.next_u64() as u32
    }
}

/// Each field takes one of the bounds of its type, drawn independently.
struct Edges<'a>(&'a mut Gen);

impl Edges<'_> {
    fn level(&mut self) -> Level {
        LEVELS[self.0.below(LEVELS.len() as u32) as usize]
    }
}

impl Source for Edges<'_> {
    fn i8(&mut self) -> i8 {
        self.level().i8()
    }
    fn u8(&mut self) -> u8 {
        self.level().u8()
    }
    fn i16(&mut self) -> i16 {
        self.level().i16()
    }
    fn u16(&mut self) -> u16 {
        self.level().u16()
    }
    fn u32(&mut self) -> u32 {
        self.level().u32()
    }
}

fn raw(s: &mut impl Source) -> Country {
    let mut c = Country {
        opinion: from_fn(|_| s.i16()),
        growth: s.i16(),
        unemployment: s.i16(),
        debt: s.i16(),
        pillars: from_fn(|_| s.i16()),
        pillars_start: from_fn(|_| s.i16()),
        unemployment_start: s.i16(),
        debt_start: s.i16(),
        debt_acc: s.i16(),
        grace: s.i16(),
        acc_growth: s.i16(),
        acc_unemp: s.i16(),
        acc_tension: s.i16(),
        acc_opinion: from_fn(|_| s.i16()),
        gauges: from_fn(|_| s.u8()),
        cp: s.u8(),
        turn: s.u8(),
        turns_per_year: s.u8(),
        orientation: s.u8(),
        player_group: s.u8(),
        relation: from_fn(|_| s.u8()),
        relation_base: from_fn(|_| s.u8()),
        seats: from_fn(|_| s.u16()),
        laws_adopted: LawMask {
            w: from_fn(|_| s.u32()),
        },
        events_done: s.u32(),
        last_event: s.u8(),
        n_pending: s.u8(),
        pending: from_fn(|_| PendingLaw {
            law: s.u8(),
            turns_left: s.u8(),
        }),
        pm: s.u8(),
        difficulty: s.u8(),
        mandate: s.u8(),
        theme: s.u8(),
        budget: s.u8(),
        budget_done: s.u8(),
        art49_year: s.u8(),
        tv_turn: s.u8(),
        tv_fatigue: s.u8(),
        dissolve_turn: s.u8(),
        impeach: s.u8(),
        impeach_def: s.u8(),
        impeach_cool: s.u8(),
        status: s.u8(),
        censures: s.u8(),
        score_first: s.u16(),
        events_done_hi: s.u32(),
        senate: from_fn(|_| s.u16()),
        cohab: s.u8(),
        cohab_group: s.u8(),
        pm_prev: s.u8(),
        referendum_done: s.u8(),
        reshuffle_year: s.u8(),
        grace_pm: s.u8(),
        gov_laws: s.u8(),
        cohabitations: s.u8(),
        region_gap: from_fn(|_| s.i8()),
        budget_lvl: from_fn(|_| s.i8()),
        bud_amend_line: s.u8(),
        bud_amend_from: s.i8(),
        cohab_def_adj: s.i8(),
        rng: Rng { state: s.u32() },
    };
    if c.turns_per_year == 0 {
        c.turns_per_year = 1;
    }
    c
}

/// The states where every field is at the same bound.
pub fn bounds() -> [Country; 5] {
    LEVELS.map(|mut l| raw(&mut l))
}

impl Gen {
    pub fn new(seed: u64) -> Self {
        Gen(Sweep(seed))
    }

    pub fn below(&mut self, n: u32) -> u32 {
        (self.0.next_u64() % u64::from(n)) as u32
    }

    /// Value of `lo..=hi`.
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + self.below((hi - lo + 1) as u32) as i32
    }

    pub fn any_u8(&mut self) -> u8 {
        Source::u8(self)
    }

    pub fn any_i8(&mut self) -> i8 {
        Source::i8(self)
    }

    pub fn any_i16(&mut self) -> i16 {
        Source::i16(self)
    }

    pub fn any_u32(&mut self) -> u32 {
        Source::u32(self)
    }

    /// Any value of every field.
    pub fn wild(&mut self) -> Country {
        raw(self)
    }

    /// Every field at one of the bounds of its type.
    pub fn edge(&mut self) -> Country {
        raw(&mut Edges(self))
    }

    /// Values that a game can reach (ids and limits of the v4.1 headers).
    pub fn realistic(&mut self) -> Country {
        let tpy = if self.below(2) == 0 { 4 } else { 12 };
        let mut c = Country {
            turns_per_year: tpy,
            turn: self.range(0, 5 * i32::from(tpy)) as u8,
            ..Country::default()
        };
        macro_rules! fill {
            ($($field:ident: $lo:expr, $hi:expr;)*) => {
                $(for v in c.$field.iter_mut() { *v = self.range($lo, $hi) as _; })*
            };
        }
        macro_rules! set {
            ($($field:ident: $lo:expr, $hi:expr;)*) => {
                $(c.$field = self.range($lo, $hi) as _;)*
            };
        }
        fill! {
            opinion: 0, 1000; pillars: 0, 1000; pillars_start: 0, 1000; acc_opinion: -59, 59;
            gauges: 0, 100; relation: 0, 100; relation_base: 0, 100;
            region_gap: -100, 100; budget_lvl: -2, 2;
        }
        set! {
            growth: -800, 800; unemployment: 200, 2500; debt: 0, 3000; unemployment_start: 200, 2500;
            debt_start: 0, 3000; debt_acc: -99, 99; grace: 0, 100; acc_growth: -59, 59;
            acc_unemp: -59, 59; acc_tension: -59, 59; cp: 0, 15; orientation: 0, 2; player_group: 0, 4;
            last_event: 0, i32::from(EVT_COUNT); n_pending: 0, 8; pm: 0, 4; difficulty: 0, 2; mandate: 0, 1; theme: 0, 5;
            budget: 0, 3; budget_done: 0, 1; art49_year: 0, 5; tv_turn: 0, 61; tv_fatigue: 0, 10;
            dissolve_turn: 0, 61; impeach: 0, 1; impeach_def: 0, 7; impeach_cool: 0, 4; status: 0, 1;
            censures: 0, 5; score_first: 0, 1000; cohab: 0, 1; cohab_group: 0, 4; pm_prev: 0, 4;
            referendum_done: 0, 1; reshuffle_year: 0, 5; grace_pm: 0, 50; gov_laws: 0, 40;
            cohabitations: 0, 3; bud_amend_line: 0, 6; bud_amend_from: -2, 2; cohab_def_adj: -1, 1;
        }
        split(self, 577, &mut c.seats);
        split(self, 348, &mut c.senate);
        for p in c.pending.iter_mut() {
            p.law = self.below(40) as u8;
            p.turns_left = self.below(13) as u8;
        }
        // 40 laws, about one in four adopted.
        c.laws_adopted.w = [
            self.any_u32() & self.any_u32(),
            self.any_u32() & self.any_u32() & 0xFF,
        ];
        c.events_done = self.any_u32();
        c.events_done_hi = self.any_u32();
        c.rng.state = self.any_u32() | 1;
        c
    }

    /// One state out of two is realistic, one out of four wild, one out of four at the bounds.
    pub fn country(&mut self) -> Country {
        match self.below(4) {
            0 => self.wild(),
            1 => self.edge(),
            _ => self.realistic(),
        }
    }
}

/// Splits `total` seats between the groups.
fn split(g: &mut Gen, total: u16, out: &mut [u16]) {
    let mut left = total;
    let last = out.len() - 1;
    for s in out[..last].iter_mut() {
        *s = g.below(u32::from(left) / 2 + 1) as u16;
        left -= *s;
    }
    out[last] = left;
}
