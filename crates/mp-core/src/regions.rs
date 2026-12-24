//! Translation of `src/sim/regions.c` / `regions.h` (reference tag v4.1).

use crate::laws::*;
use crate::sim::sim_popularity;
use crate::sim_state::*;

// Regions, in the order of the C enum (`REG_*`, regions.h; same order as `REGION_*` of src/ui/ui_map.h).
pub const REG_HAUTS_DE_FRANCE: u8 = 0;
pub const REG_NORMANDIE: u8 = 1;
pub const REG_ILE_DE_FRANCE: u8 = 2;
pub const REG_GRAND_EST: u8 = 3;
pub const REG_BRETAGNE: u8 = 4;
pub const REG_PAYS_DE_LA_LOIRE: u8 = 5;
pub const REG_CENTRE_VAL_DE_LOIRE: u8 = 6;
pub const REG_BOURGOGNE_FRANCHE_COMTE: u8 = 7;
pub const REG_NOUVELLE_AQUITAINE: u8 = 8;
pub const REG_AUVERGNE_RHONE_ALPES: u8 = 9;
pub const REG_OCCITANIE: u8 = 10;
pub const REG_PACA: u8 = 11;
pub const REG_CORSE: u8 = 12;
pub const REG_END: u8 = 13;
const _: () = assert!(REG_END as usize == REG_COUNT);

const SENS_REF: i16 = 3;
const SENS_DIV: i32 = 50;
const PILLAR_REF: i16 = 500;
const UNEMP_REF: i16 = 750;
const GAP_MAX: i16 = 100;

/// Fixed profile of a region (`RegionProfile`, regions.h), 14 bytes on the 68000.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionProfile {
    /// Weights of the 5 electorates (sum = 100).
    pub weight: [u8; ELEC_COUNT as usize],
    /// Sensitivity to the pillars (0-9, reference 3).
    pub sens: [u8; PIL_TOTAL as usize],
    /// Sensitivity to unemployment (0-9, reference 3).
    pub sens_unemp: u8,
    /// Population, in tens of thousands of inhabitants.
    pub pop_share: u16,
}

const fn rp(
    weight: [u8; ELEC_COUNT as usize],
    sens: [u8; PIL_TOTAL as usize],
    sens_unemp: u8,
    pop_share: u16,
) -> RegionProfile {
    RegionProfile {
        weight,
        sens,
        sens_unemp,
        pop_share,
    }
}

/// `region_profiles` (regions.c:12-37), in `REG_*` order. Exported under its C name by `mp-ffi`.
pub static REGION_PROFILES: [RegionProfile; REG_COUNT] = [
    rp([32, 22, 8, 24, 14], [6, 2, 0, 0, 2, 0], 6, 600), // Hauts-de-France
    rp([28, 22, 9, 30, 11], [3, 3, 0, 2, 1, 2], 3, 330), // Normandie
    rp([18, 22, 26, 18, 16], [1, 4, 6, 2, 3, 5], 2, 1240), // Ile-de-France
    rp([30, 23, 9, 26, 12], [4, 4, 1, 0, 4, 4], 4, 560), // Grand Est
    rp([24, 24, 10, 31, 11], [2, 2, 2, 6, 0, 1], 2, 340), // Bretagne
    rp([25, 24, 10, 29, 12], [2, 3, 2, 4, 1, 1], 2, 390), // Pays de la Loire
    rp([27, 23, 9, 30, 11], [3, 2, 1, 4, 2, 1], 3, 260), // Centre-Val de Loire
    rp([28, 22, 8, 31, 11], [5, 2, 0, 3, 2, 2], 4, 280), // Bourgogne-Franche-Comte
    rp([26, 22, 9, 32, 11], [3, 2, 1, 5, 1, 1], 3, 610), // Nouvelle-Aquitaine
    rp([24, 23, 15, 25, 13], [2, 5, 4, 2, 2, 3], 3, 820), // Auvergne-Rhone-Alpes
    rp([26, 22, 11, 28, 13], [4, 2, 5, 3, 2, 2], 4, 610), // Occitanie
    rp([25, 21, 12, 31, 11], [3, 4, 2, 1, 7, 2], 4, 520), // PACA
    rp([30, 20, 8, 32, 10], [4, 2, 0, 1, 5, 0], 3, 35),  // Corse
];

/// `(sensitivity - SENS_REF) * (value - reference)`, kept as `factor * value - offset` for [`mul16`].
#[derive(Clone, Copy)]
struct Term {
    factor: i16,
    offset: i16,
}

impl Term {
    const fn new(sens: u8, reference: i16) -> Self {
        let factor = sens as i16 - SENS_REF;
        Term {
            factor,
            offset: factor * reference,
        }
    }

    /// Contribution to the gap of a region. Many regions have the reference sensitivity: no division for them.
    #[inline(always)]
    fn gap(self, value: i16) -> i32 {
        if self.factor == 0 {
            return 0;
        }
        (mul16(self.factor, value) - self.offset as i32) / SENS_DIV
    }
}

/// What the calculations of a region read from its profile.
struct Factors {
    weight: [i16; ELEC_COUNT as usize],
    pillars: [Term; PIL_TOTAL as usize],
    unemp: Term,
}

/// Computed from `REGION_PROFILES` at compile time.
static FACTORS: [Factors; REG_COUNT] = {
    const EMPTY: Factors = Factors {
        weight: [0; ELEC_COUNT as usize],
        pillars: [Term::new(0, 0); PIL_TOTAL as usize],
        unemp: Term::new(0, 0),
    };
    let mut all = [EMPTY; REG_COUNT];
    let mut r = 0;
    while r < REG_COUNT {
        let p = &REGION_PROFILES[r];
        all[r].weight = widen(p.weight);
        let mut i = 0;
        while i < PIL_TOTAL as usize {
            all[r].pillars[i] = Term::new(p.sens[i], PILLAR_REF);
            i += 1;
        }
        all[r].unemp = Term::new(p.sens_unemp, UNEMP_REF);
        r += 1;
    }
    all
};

/// Effect of an adopted law on a region (`RegionLaw`, regions.c): (law, region, delta).
type RegionLaw = (u8, u8, i8);

const REGION_LAWS: [RegionLaw; 38] = [
    (LOI_AGRI_PRODUCT, REG_BRETAGNE, 15),
    (LOI_AGRI_PRODUCT, REG_PAYS_DE_LA_LOIRE, 12),
    (LOI_AGRI_PRODUCT, REG_CENTRE_VAL_DE_LOIRE, 12),
    (LOI_AGRI_PRODUCT, REG_NOUVELLE_AQUITAINE, 10),
    (LOI_BIO_CANTINE, REG_BRETAGNE, 8),
    (LOI_BIO_CANTINE, REG_PAYS_DE_LA_LOIRE, 6),
    (LOI_BIO_CANTINE, REG_NOUVELLE_AQUITAINE, 8),
    (LOI_BIO_CANTINE, REG_OCCITANIE, 8),
    (LOI_ENERGIE, REG_CENTRE_VAL_DE_LOIRE, 15),
    (LOI_ENERGIE, REG_GRAND_EST, 10),
    (LOI_ENERGIE, REG_NORMANDIE, 10),
    (LOI_ENERGIE, REG_AUVERGNE_RHONE_ALPES, 8),
    (LOI_TRANSPORTS, REG_ILE_DE_FRANCE, 15),
    (LOI_TRANSPORTS, REG_HAUTS_DE_FRANCE, 6),
    (LOI_TRANSPORTS, REG_AUVERGNE_RHONE_ALPES, 6),
    (LOI_DESERTS_MED, REG_BOURGOGNE_FRANCHE_COMTE, 14),
    (LOI_DESERTS_MED, REG_CENTRE_VAL_DE_LOIRE, 12),
    (LOI_DESERTS_MED, REG_CORSE, 12),
    (LOI_DESERTS_MED, REG_OCCITANIE, 8),
    (LOI_DESERTS_MED, REG_NOUVELLE_AQUITAINE, 8),
    (LOI_LOGEMENT, REG_ILE_DE_FRANCE, 10),
    (LOI_LOGEMENT, REG_PACA, 8),
    (LOI_ENCADREMENT, REG_ILE_DE_FRANCE, 10),
    (LOI_VOLS_COURTS, REG_OCCITANIE, -12),
    (LOI_VOLS_COURTS, REG_PACA, -6),
    (LOI_VOLS_COURTS, REG_ILE_DE_FRANCE, -4),
    (LOI_IMMIGRATION, REG_PACA, 8),
    (LOI_IMMIGRATION, REG_HAUTS_DE_FRANCE, 6),
    (LOI_POLICE, REG_PACA, 8),
    (LOI_POLICE, REG_ILE_DE_FRANCE, 4),
    (LOI_CIR, REG_ILE_DE_FRANCE, 6),
    (LOI_CIR, REG_OCCITANIE, 8),
    (LOI_CIR, REG_AUVERGNE_RHONE_ALPES, 8),
    (LOI_RENOV, REG_HAUTS_DE_FRANCE, 8),
    (LOI_RENOV, REG_GRAND_EST, 6),
    (LOI_SMIC, REG_HAUTS_DE_FRANCE, 6),
    (LOI_CARBONE, REG_HAUTS_DE_FRANCE, -6),
    (LOI_CARBONE, REG_BOURGOGNE_FRANCHE_COMTE, -6),
];

/// Target of the gap between a region and the national opinion (tenths of %): pillars,
/// unemployment, adopted laws (regions.c:62-76). Invalid region: 0.
pub fn sim_region_gap_target(c: &Country, r: u8) -> i16 {
    if r as usize >= REG_COUNT {
        return 0;
    }
    let r = r as usize;
    gap_target(c, &FACTORS[r], law_gaps(c)[r])
}

/// Sum of the effects of the adopted laws on every region, in one pass over `REGION_LAWS`.
fn law_gaps(c: &Country) -> [i16; REG_COUNT] {
    let mut gaps = [0; REG_COUNT];
    for &(law, region, delta) in REGION_LAWS.iter() {
        if law_is_adopted(c, law) != 0
            && let Some(g) = gaps.get_mut(region as usize)
        {
            *g += delta as i16;
        }
    }
    gaps
}

fn gap_target(c: &Country, f: &Factors, laws: i16) -> i16 {
    let mut g = laws as i32 - f.unemp.gap(c.unemployment);
    for (term, &pillar) in f.pillars.iter().zip(&c.pillars) {
        g += term.gap(pillar);
    }
    sim_clamp(g, -GAP_MAX, GAP_MAX)
}

/// Popularity of the president in a region, in tenths of % (0-1000). Invalid region:
/// national popularity (regions.c:78-88).
pub fn sim_region_popularity(c: &Country, r: u8) -> i16 {
    if r as usize >= REG_COUNT {
        return sim_popularity(c);
    }
    let mut v: i32 = 0;
    for (&w, &o) in FACTORS[r as usize].weight.iter().zip(&c.opinion) {
        v += mul16(w, o);
    }
    v = (v + 50) / 100 + c.region_gap[r as usize] as i32;
    sim_clamp(v, OPINION_MIN, OPINION_MAX)
}

// `inline(always)` on init/update: the C-ABI wrapper in mp-ffi must not be a bare tail call, which
// LLVM emits as BRA.L (68020+) with a PC32 relocation; the scanner rejects it (ADR 0002).
/// Sets every gap to its target (regions.c:90-95).
#[inline(always)]
pub fn sim_region_init(c: &mut Country) {
    let laws = law_gaps(c);
    for r in 0..REG_COUNT {
        c.region_gap[r] = gap_target(c, &FACTORS[r], laws[r]) as i8;
    }
}

/// Moves every gap one turn towards its target, by inertia (regions.c:97-106).
#[inline(always)]
pub fn sim_region_update(c: &mut Country) {
    // Fills 1/6 of the gap per quarter, rounded to nearest. Like the C, a zero divisor
    // (turns_per_year == 0) is a division by zero (trap on the 68000, panic here).
    let div = (c.turns_per_year as i32 * 3 / 2) as i16;
    let laws = law_gaps(c);
    for r in 0..REG_COUNT {
        let mut d = (gap_target(c, &FACTORS[r], laws[r]) as i32 - c.region_gap[r] as i32) as i16;
        let div32 = div as i32;
        let half = if d >= 0 { div32 / 2 } else { -(div32 / 2) };
        d = ((d as i32 + half) / div32) as i16;
        c.region_gap[r] = sim_clamp(c.region_gap[r] as i32 + d as i32, -GAP_MAX, GAP_MAX) as i8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values come from the C reference (regions.c at v4.1, compiled for the PC).
    fn country_a() -> Country {
        let mut c = Country::default();
        for (i, v) in c.opinion.iter_mut().enumerate() {
            *v = 400 + i as i16 * 37;
        }
        c.pillars = [500; 6];
        c.unemployment = 750;
        c.turns_per_year = 4;
        c
    }

    fn country_b() -> Country {
        let mut c = country_a();
        c.opinion = [0, 1000, 0, 1000, 0];
        c.pillars = [0, 1000, 0, 1000, 0, 1000];
        c.unemployment = 2500;
        c.laws_adopted.w = [u32::MAX, u32::MAX];
        for (i, v) in c.region_gap.iter_mut().enumerate() {
            *v = (i as i32 * 20 - 128) as i8;
        }
        c
    }

    fn country_c() -> Country {
        let mut c = country_a();
        for (i, v) in c.opinion.iter_mut().enumerate() {
            *v = 123 + i as i16 * 211;
        }
        for (i, v) in c.pillars.iter_mut().enumerate() {
            *v = 77 + i as i16 * 173;
        }
        c.unemployment = 200;
        c.laws_adopted.w = [(1 << 9) | (1 << 18) | 1, (1 << 4) | (1 << 5)];
        for (i, v) in c.region_gap.iter_mut().enumerate() {
            *v = (127 - i as i32 * 19) as i8;
        }
        c
    }

    fn gaps(c: &Country) -> [i16; 14] {
        core::array::from_fn(|r| sim_region_gap_target(c, r as u8))
    }

    fn pops(c: &Country) -> [i16; 14] {
        core::array::from_fn(|r| sim_region_popularity(c, r as u8))
    }

    #[test]
    fn profiles_are_consistent() {
        for p in REGION_PROFILES.iter() {
            assert_eq!(p.weight.iter().map(|&w| w as u32).sum::<u32>(), 100);
        }
        assert_eq!(REGION_PROFILES[REG_ILE_DE_FRANCE as usize].pop_share, 1240);
        assert_eq!(REGION_PROFILES[REG_CORSE as usize].pop_share, 35);
        assert_eq!(REGION_PROFILES[REG_PACA as usize].sens, [3, 4, 2, 1, 7, 2]);
        assert_eq!(core::mem::size_of::<RegionProfile>(), 14);
    }

    #[test]
    fn region_laws_are_in_range() {
        for &(law, region, _) in REGION_LAWS.iter() {
            assert!(law < 40 && region < REG_END);
        }
    }

    #[test]
    fn gap_target_and_popularity_match_c() {
        let a = country_a();
        assert_eq!(gaps(&a), [0; 14]);
        assert_eq!(
            pops(&a),
            [
                461, 464, 471, 462, 467, 466, 465, 465, 467, 467, 467, 467, 464, 466
            ]
        );
        let b = country_b();
        assert_eq!(
            gaps(&b),
            [
                -100, 40, 86, -29, 100, 83, 49, -27, 56, 42, -63, -67, -48, 0
            ]
        );
        assert_eq!(
            pops(&b),
            [
                332, 412, 312, 422, 502, 502, 522, 542, 572, 532, 572, 612, 632, 500
            ]
        );
        let c = country_c();
        assert_eq!(
            gaps(&c),
            [-19, -5, 8, 19, -10, -16, 14, -15, -6, -1, -20, 11, -18, 0]
        );
        assert_eq!(
            pops(&c),
            [
                600, 598, 617, 545, 556, 533, 505, 486, 478, 459, 440, 425, 385, 499
            ]
        );
    }

    #[test]
    fn invalid_region() {
        let c = country_c();
        assert_eq!(sim_region_gap_target(&c, 13), 0);
        assert_eq!(sim_region_gap_target(&c, 255), 0);
        assert_eq!(sim_region_popularity(&c, 13), sim_popularity(&c));
        assert_eq!(sim_region_popularity(&c, 255), 499);
    }

    #[test]
    fn init_and_update_match_c() {
        let reset = |c: &mut Country| {
            for (i, v) in c.region_gap.iter_mut().enumerate() {
                *v = (127 - i as i32 * 19) as i8;
            }
        };
        let mut c = country_c();
        sim_region_init(&mut c);
        assert_eq!(
            c.region_gap,
            [-19, -5, 8, 19, -10, -16, 14, -15, -6, -1, -20, 11, -18]
        );
        reset(&mut c);
        let want4 = [
            [100, 89, 75, 61, 41, 24, 13, -8, -22, -37, -56, -66, -87],
            [80, 73, 64, 54, 32, 17, 13, -9, -19, -31, -50, -53, -75],
            [63, 60, 55, 48, 25, 11, 13, -10, -17, -26, -45, -42, -65],
        ];
        for w in want4 {
            sim_region_update(&mut c);
            assert_eq!(c.region_gap, w);
        }
        c.turns_per_year = 12;
        reset(&mut c);
        let want12 = [
            [100, 100, 84, 67, 48, 29, 13, -7, -24, -42, -61, -77, -96],
            [93, 94, 80, 64, 45, 26, 13, -7, -23, -40, -59, -72, -92],
            [87, 88, 76, 61, 42, 24, 13, -7, -22, -38, -57, -67, -88],
        ];
        for w in want12 {
            sim_region_update(&mut c);
            assert_eq!(c.region_gap, w);
        }
    }

    #[test]
    fn law_mask_get_bounds() {
        let m = LawMask {
            w: [1, 0x8000_0000],
        };
        assert_eq!(law_mask_get(&m, 0), 1);
        assert_eq!(law_mask_get(&m, 63), 1);
        assert_eq!(law_mask_get(&m, 62), 0);
        assert_eq!(law_mask_get(&m, 64), 0);
        assert_eq!(law_mask_get(&m, 255), 0);
    }
}
