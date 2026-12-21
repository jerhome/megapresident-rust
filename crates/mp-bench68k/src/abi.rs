//! Both sides of the comparison, called through the C ABI: the reference (`ref_*`) and the exports of `mp-ffi`.

use mp_core::regions::RegionProfile;
use mp_core::rng::Rng;
use mp_core::sim_state::{Country, Effect, REG_COUNT};

// Links the exports on the PC; on the 68000 they come from out/libmpcore.a.
#[cfg(not(target_os = "none"))]
use mp_ffi as _;

macro_rules! sides {
    ($($name:ident / $reference:ident ( $($arg:ident : $ty:ty),* ) $(-> $ret:ty)?;)*) => {
        unsafe extern "C" {
            $(pub fn $name($($arg: $ty),*) $(-> $ret)?;
              pub fn $reference($($arg: $ty),*) $(-> $ret)?;)*
        }
    };
}

sides! {
    rng_seed / ref_rng_seed(r: *mut Rng, seed: u32);
    rng_next / ref_rng_next(r: *mut Rng) -> u32;
    rng_below / ref_rng_below(r: *mut Rng, n: u16) -> u16;
    rng_range / ref_rng_range(r: *mut Rng, lo: i16, hi: i16) -> i16;
    sim_effect_elec / ref_sim_effect_elec(key: u8) -> u8;
    sim_effect_scale / ref_sim_effect_scale(key: u8) -> i16;
    sim_apply_effect / ref_sim_apply_effect(c: *mut Country, key: u8, value: i8);
    sim_apply_effects / ref_sim_apply_effects(c: *mut Country, effects: *const Effect, count: u8);
    sim_region_popularity / ref_sim_region_popularity(c: *const Country, region: u8) -> i16;
    sim_region_gap_target / ref_sim_region_gap_target(c: *const Country, region: u8) -> i16;
    sim_region_init / ref_sim_region_init(c: *mut Country);
    sim_region_update / ref_sim_region_update(c: *mut Country);
}

unsafe extern "C" {
    pub static region_profiles: [RegionProfile; REG_COUNT];
    pub static ref_region_profiles: [RegionProfile; REG_COUNT];
}
