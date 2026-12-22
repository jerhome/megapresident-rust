//! Cases of `parliament`. The `VoteResult` written by `parl_vote` and read by `parl_after_vote` is in the output area
//! of the state: all its bytes, padding included, are compared.

use super::{OUT_FILL, Outcome, Sweep, bound_states};
use crate::{Bench, COUNTRY_WORDS, Func, RANDOM_CASES, State};
use mp_core::parliament::VoteResult;
use mp_core::sim_state::{Country, GRP_COUNT};

const GROUPS: usize = GRP_COUNT as usize;

sides! {
    parl_affinity / ref_parl_affinity(law_orientation: i8, group_orient: i8) -> i16;
    parl_group_score / ref_parl_group_score(c: *const Country, group: u8, law_orientation: i8) -> i16;
    parl_threshold / ref_parl_threshold(c: *const Country, group: u8) -> i16;
    parl_vote / ref_parl_vote(c: *const Country, law_orientation: i8, out: *mut VoteResult);
    parl_after_vote / ref_parl_after_vote(c: *mut Country, law_orientation: i8, v: *const VoteResult);
    parl_end_turn / ref_parl_end_turn(c: *mut Country);
    parl_support_seats / ref_parl_support_seats(c: *const Country) -> u16;
}

unsafe extern "C" {
    static group_orientation: [i8; GROUPS];
    static ref_group_orientation: [i8; GROUPS];
    static group_seats_start: [u16; GROUPS];
    static ref_group_seats_start: [u16; GROUPS];
}

const ORIENTATION: Func = Func::named("group_orientation");
const SEATS_START: Func = Func::named("group_seats_start");
const AFFINITY: Func = Func::named("parl_affinity");
const GROUP_SCORE: Func = Func::named("parl_group_score");
const THRESHOLD: Func = Func::named("parl_threshold");
const VOTE: Func = Func::named("parl_vote");
const AFTER_VOTE: Func = Func::named("parl_after_vote");
const END_TURN: Func = Func::named("parl_end_turn");
const SUPPORT_SEATS: Func = Func::named("parl_support_seats");

const LAWS: [i8; 9] = [i8::MIN, -127, -80, -1, 0, 1, 80, 126, i8::MAX];

fn affinity(b: &mut Bench, law: i8, group: i8) -> Outcome {
    b.case(
        AFFINITY,
        [law as u32, group as u32, 0],
        &State::ZERO,
        // SAFETY: no pointer, defined for every pair.
        |_| unsafe { ref_parl_affinity(law, group) as u32 },
        // SAFETY: as above.
        |_| unsafe { parl_affinity(law, group) as u32 },
    )
}

fn group_score(b: &mut Bench, before: &State, group: u8, law: i8) -> Outcome {
    b.case(
        GROUP_SCORE,
        [group as u32, law as u32, 0],
        before,
        // SAFETY: valid `Country`; `group < GRP_COUNT`.
        |s| unsafe { ref_parl_group_score(s.country(), group, law) as u32 },
        // SAFETY: as above.
        |s| unsafe { parl_group_score(s.country(), group, law) as u32 },
    )
}

fn threshold(b: &mut Bench, before: &State, group: u8) -> Outcome {
    b.case(
        THRESHOLD,
        [group as u32, 0, 0],
        before,
        // SAFETY: valid `Country`; every group is defined.
        |s| unsafe { ref_parl_threshold(s.country(), group) as u32 },
        // SAFETY: as above.
        |s| unsafe { parl_threshold(s.country(), group) as u32 },
    )
}

fn vote(b: &mut Bench, before: &State, law: i8) -> Outcome {
    b.case(
        VOTE,
        [law as u32, 0, 0],
        before,
        |s| {
            let (c, out) = s.country_and_out::<VoteResult>();
            // SAFETY: valid `Country`; `out` is an aligned, writable `VoteResult` outside it.
            unsafe { ref_parl_vote(c, law, out) };
            0
        },
        |s| {
            let (c, out) = s.country_and_out::<VoteResult>();
            // SAFETY: as above.
            unsafe { parl_vote(c, law, out) };
            0
        },
    )
}

/// `before` holds the `VoteResult` in its output area (see [`with_vote`]).
fn after_vote(b: &mut Bench, before: &State, law: i8, adopted: u8, pour: u32) -> Outcome {
    let before = with_vote(before, adopted, pour);
    b.case(
        AFTER_VOTE,
        [law as u32, adopted as u32, pour],
        &before,
        |s| {
            let (c, v) = s.country_and_out::<VoteResult>();
            // SAFETY: valid exclusive `Country`; `v` is a `VoteResult` outside it, every byte initialized.
            unsafe { ref_parl_after_vote(c, law, v) };
            0
        },
        |s| {
            let (c, v) = s.country_and_out::<VoteResult>();
            // SAFETY: as above.
            unsafe { parl_after_vote(c, law, v) };
            0
        },
    )
}

/// Sets `adopted` and `pour` (bit `g` of `pour`: group `g` votes for, by any non zero byte) of the `VoteResult` of the
/// output area. The other fields, which `parl_after_vote` must ignore, keep their filling.
fn with_vote(before: &State, adopted: u8, pour: u32) -> State {
    let mut s = *before;
    let (_, v) = s.country_and_out::<VoteResult>();
    let bytes = core::array::from_fn(|g| ((pour >> g) & 1) as u8 * (1 + g as u8 * 60));
    // SAFETY: `v` points into the output area of `s`, aligned and exclusively borrowed.
    unsafe {
        (&raw mut (*v).adopted).write(adopted);
        (&raw mut (*v).pour).write(bytes);
    }
    s
}

fn end_turn(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        END_TURN,
        [0; 3],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`.
            unsafe { ref_parl_end_turn(s.country()) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { parl_end_turn(s.country()) };
            0
        },
    )
}

fn support_seats(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        SUPPORT_SEATS,
        [0; 3],
        before,
        // SAFETY: valid `Country`.
        |s| unsafe { ref_parl_support_seats(s.country()) as u32 },
        // SAFETY: as above.
        |s| unsafe { parl_support_seats(s.country()) as u32 },
    )
}

pub fn run(b: &mut Bench) -> Outcome {
    for i in 0..GROUPS {
        // SAFETY: constant tables of GRP_COUNT entries, never written.
        let (c, rust) = unsafe { (ref_group_orientation[i], group_orientation[i]) };
        b.case(
            ORIENTATION,
            [i as u32, 0, 0],
            &State::ZERO,
            |_| c as u32,
            |_| rust as u32,
        )?;
        // SAFETY: as above.
        let (c, rust) = unsafe { (ref_group_seats_start[i], group_seats_start[i]) };
        b.case(
            SEATS_START,
            [i as u32, 0, 0],
            &State::ZERO,
            |_| c as u32,
            |_| rust as u32,
        )?;
    }
    for law in LAWS {
        for group in LAWS {
            affinity(b, law, group)?;
        }
    }
    for mut before in bound_states() {
        before.0[COUNTRY_WORDS..].fill(OUT_FILL);
        for law in LAWS {
            for group in 0..GRP_COUNT {
                group_score(b, &before, group, law)?;
            }
            vote(b, &before, law)?;
            for adopted in [0, 1, u8::MAX] {
                for pour in [0, 0x0A, 0x1F] {
                    after_vote(b, &before, law, adopted, pour)?;
                }
            }
        }
        for group in (0..=GRP_COUNT).chain([127, 128, 255]) {
            threshold(b, &before, group)?;
        }
        end_turn(b, &before)?;
        support_seats(b, &before)?;
    }
    let mut sw = Sweep(0x6789_ABCD);
    for _ in 0..RANDOM_CASES {
        let before = sw.game_state();
        let r = sw.next();
        let law = r as i8;
        let group = sw.below(GRP_COUNT as u32) as u8;
        affinity(b, law, (r >> 8) as i8)?;
        group_score(b, &before, group, law)?;
        // 0-7: the five groups and three invalid ones.
        threshold(b, &before, (r >> 16) as u8 & 7)?;
        vote(b, &before, law)?;
        // Adopted or not half of the time, any byte.
        let adopted = if r >> 31 == 0 { 0 } else { (r >> 20) as u8 };
        after_vote(b, &before, law, adopted, (r >> 24) & 0x1F)?;
        end_turn(b, &before)?;
        support_seats(b, &before)?;
    }
    Ok(())
}
