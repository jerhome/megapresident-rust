//! Differential tests of `regions`: C reference against `mp_core::regions`, the whole `Country` compared after
//! every call.
//!
//! Domain: every `Country` value with `turns_per_year != 0` (divisor of `sim_region_update`; 1..=255 give a
//! divisor of 1..=382), every region byte (checked by the C). No sum can overflow `s32`.

use mp_core::regions::*;
use mp_core::sim_state::{Country, LawMask, REG_COUNT};
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, compare, refc};

const MODULE: &str = "regions";

#[test]
fn profiles() {
    assert_eq!(
        refc::sizes()[1] as usize,
        core::mem::size_of::<RegionProfile>()
    );
    for (r, (c, rust)) in refc::regions::profiles()
        .iter()
        .zip(&REGION_PROFILES)
        .enumerate()
    {
        let input = || format!("region={r}");
        let name = "region_profiles";
        check(compare(
            MODULE,
            name,
            input,
            "weight",
            c.weight,
            rust.weight,
        ));
        check(compare(MODULE, name, input, "sens", c.sens, rust.sens));
        check(compare(
            MODULE,
            name,
            input,
            "sens_unemp",
            c.sens_unemp,
            rust.sens_unemp,
        ));
        check(compare(
            MODULE,
            name,
            input,
            "pop_share",
            c.pop_share,
            rust.pop_share,
        ));
    }
}

/// The two functions that only read the state.
fn read(calls: &mut Calls, c: &Country, r: u8) {
    let input = || format!("region={r}, country={c:?}");
    calls.tick("sim_region_gap_target");
    check(compare(
        MODULE,
        "sim_region_gap_target",
        input,
        "return",
        refc::regions::gap_target(c, r),
        sim_region_gap_target(c, r),
    ));
    calls.tick("sim_region_popularity");
    check(compare(
        MODULE,
        "sim_region_popularity",
        input,
        "return",
        refc::regions::popularity(c, r),
        sim_region_popularity(c, r),
    ));
}

fn init(calls: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    refc::regions::init(c);
    sim_region_init(rust);
    calls.tick("sim_region_init");
    let input = || format!("before={before:?}");
    check(compare_country(MODULE, "sim_region_init", &input, c, rust));
}

fn update(calls: &mut Calls, c: &mut Country, rust: &mut Country) {
    let before = *c;
    refc::regions::update(c);
    sim_region_update(rust);
    calls.tick("sim_region_update");
    let input = || format!("before={before:?}");
    check(compare_country(
        MODULE,
        "sim_region_update",
        &input,
        c,
        rust,
    ));
}

/// Every region byte on the states at the bounds, each law alone and every `turns_per_year`.
#[test]
fn bounds_of_all_arguments() {
    let mut calls = Calls::default();
    let mut g = Gen::new(3);
    let mut states: Vec<Country> = bounds().to_vec();
    for id in 0..64 {
        let mut c = g.realistic();
        let mut w = [0; 2];
        w[id / 32] = 1 << (id % 32);
        c.laws_adopted = LawMask { w };
        states.push(c);
    }
    for tpy in 1..=u8::MAX {
        let mut c = g.country();
        c.turns_per_year = tpy;
        states.push(c);
    }
    for s in &states {
        for r in 0..=u8::MAX {
            read(&mut calls, s, r);
        }
        let (mut c, mut rust) = (*s, *s);
        update(&mut calls, &mut c, &mut rust);
        init(&mut calls, &mut c, &mut rust);
        update(&mut calls, &mut c, &mut rust);
    }
    calls.require("regions bounds", &["sim_region_update"], 600, 0);
}

#[test]
fn random_sequences() {
    let mut calls = Calls::default();
    let mut g = Gen::new(4);
    for _ in 0..25_000 {
        let mut c = g.country();
        let mut rust = c;
        init(&mut calls, &mut c, &mut rust);
        // The inputs of the target move, the gaps keep their inertia.
        for step in 0..20 {
            let other = g.country();
            for s in [&mut c, &mut rust] {
                s.pillars = other.pillars;
                s.unemployment = other.unemployment;
                s.opinion = other.opinion;
                s.laws_adopted = other.laws_adopted;
                if step % 5 == 0 {
                    s.region_gap = other.region_gap;
                    s.turns_per_year = other.turns_per_year;
                }
            }
            update(&mut calls, &mut c, &mut rust);
            let r = g.below(REG_COUNT as u32 + 2) as u8;
            read(&mut calls, &c, r);
        }
    }
    calls.require(
        "regions sequences",
        &[
            "sim_region_update",
            "sim_region_gap_target",
            "sim_region_popularity",
        ],
        400_000,
        1_000_000,
    );
}
