//! Translation of `src/sim/effects.c` / `effects.h` (reference tag v4.1).

use crate::sim_state::*;

// Effect keys (`EffectKey`, sim/effects.h). Order is part of the contract.
pub const EFF_NONE: u8 = 0;
pub const EFF_POP_POPULAIRES: u8 = 1;
pub const EFF_POP_MOYENNES: u8 = 2;
pub const EFF_POP_AISEES: u8 = 3;
pub const EFF_POP_TOUS: u8 = 4;
pub const EFF_CROISSANCE: u8 = 5;
pub const EFF_CHOMAGE: u8 = 6;
pub const EFF_DETTE: u8 = 7;
pub const EFF_SOCIAL: u8 = 8;
pub const EFF_ECONOMIE: u8 = 9;
pub const EFF_TECHNOLOGIE: u8 = 10;
pub const EFF_ECOLOGIE: u8 = 11;
pub const EFF_SECURITE: u8 = 12;
pub const EFF_INTERNATIONAL: u8 = 13;
pub const EFF_TENSION: u8 = 14;
pub const EFF_SCANDALE: u8 = 15;
pub const EFF_DEFIANCE: u8 = 16;
pub const EFF_CP: u8 = 17;
pub const EFF_REL_G1: u8 = 18;
pub const EFF_REL_G2: u8 = 19;
pub const EFF_REL_G3: u8 = 20;
pub const EFF_REL_G4: u8 = 21;
pub const EFF_REL_G5: u8 = 22;
pub const EFF_REL_PARTI: u8 = 23;
pub const EFF_POP_RETRAITES: u8 = 24;
pub const EFF_POP_JEUNES: u8 = 25;
pub const EFF_COUNT: u8 = 26;
/// V4 new name of `EFF_POP_AISEES` (same key).
pub const EFF_POP_CADRES: u8 = EFF_POP_AISEES;

// sim_apply_effect indexes pillars[] and gauges[] by key - EFF_SOCIAL / EFF_TENSION
// (effects.c:3-9).
const _: () = {
    assert!(EFF_ECONOMIE - EFF_SOCIAL == PIL_ECONOMIE);
    assert!(EFF_TECHNOLOGIE - EFF_SOCIAL == PIL_TECHNOLOGIE);
    assert!(EFF_ECOLOGIE - EFF_SOCIAL == PIL_ECOLOGIE);
    assert!(EFF_SECURITE - EFF_SOCIAL == PIL_SECURITE);
    assert!(EFF_INTERNATIONAL - EFF_SOCIAL == PIL_INTERNATIONAL);
    assert!(EFF_SCANDALE - EFF_TENSION == JAUGE_SCANDALE);
    assert!(EFF_DEFIANCE - EFF_TENSION == JAUGE_DEFIANCE);
};

/// Readable units -> internal units factor for a key (0 if unknown).
pub fn sim_effect_scale(key: u8) -> i16 {
    match key {
        EFF_POP_POPULAIRES | EFF_POP_MOYENNES | EFF_POP_AISEES | EFF_POP_TOUS
        | EFF_POP_RETRAITES | EFF_POP_JEUNES => 10,
        EFF_CROISSANCE | EFF_CHOMAGE => 10,
        EFF_DETTE => 5,
        EFF_SOCIAL | EFF_ECONOMIE | EFF_TECHNOLOGIE | EFF_ECOLOGIE | EFF_SECURITE
        | EFF_INTERNATIONAL => 10,
        EFF_SCANDALE => 2,
        EFF_TENSION | EFF_DEFIANCE | EFF_CP | EFF_REL_G1 | EFF_REL_G2 | EFF_REL_G3 | EFF_REL_G4
        | EFF_REL_G5 | EFF_REL_PARTI => 1,
        _ => 0,
    }
}

/// Electorate targeted by a single-electorate `POP_*` key, `ELEC_COUNT` otherwise
/// (including `EFF_POP_TOUS`).
pub fn sim_effect_elec(key: u8) -> u8 {
    match key {
        EFF_POP_POPULAIRES => ELEC_POPULAIRES,
        EFF_POP_MOYENNES => ELEC_MOYENNES,
        EFF_POP_AISEES => ELEC_CADRES,
        EFF_POP_RETRAITES => ELEC_RETRAITES,
        EFF_POP_JEUNES => ELEC_JEUNES,
        _ => ELEC_COUNT,
    }
}

fn add16(p: &mut i16, d: i32, lo: i16, hi: i16) {
    *p = sim_clamp((*p as i32).wrapping_add(d), lo, hi);
}

fn add8(p: &mut u8, d: i32, hi: i16) {
    *p = sim_clamp((*p as i32).wrapping_add(d), 0, hi) as u8;
}

/// Applies one effect (readable units): conversion to internal units, then clamping.
pub fn sim_apply_effect(c: &mut Country, key: u8, value: i8) {
    let d = (value as i32).wrapping_mul(sim_effect_scale(key) as i32);

    match key {
        EFF_POP_POPULAIRES | EFF_POP_MOYENNES | EFF_POP_AISEES | EFF_POP_RETRAITES
        | EFF_POP_JEUNES => {
            add16(
                &mut c.opinion[sim_effect_elec(key) as usize],
                d,
                OPINION_MIN,
                OPINION_MAX,
            );
        }
        EFF_POP_TOUS => {
            for o in c.opinion.iter_mut() {
                add16(o, d, OPINION_MIN, OPINION_MAX);
            }
        }
        EFF_CROISSANCE => add16(&mut c.growth, d, GROWTH_MIN, GROWTH_MAX),
        EFF_CHOMAGE => add16(&mut c.unemployment, d, UNEMP_MIN, UNEMP_MAX),
        EFF_DETTE => add16(&mut c.debt, d, DEBT_MIN, DEBT_MAX),
        EFF_SOCIAL | EFF_ECONOMIE | EFF_TECHNOLOGIE | EFF_ECOLOGIE | EFF_SECURITE
        | EFF_INTERNATIONAL => add16(
            &mut c.pillars[(key - EFF_SOCIAL) as usize],
            d,
            PILLAR_MIN,
            PILLAR_MAX,
        ),
        EFF_TENSION | EFF_SCANDALE | EFF_DEFIANCE => {
            add8(&mut c.gauges[(key - EFF_TENSION) as usize], d, GAUGE_MAX)
        }
        EFF_CP => add8(&mut c.cp, d, CP_MAX),
        EFF_REL_G1 | EFF_REL_G2 | EFF_REL_G3 | EFF_REL_G4 | EFF_REL_G5 => add8(
            &mut c.relation[(key - EFF_REL_G1) as usize],
            d,
            RELATION_MAX,
        ),
        EFF_REL_PARTI => {
            // effects.c:98: no effect when player_group is out of range.
            if c.player_group < GRP_COUNT {
                add8(&mut c.relation[c.player_group as usize], d, RELATION_MAX);
            }
        }
        _ => {} // unknown key: ignored
    }
}

/// Applies a list of effects; the C `count` is a `u8`, so the slice is the caller's job.
pub fn sim_apply_effects(c: &mut Country, effects: &[Effect]) {
    for e in effects {
        sim_apply_effect(c, e.key, e.value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn country() -> Country {
        Country::default()
    }

    #[test]
    fn scale_table() {
        assert_eq!(sim_effect_scale(EFF_NONE), 0);
        assert_eq!(sim_effect_scale(EFF_COUNT), 0);
        assert_eq!(sim_effect_scale(255), 0);
        assert_eq!(sim_effect_scale(EFF_DETTE), 5);
        assert_eq!(sim_effect_scale(EFF_SCANDALE), 2);
        assert_eq!(sim_effect_scale(EFF_TENSION), 1);
        assert_eq!(sim_effect_scale(EFF_POP_JEUNES), 10);
        assert_eq!(sim_effect_scale(EFF_INTERNATIONAL), 10);
        assert_eq!(sim_effect_scale(EFF_REL_PARTI), 1);
    }

    #[test]
    fn elec_mapping() {
        assert_eq!(sim_effect_elec(EFF_POP_POPULAIRES), ELEC_POPULAIRES);
        assert_eq!(sim_effect_elec(EFF_POP_CADRES), ELEC_CADRES);
        assert_eq!(sim_effect_elec(EFF_POP_RETRAITES), ELEC_RETRAITES);
        assert_eq!(sim_effect_elec(EFF_POP_TOUS), ELEC_COUNT);
        assert_eq!(sim_effect_elec(EFF_DETTE), ELEC_COUNT);
        assert_eq!(sim_effect_elec(200), ELEC_COUNT);
    }

    #[test]
    fn opinion_bounds_and_extremes() {
        let mut c = country();
        c.opinion[1] = 500;
        sim_apply_effect(&mut c, EFF_POP_MOYENNES, 127);
        assert_eq!(c.opinion[1], 1000);
        sim_apply_effect(&mut c, EFF_POP_MOYENNES, -128);
        assert_eq!(c.opinion[1], 0);
        c.opinion[1] = 500;
        sim_apply_effect(&mut c, EFF_POP_MOYENNES, -5);
        assert_eq!(c.opinion[1], 450);
        assert_eq!(c.opinion[0], 0);
    }

    #[test]
    fn pop_tous_hits_all() {
        let mut c = country();
        c.opinion = [10, 990, 500, 0, 1000];
        sim_apply_effect(&mut c, EFF_POP_TOUS, 3);
        assert_eq!(c.opinion, [40, 1000, 530, 30, 1000]);
    }

    #[test]
    fn growth_unemp_debt_bounds() {
        let mut c = country();
        sim_apply_effect(&mut c, EFF_CROISSANCE, 127);
        assert_eq!(c.growth, 800);
        sim_apply_effect(&mut c, EFF_CROISSANCE, -128);
        assert_eq!(c.growth, -480);
        sim_apply_effect(&mut c, EFF_CROISSANCE, -128);
        assert_eq!(c.growth, -800);
        sim_apply_effect(&mut c, EFF_CHOMAGE, -128);
        assert_eq!(c.unemployment, 200);
        sim_apply_effect(&mut c, EFF_CHOMAGE, 127);
        assert_eq!(c.unemployment, 1270 + 200);
        sim_apply_effect(&mut c, EFF_CHOMAGE, 127);
        sim_apply_effect(&mut c, EFF_CHOMAGE, 127);
        assert_eq!(c.unemployment, 2500);
        sim_apply_effect(&mut c, EFF_DETTE, -128);
        assert_eq!(c.debt, 0);
        sim_apply_effect(&mut c, EFF_DETTE, 127);
        assert_eq!(c.debt, 635);
        for _ in 0..10 {
            sim_apply_effect(&mut c, EFF_DETTE, 127);
        }
        assert_eq!(c.debt, 3000);
    }

    #[test]
    fn pillars_index_each_key() {
        let mut c = country();
        let keys = [
            EFF_SOCIAL,
            EFF_ECONOMIE,
            EFF_TECHNOLOGIE,
            EFF_ECOLOGIE,
            EFF_SECURITE,
            EFF_INTERNATIONAL,
        ];
        for (i, k) in keys.iter().enumerate() {
            sim_apply_effect(&mut c, *k, (i as i8 + 1) * 10);
        }
        assert_eq!(c.pillars, [100, 200, 300, 400, 500, 600]);
        sim_apply_effect(&mut c, EFF_INTERNATIONAL, 127);
        assert_eq!(c.pillars[5], 1000);
        sim_apply_effect(&mut c, EFF_SOCIAL, -128);
        assert_eq!(c.pillars[0], 0);
    }

    #[test]
    fn gauges_cp_relations() {
        let mut c = country();
        sim_apply_effect(&mut c, EFF_TENSION, 127);
        assert_eq!(c.gauges, [100, 0, 0]);
        sim_apply_effect(&mut c, EFF_SCANDALE, 30);
        assert_eq!(c.gauges, [100, 60, 0]);
        sim_apply_effect(&mut c, EFF_SCANDALE, 127);
        assert_eq!(c.gauges[1], 100);
        sim_apply_effect(&mut c, EFF_DEFIANCE, -128);
        assert_eq!(c.gauges[2], 0);
        sim_apply_effect(&mut c, EFF_CP, 127);
        assert_eq!(c.cp, 15);
        sim_apply_effect(&mut c, EFF_CP, -128);
        assert_eq!(c.cp, 0);
        for (i, k) in [EFF_REL_G1, EFF_REL_G2, EFF_REL_G3, EFF_REL_G4, EFF_REL_G5]
            .iter()
            .enumerate()
        {
            sim_apply_effect(&mut c, *k, i as i8 + 1);
        }
        assert_eq!(c.relation, [1, 2, 3, 4, 5]);
        sim_apply_effect(&mut c, EFF_REL_G5, 127);
        assert_eq!(c.relation[4], 100);
    }

    #[test]
    fn rel_parti_uses_player_group() {
        let mut c = country();
        c.player_group = GRP_G3;
        sim_apply_effect(&mut c, EFF_REL_PARTI, 7);
        assert_eq!(c.relation, [0, 0, 7, 0, 0]);
        let before = c;
        c.player_group = GRP_COUNT;
        sim_apply_effect(&mut c, EFF_REL_PARTI, 7);
        c.player_group = 255;
        sim_apply_effect(&mut c, EFF_REL_PARTI, 7);
        c.player_group = GRP_G3;
        assert_eq!(c.relation, before.relation);
    }

    #[test]
    fn unknown_keys_ignored() {
        for k in [EFF_NONE, EFF_COUNT, 27, 100, 255] {
            let mut c = country();
            c.opinion = [1, 2, 3, 4, 5];
            c.player_group = 2;
            let before = c;
            sim_apply_effect(&mut c, k, 127);
            sim_apply_effect(&mut c, k, -128);
            assert_eq!(c, before);
        }
    }

    #[test]
    fn effects_list_in_order() {
        let mut c = country();
        let list = [
            Effect {
                key: EFF_CP,
                value: 10,
            },
            Effect {
                key: EFF_CP,
                value: -3,
            },
            Effect {
                key: EFF_NONE,
                value: 1,
            },
        ];
        sim_apply_effects(&mut c, &list);
        assert_eq!(c.cp, 7);
        sim_apply_effects(&mut c, &[]);
        assert_eq!(c.cp, 7);
    }
}
