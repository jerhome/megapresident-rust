//! Translation of `src/sim/institutions.c` / `institutions.h` (reference tag v4.1), in progress:
//! only the leaf functions called by the translated modules. Not exported: institutions.c still
//! defines the C symbols.

use crate::sim::sim_popularity;
use crate::sim_state::*;

/// Scandal and defiance from which an impeachment starts (institutions.h).
pub const IMPEACH_SCANDALE: i32 = 70;
pub const IMPEACH_DEFIANCE: i32 = 60;
/// Two thirds of the 577 seats.
pub const IMPEACH_MAJORITY: u16 = 385;

/// Impeachment score from which a group votes for (institutions.c:19).
const IMPEACH_VOTE: i32 = 70;

/// 1 if the group belongs to the presidential bloc: player's group and its neighbours
/// (institutions.c:23-26).
#[inline(always)]
pub fn sim_in_bloc(c: &Country, g: u8) -> u8 {
    (sim_abs16(g as i16 - c.player_group as i16) <= 1) as u8
}

/// Seats of the presidential bloc (institutions.c:28-35).
pub fn sim_bloc_seats(c: &Country) -> u16 {
    let mut s: u16 = 0;
    for g in 0..GRP_COUNT {
        if sim_in_bloc(c, g) != 0 {
            s = s.wrapping_add(c.seats[g as usize]);
        }
    }
    s
}

/// 1 if the presidential bloc holds the absolute majority (institutions.c:37-40).
pub fn sim_has_majority(c: &Country) -> u8 {
    (sim_bloc_seats(c) >= SEATS_MAJORITY) as u8
}

/// Votes for the impeachment if it took place now (institutions.c:152-164).
pub fn sim_impeach_votes(c: &Country) -> u16 {
    let common = (c.gauges[JAUGE_SCANDALE as usize] as i32 - IMPEACH_SCANDALE)
        + (c.gauges[JAUGE_DEFIANCE as usize] as i32 - IMPEACH_DEFIANCE) / 2
        - (sim_popularity(c) as i32 - 400) / 10;
    let mut s: u16 = 0;
    for g in 0..GRP_COUNT {
        if g == c.player_group {
            continue;
        }
        if 100 - c.relation[g as usize] as i32 + common >= IMPEACH_VOTE {
            s = s.wrapping_add(c.seats[g as usize]);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::samples;

    // Expected values printed by the C reference; generated inputs: see the tests of `sim`.
    #[test]
    fn samples_match_c() {
        let got = samples().map(|c| {
            (
                sim_has_majority(&c),
                sim_bloc_seats(&c),
                sim_impeach_votes(&c),
                core::array::from_fn(|g| sim_in_bloc(&c, g as u8)),
            )
        });
        assert_eq!(
            got,
            [
                (1, 375, 0, [1, 1, 1, 0, 0]),
                (1, 362, 82, [0, 0, 1, 1, 1]),
                (1, 420, 277, [0, 1, 1, 1, 0]),
            ]
        );
    }
}
