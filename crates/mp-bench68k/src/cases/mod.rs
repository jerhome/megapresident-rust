//! One file of cases per module, named after it: bounds of every argument, then [`RANDOM_CASES`] pseudo-random
//! cases per function. Shared here: the input generator, the states at the bounds, the declaration of both sides.

use crate::report::same;
use crate::{Bench, COUNTRY_WORDS, Differs, MODULES, State};

// Links the exports on the PC; on the 68000 they come from out/libmpcore.a.
#[cfg(not(target_os = "none"))]
use mp_ffi as _;

use mp_core::sim_state::{GRP_COUNT, PendingLaw, SIM_MAX_PENDING, STATUS_PLAYING};

/// Both sides of the comparison, called through the C ABI: the reference (`ref_*`) and the export of `mp-ffi`.
macro_rules! sides {
    ($($name:ident / $reference:ident ( $($arg:ident : $ty:ty),* ) $(-> $ret:ty)?;)*) => {
        unsafe extern "C" {
            $(fn $name($($arg: $ty),*) $(-> $ret)?;
              fn $reference($($arg: $ty),*) $(-> $ret)?;)*
        }
    };
}

// Alphabetical, here and in `RUNNERS`: modules added in parallel then rarely touch the same lines.
mod actions;
mod budget;
mod cohab;
mod economy;
mod effects;
mod election;
mod events;
mod institutions;
mod laws;
mod opinion;
mod parliament;
mod regions;
mod rng;
mod senate;
mod sim;

type Outcome = Result<(), Differs>;
type Runner = fn(&mut Bench) -> Outcome;

const RUNNERS: &[(&str, Runner)] = &[
    ("actions", actions::run),
    ("budget", budget::run),
    ("cohab", cohab::run),
    ("economy", economy::run),
    ("effects", effects::run),
    ("election", election::run),
    ("events", events::run),
    ("institutions", institutions::run),
    ("laws", laws::run),
    ("opinion", opinion::run),
    ("parliament", parliament::run),
    ("regions", regions::run),
    ("rng", rng::run),
    ("senate", senate::run),
    ("sim", sim::run),
];

/// The runners in the order of [`MODULES`]; a module of `symbols.txt` without one does not compile. Built at compile
/// time: comparing names on the 68000 would call `memcmp` (see `State::same`).
const ORDERED: [Runner; MODULES.len()] = {
    assert!(RUNNERS.len() == MODULES.len(), "one runner per module");
    let mut ordered = [RUNNERS[0].1; MODULES.len()];
    let mut i = 0;
    while i < MODULES.len() {
        let mut j = 0;
        while !same(MODULES[i], RUNNERS[j].0) {
            j += 1;
            assert!(j < RUNNERS.len(), "module of symbols.txt without runner");
        }
        ordered[i] = RUNNERS[j].1;
        i += 1;
    }
    ordered
};

pub fn run(b: &mut Bench, modules: u16) -> Outcome {
    for (i, runner) in ORDERED.iter().enumerate() {
        if modules & (1 << i) != 0 {
            runner(b)?;
        }
    }
    Ok(())
}

/// Output area of the random states: not zero, so that a field left unwritten on one side is seen.
const OUT_FILL: u32 = 0xA5A5_A5A5;

/// Input generator, independent of the code under test. 32-bit xorshift without multiplication: the splitmix64 of
/// `mp-diff` would need 64-bit products, slow on the 68000.
struct Sweep(u32);

impl Sweep {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// Any bytes, then for three states out of four the fields read by the modules brought back to game values, so
    /// that the clamps do not hide the arithmetic. `turns_per_year` is never 0 (division by zero in the C).
    fn state(&mut self) -> State {
        let mut s = State([OUT_FILL; _]);
        for w in &mut s.0[..COUNTRY_WORDS] {
            *w = self.next();
        }
        let kind = self.next();
        let c = s.country();
        if kind & 3 != 0 {
            for v in c.opinion.iter_mut().chain(c.pillars.iter_mut()) {
                *v &= 1023;
            }
            c.growth %= 801;
            c.unemployment = 200 + (c.unemployment & 2047);
            c.debt &= 4095;
            for v in c.gauges.iter_mut().chain(c.relation.iter_mut()) {
                *v &= 127;
            }
            c.cp &= 15;
            c.player_group &= 7;
            for v in c.region_gap.iter_mut() {
                *v %= 101;
            }
            c.turns_per_year = if kind & 4 != 0 {
                4
            } else {
                1 + (c.turns_per_year & 15)
            };
        }
        if c.turns_per_year == 0 {
            c.turns_per_year = 1;
        }
        // Beyond the queue, the C reads out of the array.
        if c.n_pending as usize > SIM_MAX_PENDING {
            c.n_pending %= SIM_MAX_PENDING as u8 + 1;
        }
        // It indexes the table of orientations in `cohab`.
        if c.cohab_group >= GRP_COUNT {
            c.cohab_group %= GRP_COUNT;
        }
        s
    }

    /// A value in `0..n`, `n <= 65_536`.
    fn below(&mut self, n: u32) -> u32 {
        (self.next() >> 8) % n
    }

    /// [`Sweep::state`], then for three states out of four every field read by the simulation brought back to the
    /// values of a game: without it, a wild `grace`, remainder or seat count saturates almost every result.
    fn game_state(&mut self) -> State {
        let mut s = self.state();
        if self.next() & 3 == 0 {
            return s;
        }
        let c = s.country();
        for v in &mut c.opinion {
            *v = self.below(1001) as i16;
        }
        for v in &mut c.pillars {
            *v = self.below(1001) as i16;
        }
        c.growth = self.below(1601) as i16 - 800;
        c.unemployment = 200 + self.below(2301) as i16;
        c.debt = self.below(3001) as i16;
        c.debt_start = c.debt + 200 - self.below(1000) as i16;
        c.debt_acc = self.below(241) as i16 - 120;
        c.grace = self.below(201) as i16;
        c.grace_pm = self.below(41) as u8;
        c.acc_growth = self.below(23) as i16 - 11;
        c.acc_unemp = self.below(23) as i16 - 11;
        c.acc_tension = self.below(23) as i16 - 11;
        for v in &mut c.acc_opinion {
            *v = self.below(23) as i16 - 11;
        }
        for v in &mut c.gauges {
            *v = self.below(101) as u8;
        }
        c.turns_per_year = if self.next() & 1 == 0 { 4 } else { 12 };
        // Half of the turns at the start of a year, where the yearly rules apply.
        c.turn = if self.next() & 1 == 0 {
            c.turns_per_year * self.below(6) as u8
        } else {
            self.below(61) as u8
        };
        c.orientation = self.below(3) as u8;
        c.player_group = self.below(5) as u8;
        for v in c.relation.iter_mut().chain(c.relation_base.iter_mut()) {
            *v = self.below(101) as u8;
        }
        for v in &mut c.seats {
            *v = self.below(231) as u16;
        }
        for v in &mut c.senate {
            *v = self.below(140) as u16;
        }
        for v in &mut c.budget_lvl {
            *v = self.below(5) as i8 - 2;
        }
        c.pm = self.below(4) as u8;
        c.mandate = self.below(2) as u8;
        c.cohab = self.below(2) as u8;
        // Derived generator, this one is left untouched: the modules written before these fields keep their draws.
        let mut d = Sweep((self.0 ^ 0x5851_F42D) | 1);
        // Mostly a running game, else almost every call answers "game over".
        c.status = if d.below(16) == 0 {
            d.next() as u8
        } else {
            STATUS_PLAYING
        };
        c.last_event = d.below(53) as u8;
        c.n_pending = d.below(SIM_MAX_PENDING as u32 + 1) as u8;
        for p in &mut c.pending {
            // The 40 laws and four unknown ones.
            *p = PendingLaw {
                law: d.below(44) as u8,
                turns_left: d.below(4) as u8,
            };
        }
        c.referendum_done = (d.below(4) == 0) as u8;
        // One time out of four, the prime minister has already been replaced this year.
        c.reshuffle_year = if d.below(4) == 0 {
            (c.turn / c.turns_per_year).wrapping_add(1)
        } else {
            d.below(8) as u8
        };
        s
    }
}

/// States at the bounds: all zeros, all ones, smallest and largest `i16` everywhere.
fn bound_states() -> [State; 4] {
    [0, u32::MAX, 0x8000_8000, 0x7FFF_7FFF].map(|w| {
        let mut s = State::ZERO;
        s.0.fill(w);
        let c = s.country();
        if c.turns_per_year == 0 {
            c.turns_per_year = 4;
        }
        c.n_pending = c.n_pending.min(SIM_MAX_PENDING as u8);
        c.cohab_group = c.cohab_group.min(GRP_COUNT - 1);
        s
    })
}
