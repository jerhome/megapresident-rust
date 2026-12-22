//! Result block shared by the bench (68000 or PC) and its driver (`tools/xtask`, which includes this file).

pub const MAGIC: u32 = 0x4D50_4236; // "MPB6"
pub const RUNNING: u16 = 1;
pub const GREEN: u16 = 2;
pub const RED: u16 = 3;

pub const MAX_DIFFS: usize = 8;

/// Compared functions, in the order of [`NAMES`] and [`Report::calls`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Func {
    RngSeed,
    RngNext,
    RngBelow,
    RngRange,
    EffectElec,
    EffectScale,
    ApplyEffect,
    ApplyEffects,
    RegionProfiles,
    RegionPopularity,
    RegionGapTarget,
    RegionInit,
    RegionUpdate,
}

/// (module, function), indexed by [`Func`].
pub const NAMES: [(&str, &str); 13] = [
    ("rng", "rng_seed"),
    ("rng", "rng_next"),
    ("rng", "rng_below"),
    ("rng", "rng_range"),
    ("effects", "sim_effect_elec"),
    ("effects", "sim_effect_scale"),
    ("effects", "sim_apply_effect"),
    ("effects", "sim_apply_effects"),
    ("regions", "region_profiles"),
    ("regions", "sim_region_popularity"),
    ("regions", "sim_region_gap_target"),
    ("regions", "sim_region_init"),
    ("regions", "sim_region_update"),
];

/// Pseudo-random cases per function, on top of the bounds.
pub const RANDOM_CASES: u32 = 10_000;

/// Fewest cases for a green verdict, per function of [`NAMES`]. A table has one case per entry, no random ones.
pub fn min_cases(function: &str) -> u32 {
    if function == "region_profiles" {
        13
    } else {
        RANDOM_CASES
    }
}

/// One byte of the state that differs.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ByteDiff {
    pub offset: u16,
    pub before: u8,
    pub c: u8,
    pub rust: u8,
    pub pad: u8,
}

/// Result block, read in RAM by the driver (big-endian on the 68000, no implicit padding).
#[repr(C)]
#[derive(Clone, Debug)]
pub struct Report {
    pub magic: u32,
    pub verdict: u16,
    /// Function of the current (or failing) case, a [`Func`].
    pub func: u16,
    /// Number of the case within the function, from 0.
    pub case: u32,
    pub args: [u32; 3],
    pub ret_c: u32,
    pub ret_rust: u32,
    /// Differing bytes in the state; only the first [`MAX_DIFFS`] are in `diffs`.
    pub n_diffs: u32,
    pub diffs: [ByteDiff; MAX_DIFFS],
    /// Cases found identical, per function.
    pub calls: [u32; NAMES.len()],
}

impl Report {
    pub const fn new() -> Self {
        Report {
            magic: 0,
            verdict: 0,
            func: 0,
            case: 0,
            args: [0; 3],
            ret_c: 0,
            ret_rust: 0,
            n_diffs: 0,
            diffs: [ByteDiff {
                offset: 0,
                before: 0,
                c: 0,
                rust: 0,
                pad: 0,
            }; MAX_DIFFS],
            calls: [0; NAMES.len()],
        }
    }
}

impl Default for Report {
    fn default() -> Self {
        Self::new()
    }
}

/// Size of the block, the same on the PC and the 68000: every field is naturally aligned.
pub const REPORT_SIZE: usize = 136;
const _: () = assert!(size_of::<Report>() == REPORT_SIZE);

/// Modules of the bench: bit `i` of the mask selects `MODULES[i]`.
pub const MODULES: [&str; 3] = ["rng", "effects", "regions"];
pub const ALL_MODULES: u16 = (1 << MODULES.len()) - 1;
