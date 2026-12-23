//! Cases of `regions`.

use super::{Outcome, Sweep, bound_states};
use crate::{Bench, Func, RANDOM_CASES, State};
use mp_core::regions::RegionProfile;
use mp_core::sim_state::{Country, REG_COUNT};

sides! {
    sim_region_popularity / ref_sim_region_popularity(c: *const Country, region: u8) -> i16;
    sim_region_gap_target / ref_sim_region_gap_target(c: *const Country, region: u8) -> i16;
    sim_region_init / ref_sim_region_init(c: *mut Country);
    sim_region_update / ref_sim_region_update(c: *mut Country);
}

unsafe extern "C" {
    static region_profiles: [RegionProfile; REG_COUNT];
    static ref_region_profiles: [RegionProfile; REG_COUNT];
}

const REGION_PROFILES: Func = Func::named("region_profiles");
const REGION_POPULARITY: Func = Func::named("sim_region_popularity");
const REGION_GAP_TARGET: Func = Func::named("sim_region_gap_target");
const REGION_INIT: Func = Func::named("sim_region_init");
const REGION_UPDATE: Func = Func::named("sim_region_update");

/// Field by field, bytes in loops: the derived `==` would call `memcmp` (see `State::same`).
fn same_profile(a: &RegionProfile, b: &RegionProfile) -> bool {
    a.weight.iter().zip(&b.weight).all(|(x, y)| x == y)
        && a.sens.iter().zip(&b.sens).all(|(x, y)| x == y)
        && a.sens_unemp == b.sens_unemp
        && a.pop_share == b.pop_share
}

fn popularity(b: &mut Bench, before: &State, region: u8) -> Outcome {
    b.case(
        REGION_POPULARITY,
        [region as u32, 0, 0],
        before,
        // SAFETY: valid `Country`; an invalid region is defined (national popularity).
        |s| unsafe { ref_sim_region_popularity(s.country(), region) as u32 },
        // SAFETY: as above.
        |s| unsafe { sim_region_popularity(s.country(), region) as u32 },
    )
}

fn gap_target(b: &mut Bench, before: &State, region: u8) -> Outcome {
    b.case(
        REGION_GAP_TARGET,
        [region as u32, 0, 0],
        before,
        // SAFETY: valid `Country`; an invalid region is defined (0).
        |s| unsafe { ref_sim_region_gap_target(s.country(), region) as u32 },
        // SAFETY: as above.
        |s| unsafe { sim_region_gap_target(s.country(), region) as u32 },
    )
}

fn init_update(b: &mut Bench, before: &State) -> Outcome {
    b.case(
        REGION_INIT,
        [0; 3],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`.
            unsafe { ref_sim_region_init(s.country()) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { sim_region_init(s.country()) };
            0
        },
    )?;
    b.case(
        REGION_UPDATE,
        [0; 3],
        before,
        |s| {
            // SAFETY: valid exclusive `Country`, `turns_per_year != 0` (see `Sweep::state` and `bound_states`).
            unsafe { ref_sim_region_update(s.country()) };
            0
        },
        |s| {
            // SAFETY: as above.
            unsafe { sim_region_update(s.country()) };
            0
        },
    )
}

pub fn run(b: &mut Bench) -> Outcome {
    for i in 0..REG_COUNT {
        // SAFETY: constant tables of REG_COUNT profiles, never written.
        let (c, rust) = unsafe { (&ref_region_profiles[i], &region_profiles[i]) };
        // The table goes through the return value: 1 if the Rust profile equals the C one.
        b.case(
            REGION_PROFILES,
            [i as u32, 0, 0],
            &State::ZERO,
            |_| 1,
            |_| same_profile(c, rust) as u32,
        )?;
    }
    for before in &bound_states() {
        for region in (0..=REG_COUNT as u8).chain([127, 128, 255]) {
            popularity(b, before, region)?;
            gap_target(b, before, region)?;
        }
        init_update(b, before)?;
    }
    let mut sw = Sweep(0x3456_789A);
    for _ in 0..RANDOM_CASES {
        let before = sw.state();
        // 0-15: the 13 regions and three invalid ones.
        let region = (sw.next() >> 8) as u8 & 15;
        popularity(b, &before, region)?;
        gap_target(b, &before, region)?;
        init_update(b, &before)?;
    }
    Ok(())
}
