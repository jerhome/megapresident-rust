//! Translation of `src/sim/laws.c` / `laws.h` (reference tag v4.1): laws described as data.

use crate::cohab::sim_law_sovereign;
use crate::effects::*;
use crate::sim_state::*;

// Law identifiers (`LOI_*`, laws.h).
pub const LOI_SMIC: u8 = 0;
pub const LOI_IS: u8 = 1;
pub const LOI_RENOV: u8 = 2;
pub const LOI_POLICE: u8 = 3;
pub const LOI_CIR: u8 = 4;
pub const LOI_RETRAITES: u8 = 5;
pub const LOI_ISF: u8 = 6;
pub const LOI_HOPITAL: u8 = 7;
pub const LOI_ECOLE: u8 = 8;
pub const LOI_ENERGIE: u8 = 9;
pub const LOI_TRANSPORTS: u8 = 10;
pub const LOI_IMMIGRATION: u8 = 11;
pub const LOI_CHOMAGE: u8 = 12;
pub const LOI_NUMERIQUE: u8 = 13;
pub const LOI_LOGEMENT: u8 = 14;
pub const LOI_SURPROFITS: u8 = 15;
pub const LOI_SEMAINE4J: u8 = 16;
pub const LOI_CANTINE: u8 = 17;
pub const LOI_VOLS_COURTS: u8 = 18;
pub const LOI_DESERTS_MED: u8 = 19;
pub const LOI_RIC: u8 = 20;
pub const LOI_PROPORTIONNELLE: u8 = 21;
pub const LOI_AIDE_DEV: u8 = 22;
pub const LOI_POLICE_PROX: u8 = 23;
pub const LOI_ENCADREMENT: u8 = 24;
pub const LOI_BIO_CANTINE: u8 = 25;
pub const LOI_CULTURE: u8 = 26;
pub const LOI_FLAT_TAX: u8 = 27;
pub const LOI_LICENCIEMENT: u8 = 28;
pub const LOI_UNIFORME: u8 = 29;
pub const LOI_VIDEO: u8 = 30;
pub const LOI_PARLEMENTAIRES: u8 = 31;
pub const LOI_LPM: u8 = 32;
pub const LOI_SERVICE_MIL: u8 = 33;
pub const LOI_ALLIANCE: u8 = 34;
pub const LOI_EXPORT_ARMES: u8 = 35;
pub const LOI_AGRI_PRODUCT: u8 = 36;
pub const LOI_CARBONE: u8 = 37;
pub const LOI_CYBER: u8 = 38;
pub const LOI_PEINES_PLANCHERS: u8 = 39;
/// Number of laws.
pub const LOI_COUNT: u8 = 40;

pub const LAW_MAX_EFFECTS: usize = 6;
pub const LAW_MAX_IMMEDIATE: usize = 4;

// Results of `law_can_propose` and `sim_propose_law` (laws.h).
pub const LAW_OK: u8 = 0;
pub const LAW_ERR_ID: u8 = 1;
pub const LAW_ERR_CP: u8 = 2;
pub const LAW_ERR_ADOPTED: u8 = 3;
pub const LAW_ERR_FULL: u8 = 4;
pub const LAW_ERR_493: u8 = 5;
pub const LAW_ERR_STATE: u8 = 6;
pub const LAW_ERR_COHAB: u8 = 7;

/// A law (`LawDef`, laws.h), 27 bytes on the 68000.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LawDef {
    pub id: u8,
    /// Political capital.
    pub cost: u8,
    /// Delay of the effects, in quarters.
    pub delay_q: u8,
    /// -100 (left) ... +100 (right).
    pub orientation: i8,
    pub n_effects: u8,
    pub n_immediate: u8,
    /// Deferred effects, applied at maturity.
    pub effects: [Effect; LAW_MAX_EFFECTS],
    /// Effects applied on adoption (mostly opinion).
    pub immediate: [Effect; LAW_MAX_IMMEDIATE],
    /// Sovereignty law: the president may propose it during a cohabitation.
    pub sovereign: u8,
}

/// Effects of a table entry; the unused slots are zero, as in the C initializer.
const fn fx<const N: usize>(list: &[(u8, i8)]) -> [Effect; N] {
    let mut out = [Effect { key: 0, value: 0 }; N];
    let mut i = 0;
    while i < list.len() {
        let (key, value) = list[i];
        out[i] = Effect { key, value };
        i += 1;
    }
    out
}

const fn law(
    (id, cost, delay_q, orientation): (u8, u8, u8, i8),
    (n_effects, n_immediate): (u8, u8),
    effects: &[(u8, i8)],
    immediate: &[(u8, i8)],
    sovereign: u8,
) -> LawDef {
    LawDef {
        id,
        cost,
        delay_q,
        orientation,
        n_effects,
        n_immediate,
        effects: fx(effects),
        immediate: fx(immediate),
        sovereign,
    }
}

/// `law_defs` (laws.c:8-175), in `LOI_*` order, values in readable units. Exported under its C
/// name by `mp-ffi`.
pub static LAW_DEFS: [LawDef; LOI_COUNT as usize] = [
    law(
        (LOI_SMIC, 4, 2, -60),
        (4, 2),
        &[
            (EFF_SOCIAL, 8),
            (EFF_ECONOMIE, -3),
            (EFF_CHOMAGE, 2),
            (EFF_TENSION, -6),
        ],
        &[
            (EFF_POP_POPULAIRES, 4),
            (EFF_POP_CADRES, -3),
            (EFF_POP_JEUNES, 2),
        ],
        0,
    ),
    law(
        (LOI_IS, 4, 3, 50),
        (6, 2),
        &[
            (EFF_ECONOMIE, 8),
            (EFF_CROISSANCE, 3),
            (EFF_CHOMAGE, -2),
            (EFF_DETTE, 2),
            (EFF_SOCIAL, -3),
            (EFF_TENSION, 3),
        ],
        &[
            (EFF_POP_CADRES, 4),
            (EFF_POP_POPULAIRES, -3),
            (EFF_POP_JEUNES, -1),
        ],
        0,
    ),
    law(
        (LOI_RENOV, 5, 3, -30),
        (5, 1),
        &[
            (EFF_ECOLOGIE, 10),
            (EFF_CHOMAGE, -2),
            (EFF_CROISSANCE, 2),
            (EFF_DETTE, 2),
            (EFF_SOCIAL, 2),
        ],
        &[
            (EFF_POP_MOYENNES, 2),
            (EFF_POP_JEUNES, 2),
            (EFF_POP_RETRAITES, 1),
        ],
        0,
    ),
    law(
        (LOI_POLICE, 3, 2, 40),
        (3, 3),
        &[(EFF_SECURITE, 10), (EFF_DETTE, 1), (EFF_SOCIAL, -1)],
        &[
            (EFF_POP_MOYENNES, 2),
            (EFF_POP_RETRAITES, 2),
            (EFF_POP_JEUNES, -2),
            (EFF_POP_POPULAIRES, -1),
        ],
        1,
    ),
    law(
        (LOI_CIR, 4, 4, 20),
        (4, 1),
        &[
            (EFF_TECHNOLOGIE, 12),
            (EFF_ECONOMIE, 4),
            (EFF_CROISSANCE, 2),
            (EFF_DETTE, 1),
        ],
        &[(EFF_POP_CADRES, 1), (EFF_POP_JEUNES, 1)],
        1,
    ),
    // V1
    law(
        (LOI_RETRAITES, 6, 4, 40),
        (4, 3),
        &[
            (EFF_DETTE, -6),
            (EFF_ECONOMIE, 5),
            (EFF_CROISSANCE, 1),
            (EFF_SOCIAL, -5),
        ],
        &[
            (EFF_POP_POPULAIRES, -4),
            (EFF_POP_MOYENNES, -2),
            (EFF_POP_RETRAITES, -5),
            (EFF_TENSION, 8),
        ],
        0,
    ),
    law(
        (LOI_ISF, 4, 2, -60),
        (4, 2),
        &[
            (EFF_DETTE, -3),
            (EFF_SOCIAL, 3),
            (EFF_ECONOMIE, -3),
            (EFF_CROISSANCE, -1),
        ],
        &[
            (EFF_POP_POPULAIRES, 3),
            (EFF_POP_CADRES, -5),
            (EFF_POP_RETRAITES, -1),
        ],
        0,
    ),
    law(
        (LOI_HOPITAL, 5, 3, -30),
        (4, 2),
        &[
            (EFF_SOCIAL, 8),
            (EFF_SECURITE, 2),
            (EFF_TENSION, -4),
            (EFF_DETTE, 3),
        ],
        &[
            (EFF_POP_POPULAIRES, 2),
            (EFF_POP_MOYENNES, 2),
            (EFF_POP_RETRAITES, 3),
        ],
        0,
    ),
    law(
        (LOI_ECOLE, 4, 4, -20),
        (4, 1),
        &[
            (EFF_TECHNOLOGIE, 6),
            (EFF_SOCIAL, 4),
            (EFF_ECONOMIE, 2),
            (EFF_DETTE, 3),
        ],
        &[(EFF_POP_MOYENNES, 2), (EFF_POP_JEUNES, 3)],
        0,
    ),
    law(
        (LOI_ENERGIE, 6, 4, 20),
        (5, 2),
        &[
            (EFF_ECOLOGIE, 6),
            (EFF_ECONOMIE, 4),
            (EFF_TECHNOLOGIE, 4),
            (EFF_CROISSANCE, 1),
            (EFF_DETTE, 4),
        ],
        &[
            (EFF_POP_MOYENNES, 1),
            (EFF_POP_CADRES, 1),
            (EFF_POP_JEUNES, 1),
        ],
        1,
    ),
    law(
        (LOI_TRANSPORTS, 5, 3, -40),
        (4, 2),
        &[
            (EFF_ECOLOGIE, 7),
            (EFF_SOCIAL, 3),
            (EFF_TENSION, -3),
            (EFF_DETTE, 3),
        ],
        &[
            (EFF_POP_POPULAIRES, 3),
            (EFF_POP_MOYENNES, 1),
            (EFF_POP_JEUNES, 2),
        ],
        0,
    ),
    law(
        (LOI_IMMIGRATION, 4, 2, 70),
        (5, 3),
        &[
            (EFF_SECURITE, 6),
            (EFF_SOCIAL, -4),
            (EFF_ECONOMIE, -2),
            (EFF_TENSION, 4),
            (EFF_INTERNATIONAL, -2),
        ],
        &[
            (EFF_POP_MOYENNES, 2),
            (EFF_POP_RETRAITES, 2),
            (EFF_POP_POPULAIRES, -1),
            (EFF_POP_JEUNES, -2),
        ],
        1,
    ),
    law(
        (LOI_CHOMAGE, 5, 3, 50),
        (4, 3),
        &[
            (EFF_CHOMAGE, -3),
            (EFF_ECONOMIE, 3),
            (EFF_DETTE, -3),
            (EFF_SOCIAL, -5),
        ],
        &[
            (EFF_POP_POPULAIRES, -3),
            (EFF_POP_CADRES, 2),
            (EFF_POP_JEUNES, -3),
            (EFF_TENSION, 5),
        ],
        0,
    ),
    law(
        (LOI_NUMERIQUE, 3, 2, -20),
        (3, 2),
        &[(EFF_DETTE, -3), (EFF_SOCIAL, 2), (EFF_TECHNOLOGIE, -2)],
        &[
            (EFF_POP_POPULAIRES, 2),
            (EFF_POP_CADRES, -1),
            (EFF_POP_JEUNES, -1),
        ],
        0,
    ),
    law(
        (LOI_LOGEMENT, 5, 3, -30),
        (5, 1),
        &[
            (EFF_SOCIAL, 6),
            (EFF_CHOMAGE, -1),
            (EFF_CROISSANCE, 1),
            (EFF_ECOLOGIE, -1),
            (EFF_DETTE, 3),
        ],
        &[(EFF_POP_POPULAIRES, 3), (EFF_POP_JEUNES, 3)],
        0,
    ),
    // V2
    law(
        (LOI_SURPROFITS, 4, 2, -55),
        (2, 3),
        &[(EFF_DETTE, -3), (EFF_ECONOMIE, -4)],
        &[
            (EFF_POP_POPULAIRES, 3),
            (EFF_POP_CADRES, -3),
            (EFF_POP_RETRAITES, 1),
            (EFF_REL_PARTI, 2),
        ],
        0,
    ),
    law(
        (LOI_SEMAINE4J, 5, 3, -60),
        (3, 2),
        &[(EFF_CROISSANCE, -2), (EFF_CHOMAGE, -2), (EFF_SOCIAL, 6)],
        &[
            (EFF_POP_POPULAIRES, 4),
            (EFF_POP_MOYENNES, 1),
            (EFF_POP_JEUNES, 2),
        ],
        0,
    ),
    law(
        (LOI_CANTINE, 3, 2, -35),
        (2, 2),
        &[(EFF_SOCIAL, 6), (EFF_DETTE, 2)],
        &[
            (EFF_POP_POPULAIRES, 3),
            (EFF_POP_MOYENNES, 2),
            (EFF_POP_JEUNES, 1),
        ],
        0,
    ),
    law(
        (LOI_VOLS_COURTS, 3, 2, -45),
        (2, 3),
        &[(EFF_ECOLOGIE, 8), (EFF_ECONOMIE, -2)],
        &[
            (EFF_POP_CADRES, -2),
            (EFF_POP_MOYENNES, 1),
            (EFF_POP_JEUNES, 2),
            (EFF_REL_PARTI, 2),
        ],
        0,
    ),
    law(
        (LOI_DESERTS_MED, 3, 3, -25),
        (3, 2),
        &[(EFF_SOCIAL, 6), (EFF_TENSION, -2), (EFF_DETTE, 1)],
        &[
            (EFF_POP_POPULAIRES, 2),
            (EFF_POP_MOYENNES, 2),
            (EFF_POP_RETRAITES, 3),
        ],
        0,
    ),
    law(
        (LOI_RIC, 5, 4, -30),
        (2, 2),
        &[(EFF_DEFIANCE, -4), (EFF_TENSION, 2)],
        &[(EFF_POP_TOUS, 2), (EFF_REL_PARTI, 1)],
        1,
    ),
    law(
        (LOI_PROPORTIONNELLE, 6, 4, -35),
        (2, 2),
        &[(EFF_DEFIANCE, -3), (EFF_TENSION, -2)],
        &[(EFF_POP_TOUS, 1), (EFF_REL_PARTI, -2)],
        1,
    ),
    law(
        (LOI_AIDE_DEV, 3, 2, -30),
        (3, 3),
        &[(EFF_DETTE, 2), (EFF_DEFIANCE, -2), (EFF_INTERNATIONAL, 8)],
        &[
            (EFF_POP_POPULAIRES, 1),
            (EFF_POP_CADRES, -1),
            (EFF_POP_JEUNES, 1),
            (EFF_REL_PARTI, 2),
        ],
        1,
    ),
    law(
        (LOI_POLICE_PROX, 3, 3, -30),
        (3, 1),
        &[(EFF_SECURITE, 4), (EFF_TENSION, -4), (EFF_DETTE, 1)],
        &[(EFF_POP_POPULAIRES, 2), (EFF_POP_RETRAITES, 1)],
        1,
    ),
    law(
        (LOI_ENCADREMENT, 3, 2, -40),
        (2, 3),
        &[(EFF_ECONOMIE, -2), (EFF_SOCIAL, 4)],
        &[
            (EFF_POP_POPULAIRES, 3),
            (EFF_POP_MOYENNES, 1),
            (EFF_POP_CADRES, -2),
            (EFF_POP_JEUNES, 3),
        ],
        0,
    ),
    law(
        (LOI_BIO_CANTINE, 3, 3, -25),
        (3, 2),
        &[(EFF_ECOLOGIE, 6), (EFF_SOCIAL, 2), (EFF_DETTE, 1)],
        &[
            (EFF_POP_MOYENNES, 1),
            (EFF_POP_JEUNES, 2),
            (EFF_REL_PARTI, 1),
        ],
        0,
    ),
    law(
        (LOI_CULTURE, 2, 2, -20),
        (2, 2),
        &[(EFF_TECHNOLOGIE, 2), (EFF_DETTE, 1)],
        &[
            (EFF_POP_MOYENNES, 2),
            (EFF_POP_POPULAIRES, 1),
            (EFF_POP_JEUNES, 3),
        ],
        0,
    ),
    law(
        (LOI_FLAT_TAX, 4, 2, 60),
        (3, 2),
        &[(EFF_ECONOMIE, 6), (EFF_CROISSANCE, 2), (EFF_DETTE, 2)],
        &[
            (EFF_POP_CADRES, 3),
            (EFF_POP_POPULAIRES, -3),
            (EFF_POP_JEUNES, -1),
        ],
        0,
    ),
    law(
        (LOI_LICENCIEMENT, 5, 3, 55),
        (3, 2),
        &[(EFF_CHOMAGE, -3), (EFF_CROISSANCE, 2), (EFF_TENSION, 4)],
        &[
            (EFF_POP_POPULAIRES, -3),
            (EFF_POP_CADRES, 2),
            (EFF_POP_JEUNES, -2),
        ],
        0,
    ),
    law(
        (LOI_UNIFORME, 2, 1, 40),
        (2, 3),
        &[(EFF_TENSION, 2), (EFF_SOCIAL, -2)],
        &[
            (EFF_POP_MOYENNES, 2),
            (EFF_POP_RETRAITES, 2),
            (EFF_POP_JEUNES, -1),
            (EFF_REL_PARTI, 1),
        ],
        0,
    ),
    law(
        (LOI_VIDEO, 3, 2, 60),
        (4, 1),
        &[
            (EFF_SECURITE, 6),
            (EFF_TENSION, 3),
            (EFF_DEFIANCE, 2),
            (EFF_DETTE, 1),
        ],
        &[
            (EFF_POP_CADRES, 2),
            (EFF_POP_RETRAITES, 2),
            (EFF_POP_JEUNES, -2),
        ],
        1,
    ),
    law(
        (LOI_PARLEMENTAIRES, 5, 4, 35),
        (2, 2),
        &[(EFF_DETTE, -1), (EFF_DEFIANCE, -2)],
        &[(EFF_POP_TOUS, 1), (EFF_REL_PARTI, -3)],
        1,
    ),
    law(
        (LOI_LPM, 4, 4, 50),
        (4, 2),
        &[
            (EFF_SECURITE, 6),
            (EFF_TECHNOLOGIE, 4),
            (EFF_DETTE, 3),
            (EFF_INTERNATIONAL, 3),
        ],
        &[
            (EFF_POP_CADRES, 1),
            (EFF_POP_RETRAITES, 1),
            (EFF_REL_PARTI, 2),
        ],
        1,
    ),
    law(
        (LOI_SERVICE_MIL, 5, 4, 55),
        (4, 2),
        &[
            (EFF_SECURITE, 4),
            (EFF_SOCIAL, 2),
            (EFF_DETTE, 2),
            (EFF_INTERNATIONAL, 2),
        ],
        &[
            (EFF_POP_MOYENNES, 1),
            (EFF_POP_RETRAITES, 3),
            (EFF_POP_POPULAIRES, -1),
            (EFF_POP_JEUNES, -4),
        ],
        1,
    ),
    law(
        (LOI_ALLIANCE, 3, 2, 30),
        (4, 2),
        &[
            (EFF_SECURITE, 4),
            (EFF_DEFIANCE, 1),
            (EFF_ECONOMIE, 2),
            (EFF_INTERNATIONAL, 6),
        ],
        &[
            (EFF_POP_CADRES, 1),
            (EFF_POP_RETRAITES, 1),
            (EFF_REL_PARTI, 1),
        ],
        1,
    ),
    law(
        (LOI_EXPORT_ARMES, 3, 2, 45),
        (5, 1),
        &[
            (EFF_ECONOMIE, 4),
            (EFF_CROISSANCE, 1),
            (EFF_DEFIANCE, 2),
            (EFF_DETTE, -1),
            (EFF_INTERNATIONAL, -4),
        ],
        &[(EFF_POP_POPULAIRES, -1), (EFF_POP_JEUNES, -1)],
        1,
    ),
    law(
        (LOI_AGRI_PRODUCT, 3, 2, 35),
        (4, 1),
        &[
            (EFF_ECONOMIE, 4),
            (EFF_CROISSANCE, 1),
            (EFF_ECOLOGIE, -6),
            (EFF_TENSION, 1),
        ],
        &[(EFF_POP_MOYENNES, 1), (EFF_POP_JEUNES, -1)],
        0,
    ),
    law(
        (LOI_CARBONE, 4, 2, -5),
        (4, 2),
        &[
            (EFF_ECOLOGIE, 6),
            (EFF_DETTE, -1),
            (EFF_TENSION, 3),
            (EFF_INTERNATIONAL, 2),
        ],
        &[
            (EFF_POP_POPULAIRES, -2),
            (EFF_POP_CADRES, -1),
            (EFF_POP_JEUNES, 2),
        ],
        0,
    ),
    law(
        (LOI_CYBER, 2, 2, 10),
        (3, 1),
        &[(EFF_TECHNOLOGIE, 6), (EFF_SECURITE, 2), (EFF_DETTE, 1)],
        &[
            (EFF_POP_MOYENNES, 1),
            (EFF_POP_JEUNES, 1),
            (EFF_POP_RETRAITES, 1),
        ],
        0,
    ),
    law(
        (LOI_PEINES_PLANCHERS, 4, 2, 65),
        (3, 3),
        &[(EFF_SECURITE, 6), (EFF_TENSION, 3), (EFF_DETTE, 1)],
        &[
            (EFF_POP_CADRES, 2),
            (EFF_POP_RETRAITES, 2),
            (EFF_POP_JEUNES, -2),
            (EFF_REL_PARTI, 1),
        ],
        1,
    ),
];

// `inline(always)` on the public functions: the C-ABI wrappers in mp-ffi must not be bare tail
// calls, which LLVM emits as BRA.L (see regions.rs).
/// Effective cost in political capital: 1 less with the reforming PM, at least 1 (laws.c:177-182).
#[inline(always)]
pub fn law_cost(c: &Country, law: &LawDef) -> u8 {
    let mut cost = law.cost;
    if c.pm == PM_REFORMATEUR && cost > 1 {
        cost -= 1;
    }
    cost
}

/// `None` if `id` is invalid.
#[inline(always)]
pub fn law_get(id: u8) -> Option<&'static LawDef> {
    LAW_DEFS.get(id as usize)
}

/// Delay in turns for the current turn length, at least 1 (laws.c:189-194).
#[inline(always)]
pub fn law_delay_turns(c: &Country, law: &LawDef) -> u8 {
    // The zero test is on the u16, before the cut to u8: 256 gives 0 (laws.c:192-193).
    let t = (law.delay_q as i32 * (c.turns_per_year >> 2) as i32) as u16;
    (if t != 0 { t } else { 1 }) as u8
}

#[inline(always)]
pub fn law_is_adopted(c: &Country, id: u8) -> u8 {
    law_mask_get(&c.laws_adopted, id)
}

/// Turns left before a voted law applies, 0 if not pending (laws.c:202-207). Like the C,
/// `n_pending` is at most `SIM_MAX_PENDING` (a panic here beyond it).
#[inline(always)]
pub fn law_pending_turns(c: &Country, id: u8) -> u8 {
    for p in &c.pending[..c.n_pending as usize] {
        if p.law == id {
            return p.turns_left;
        }
    }
    0
}

/// `LAW_OK`, or the reason why the law cannot be proposed (laws.c:208-219).
#[inline(always)]
pub fn law_can_propose(c: &Country, id: u8) -> u8 {
    let Some(law) = law_get(id) else {
        return LAW_ERR_ID;
    };
    if c.status != STATUS_PLAYING {
        return LAW_ERR_STATE;
    }
    if law_is_adopted(c, id) != 0 {
        return LAW_ERR_ADOPTED;
    }
    if c.cohab != 0 && sim_law_sovereign(id) == 0 {
        return LAW_ERR_COHAB;
    }
    if c.cp < law_cost(c, law) {
        return LAW_ERR_CP;
    }
    if c.n_pending as usize >= SIM_MAX_PENDING {
        return LAW_ERR_FULL;
    }
    LAW_OK
}

/// Applies the laws that reach maturity, writes their ids to `out` and returns their number
/// (laws.c:221-244). The rest of `out` is not written. An unknown law is removed and listed,
/// without effect.
#[inline(always)]
pub fn law_process_pending(c: &mut Country, out: &mut [u8; SIM_MAX_PENDING]) -> u8 {
    let mut i: u8 = 0;
    let mut n: u8 = 0;
    while i < c.n_pending {
        let p = &mut c.pending[i as usize];
        if p.turns_left > 1 {
            p.turns_left -= 1;
            i += 1;
            continue;
        }
        let id = p.law;
        if let Some(law) = law_get(id) {
            sim_apply_effects(c, &law.effects[..law.n_effects as usize]);
        }
        out[n as usize] = id;
        n += 1;
        // Ordered removal; the old last entry stays in place (laws.c:236-241).
        let mut j = i as usize;
        while j + 1 < c.n_pending as usize {
            c.pending[j] = c.pending[j + 1];
            j += 1;
        }
        c.n_pending -= 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Hash;

    fn country() -> Country {
        Country {
            turns_per_year: 4,
            cp: 15,
            pm: PM_NONE,
            status: STATUS_PLAYING,
            ..Country::default()
        }
    }

    fn pend(law: u8, turns_left: u8) -> PendingLaw {
        PendingLaw { law, turns_left }
    }

    #[test]
    fn table_matches_c() {
        let mut h = Hash::new();
        for l in &LAW_DEFS {
            for v in [l.id, l.cost, l.delay_q, l.orientation as u8] {
                h.add(v as i32);
            }
            h.add(l.n_effects as i32);
            h.add(l.n_immediate as i32);
            for e in l.effects.iter().chain(&l.immediate) {
                h.add(e.key as i32);
                h.add(e.value as u8 as i32);
            }
            h.add(l.sovereign as i32);
        }
        assert_eq!(h.0, 0xC2CF_3BC7);
        assert_eq!(size_of::<LawDef>(), 27);
    }

    #[test]
    fn cost_and_get() {
        let mut c = country();
        let mut l = LawDef {
            cost: 4,
            ..LawDef::default()
        };
        assert_eq!(law_cost(&c, &l), 4);
        c.pm = PM_REFORMATEUR;
        assert_eq!(law_cost(&c, &l), 3);
        l.cost = 1;
        assert_eq!(law_cost(&c, &l), 1);
        l.cost = 0;
        assert_eq!(law_cost(&c, &l), 0);
        assert_eq!(law_get(LOI_COUNT - 1).map(|l| l.id), Some(LOI_COUNT - 1));
        assert!(law_get(LOI_COUNT).is_none());
    }

    #[test]
    fn delay_cut() {
        let mut c = country();
        let mut l = LawDef::default();
        for (delay_q, tpy, want) in [
            (0, 4, 1),
            (3, 3, 1),
            (3, 4, 3),
            (3, 12, 9),
            (128, 8, 0),
            (255, 12, 253),
        ] {
            l.delay_q = delay_q;
            c.turns_per_year = tpy;
            assert_eq!(law_delay_turns(&c, &l), want, "{delay_q} {tpy}");
        }
    }

    #[test]
    fn refusals_in_order() {
        let mut c = country();
        c.status = STATUS_PLAYING + 1;
        law_mask_set(&mut c.laws_adopted, LOI_SMIC);
        c.cohab = 1;
        c.cp = 0;
        c.n_pending = 8;
        assert_eq!(law_can_propose(&c, LOI_COUNT), LAW_ERR_ID);
        assert_eq!(law_can_propose(&c, LOI_SMIC), LAW_ERR_STATE);
        c.status = STATUS_PLAYING;
        assert_eq!(law_can_propose(&c, LOI_SMIC), LAW_ERR_ADOPTED);
        assert_eq!(law_can_propose(&c, LOI_IS), LAW_ERR_COHAB);
        assert_eq!(law_can_propose(&c, LOI_POLICE), LAW_ERR_CP);
        c.cp = 15;
        assert_eq!(law_can_propose(&c, LOI_POLICE), LAW_ERR_FULL);
        c.n_pending = 7;
        assert_eq!(law_can_propose(&c, LOI_POLICE), LAW_OK);
    }

    #[test]
    fn pending_queue() {
        let mut c = country();
        c.n_pending = 4;
        c.pending[0] = pend(LOI_SMIC, 2);
        c.pending[1] = pend(200, 1);
        c.pending[2] = pend(LOI_POLICE, 0);
        c.pending[3] = pend(LOI_IS, 3);
        assert_eq!(law_pending_turns(&c, LOI_IS), 3);
        assert_eq!(law_pending_turns(&c, LOI_CIR), 0);
        let mut out = [99; SIM_MAX_PENDING];
        assert_eq!(law_process_pending(&mut c, &mut out), 2);
        assert_eq!(out, [200, LOI_POLICE, 99, 99, 99, 99, 99, 99]);
        assert_eq!(c.n_pending, 2);
        assert_eq!(
            c.pending[..4],
            [
                pend(LOI_SMIC, 1),
                pend(LOI_IS, 2),
                pend(LOI_IS, 3),
                pend(LOI_IS, 3)
            ]
        );
        // Only the police law has effects: security +10 (x10).
        assert_eq!(c.pillars[PIL_SECURITE as usize], 100);
    }
}
