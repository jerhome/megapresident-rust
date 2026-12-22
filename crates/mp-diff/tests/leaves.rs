//! Differential tests of the common leaf functions already translated in `mp_core::{sim, budget, institutions,
//! cohab, sim_state}` (no export yet): C reference against Rust.
//!
//! Domain where the C is defined:
//! - `sim_year`, `sim_quarter`: `turns_per_year != 0`;
//! - `sim_law_adopt`: `law_id < 40`, `n_pending < 8`;
//! - `sim_step`: `tpy != 0`, `acc + annual` fits in `i32`, not `i32::MIN` with `tpy == -1`;
//! - everything else: every value (`sim_abs16(i16::MIN)` is an implementation-defined conversion, which wraps
//!   with GCC and Clang; the seat sums wrap in `u16`).

use mp_core::budget::*;
use mp_core::cohab::sim_law_sovereign;
use mp_core::institutions::*;
use mp_core::laws::LOI_COUNT;
use mp_core::sim::*;
use mp_core::sim_state::*;
use mp_diff::country::compare_country;
use mp_diff::r#gen::{Gen, bounds};
use mp_diff::{Calls, check, compare, refc};

/// One call on each side, compared.
fn same<T: PartialEq + std::fmt::Debug>(
    calls: &mut Calls,
    module: &'static str,
    function: &'static str,
    input: impl FnOnce() -> String,
    c: T,
    rust: T,
) {
    calls.tick(function);
    check(compare(module, function, input, "return", c, rust));
}

#[test]
fn tables_and_sizes() {
    check(compare(
        "sim",
        "elec_weight",
        || "table".into(),
        "elec_weight",
        *refc::sim::elec_weight(),
        ELEC_WEIGHT,
    ));
    let rust = [
        core::mem::size_of::<Country>() as u32,
        core::mem::size_of::<mp_core::regions::RegionProfile>() as u32,
        core::mem::size_of::<Effect>() as u32,
    ];
    assert_eq!(refc::sizes(), rust);
}

fn sim_country(calls: &mut Calls, c: &Country) {
    let input = || format!("country={c:?}");
    macro_rules! one {
        ($name:literal, $reference:ident, $rust:ident) => {
            same(
                calls,
                "sim",
                $name,
                input,
                refc::sim::$reference(c),
                $rust(c),
            )
        };
    }
    one!("sim_popularity", popularity, sim_popularity);
    one!("sim_core_opinion", core_opinion, sim_core_opinion);
    one!("sim_mandate_turns", mandate_turns, sim_mandate_turns);
    one!("sim_quarter_tick", quarter_tick, sim_quarter_tick);
    one!("sim_year", year, sim_year);
}

#[test]
fn sim() {
    let mut calls = Calls::default();
    let mut g = Gen::new(5);
    for c in bounds() {
        sim_country(&mut calls, &c);
    }
    // Every (turns_per_year, turn), and turns_per_year == 0 where the C does not divide.
    let mut c = g.realistic();
    for tpy in 0..=u8::MAX {
        for turn in 0..=u8::MAX {
            (c.turns_per_year, c.turn) = (tpy, turn);
            if tpy != 0 {
                sim_country(&mut calls, &c);
                continue;
            }
            let input = || format!("turns_per_year=0, turn={turn}");
            let (a, b) = (refc::sim::mandate_turns(&c), sim_mandate_turns(&c));
            same(&mut calls, "sim", "sim_mandate_turns", input, a, b);
            let (a, b) = (refc::sim::quarter_tick(&c), sim_quarter_tick(&c));
            same(&mut calls, "sim", "sim_quarter_tick", input, a, b);
        }
    }
    for _ in 0..200_000 {
        sim_country(&mut calls, &g.country());
    }
    calls.require(
        "sim",
        &["sim_popularity", "sim_core_opinion", "sim_year"],
        200_000,
        1_000_000,
    );
}

fn step(calls: &mut Calls, annual: i32, acc: i16, tpy: i16) {
    let (mut c, mut rust) = (acc, acc);
    let a = refc::sim::step(annual, &mut c, tpy);
    let b = sim_step(annual, &mut rust, tpy);
    let input = || format!("annual={annual}, acc={acc}, tpy={tpy}");
    calls.tick("sim_step");
    check(compare("sim", "sim_step", input, "return", a, b));
    check(compare("sim", "sim_step", input, "acc", c, rust));
}

#[test]
fn step_and_inline_helpers() {
    let mut calls = Calls::default();
    let mut g = Gen::new(6);
    let small = [i16::MIN, i16::MIN + 1, -12, -4, -1, 1, 4, 12, i16::MAX];
    for annual in [i32::MIN, i32::MIN + 1, -200_000, -1, 0, 1, i32::MAX] {
        for acc in [i16::MIN, -1, 0, 1, i16::MAX] {
            for tpy in small {
                let a = annual.checked_add(i32::from(acc));
                if a.is_some_and(|a| a.checked_div(i32::from(tpy)).is_some()) {
                    step(&mut calls, annual, acc, tpy);
                }
            }
        }
    }
    while calls.total() < 500_000 {
        // Full range, or the size of the yearly amounts of the game.
        let annual = (g.any_u32() as i32) >> g.below(24);
        let (acc, tpy) = (g.any_i16(), g.any_i16());
        let a = annual.checked_add(i32::from(acc));
        if a.is_some_and(|a| a.checked_div(i32::from(tpy)).is_some()) {
            step(&mut calls, annual, acc, tpy);
        }
    }
    for v in i16::MIN..=i16::MAX {
        let (a, b) = (refc::sim::abs16(v), sim_abs16(v));
        same(
            &mut calls,
            "sim_state",
            "sim_abs16",
            || format!("v={v}"),
            a,
            b,
        );
    }
    for _ in 0..200_000 {
        let v = (g.any_u32() as i32) >> g.below(24);
        let (lo, hi) = (g.any_i16(), g.any_i16());
        let input = || format!("v={v}, lo={lo}, hi={hi}");
        let (a, b) = (refc::sim::clamp(v, lo, hi), sim_clamp(v, lo, hi));
        same(&mut calls, "sim_state", "sim_clamp", input, a, b);
    }
    for _ in 0..1_000 {
        let m = LawMask {
            w: [g.any_u32(), g.any_u32()],
        };
        for id in 0..=u8::MAX {
            let input = || format!("mask={:x?}, id={id}", m.w);
            let (a, b) = (refc::sim::law_mask_get(&m, id), law_mask_get(&m, id));
            same(&mut calls, "sim_state", "law_mask_get", input, a, b);
        }
    }
    calls.require(
        "sim_step and helpers",
        &["sim_step", "sim_clamp", "law_mask_get"],
        200_000,
        0,
    );
}

fn plan(calls: &mut Calls, p: &BudgetPlan, electorate: u8) {
    let input = || format!("lvl={:?}", p.lvl);
    macro_rules! one {
        ($name:literal, $reference:ident, $rust:ident) => {
            same(
                calls,
                "budget",
                $name,
                input,
                refc::budget::$reference(p),
                $rust(p),
            )
        };
    }
    one!("sim_plan_deficit", deficit, sim_plan_deficit);
    one!("sim_plan_growth", growth, sim_plan_growth);
    one!("sim_plan_tension", tension, sim_plan_tension);
    for e in [0, 1, 2, 3, 4, electorate] {
        let input = || format!("lvl={:?}, e={e}", p.lvl);
        let (a, b) = (refc::budget::opinion(p, e), sim_plan_opinion(p, e));
        same(calls, "budget", "sim_plan_opinion", input, a, b);
    }
}

fn current_plan(calls: &mut Calls, c: &Country) {
    let input = || format!("budget_lvl={:?}", c.budget_lvl);
    let (a, b) = (refc::budget::current_plan(c), sim_budget_current_plan(c));
    same(calls, "budget", "sim_budget_current_plan", input, a, b);
}

#[test]
fn budget() {
    let mut calls = Calls::default();
    let mut g = Gen::new(7);
    for c in bounds() {
        current_plan(&mut calls, &c);
        plan(&mut calls, &sim_budget_current_plan(&c), u8::MAX);
    }
    // Every plan with levels in -3..=3 (clamping included).
    for k in 0..117_649u32 {
        let mut n = k;
        let mut p = BudgetPlan::default();
        for l in p.lvl.iter_mut() {
            *l = (n % 7) as i8 - 3;
            n /= 7;
        }
        plan(&mut calls, &p, (k % 256) as u8);
    }
    for _ in 0..100_000 {
        let c = g.country();
        current_plan(&mut calls, &c);
        let p = BudgetPlan { lvl: c.budget_lvl };
        plan(&mut calls, &p, g.any_u8());
    }
    calls.require(
        "budget",
        &[
            "sim_budget_current_plan",
            "sim_plan_deficit",
            "sim_plan_opinion",
        ],
        100_000,
        1_000_000,
    );
}

fn institutions_country(calls: &mut Calls, c: &Country, g: u8) {
    let input = || format!("country={c:?}");
    macro_rules! one {
        ($name:literal, $reference:ident, $rust:ident) => {
            same(
                calls,
                "institutions",
                $name,
                input,
                refc::institutions::$reference(c),
                $rust(c),
            )
        };
    }
    one!("sim_bloc_seats", bloc_seats, sim_bloc_seats);
    one!("sim_has_majority", has_majority, sim_has_majority);
    one!("sim_impeach_votes", impeach_votes, sim_impeach_votes);
    for g in [0, 1, 2, 3, 4, g] {
        let input = || format!("g={g}, player_group={}", c.player_group);
        let (a, b) = (refc::institutions::in_bloc(c, g), sim_in_bloc(c, g));
        same(calls, "institutions", "sim_in_bloc", input, a, b);
    }
}

#[test]
fn institutions() {
    let mut calls = Calls::default();
    let mut g = Gen::new(8);
    for c in bounds() {
        institutions_country(&mut calls, &c, u8::MAX);
    }
    let mut c = g.realistic();
    for group in 0..=u8::MAX {
        for player in 0..=u8::MAX {
            c.player_group = player;
            let input = || format!("g={group}, player_group={player}");
            let (a, b) = (
                refc::institutions::in_bloc(&c, group),
                sim_in_bloc(&c, group),
            );
            same(&mut calls, "institutions", "sim_in_bloc", input, a, b);
        }
    }
    for _ in 0..200_000 {
        let c = g.country();
        let group = g.any_u8();
        institutions_country(&mut calls, &c, group);
    }
    calls.require(
        "institutions",
        &["sim_in_bloc", "sim_has_majority", "sim_impeach_votes"],
        200_000,
        1_000_000,
    );
}

fn mask_set(calls: &mut Calls, m: LawMask, id: u8) {
    let (mut c, mut rust) = (m, m);
    refc::sim::law_mask_set(&mut c, id);
    law_mask_set(&mut rust, id);
    let input = || format!("mask={:x?}, id={id}", m.w);
    calls.tick("law_mask_set");
    check(compare(
        "sim_state",
        "law_mask_set",
        input,
        "w",
        c.w,
        rust.w,
    ));
}

fn adopt(calls: &mut Calls, start: &Country, id: u8, gov: u8) {
    let (mut c, mut rust) = (*start, *start);
    refc::sim::law_adopt(&mut c, id, gov);
    sim_law_adopt(&mut rust, id, gov);
    let input = || format!("id={id}, gov={gov}, before={start:?}");
    calls.tick("sim_law_adopt");
    check(compare_country("sim", "sim_law_adopt", &input, &c, &rust));
}

/// Returns the result, common to both sides.
fn change_pm(calls: &mut Calls, start: &Country, pm: u8) -> u8 {
    let (mut c, mut rust) = (*start, *start);
    let a = refc::sim::change_pm(&mut c, pm);
    let b = sim_change_pm(&mut rust, pm);
    let input = || format!("pm={pm}, before={start:?}");
    calls.tick("sim_change_pm");
    check(compare("sim", "sim_change_pm", input, "return", a, b));
    check(compare_country("sim", "sim_change_pm", &input, &c, &rust));
    a
}

/// Feuilles of the group 3 of the plan: `law_mask_set`, `sim_law_sovereign`, `sim_law_adopt`,
/// `sim_mandate_over`, `sim_change_pm`.
#[test]
fn law_and_mandate_leaves() {
    let mut calls = Calls::default();
    // Every outcome of each function, required at the end.
    let mut seen = Calls::default();
    let mut g = Gen::new(9);

    for id in 0..=u8::MAX {
        let (a, b) = (refc::sim::law_sovereign(id), sim_law_sovereign(id));
        seen.tick(if a == 0 { "not sovereign" } else { "sovereign" });
        let input = || format!("id={id}");
        same(&mut calls, "cohab", "sim_law_sovereign", input, a, b);
    }
    for k in 0..1_200u32 {
        let m = match k {
            0 => LawMask { w: [0; 2] },
            1 => LawMask { w: [u32::MAX; 2] },
            _ => LawMask {
                w: [g.any_u32(), g.any_u32()],
            },
        };
        for id in 0..=u8::MAX {
            mask_set(&mut calls, m, id);
        }
    }

    // Every (turns_per_year, turn), then random states.
    let mandate_over = |calls: &mut Calls, seen: &mut Calls, c: &Country| {
        let (a, b) = (refc::sim::mandate_over(c), sim_mandate_over(c));
        seen.tick(if a == 0 {
            "mandate running"
        } else {
            "mandate over"
        });
        let input = || format!("turns_per_year={}, turn={}", c.turns_per_year, c.turn);
        same(calls, "sim", "sim_mandate_over", input, a, b);
    };
    let mut c = g.realistic();
    for tpy in 0..=u8::MAX {
        for turn in 0..=u8::MAX {
            (c.turns_per_year, c.turn) = (tpy, turn);
            mandate_over(&mut calls, &mut seen, &c);
        }
    }
    for c in bounds() {
        mandate_over(&mut calls, &mut seen, &c);
    }
    for _ in 0..200_000 {
        let c = g.country();
        mandate_over(&mut calls, &mut seen, &c);
    }

    let outcome = |seen: &mut Calls, c: &Country, pm: u8, r: u8| {
        seen.tick(match r {
            0 if pm >= PM_COUNT => "pm unknown",
            0 if pm == c.pm => "pm already in office",
            0 => "pm refused by cohabitation",
            _ if pm == PM_RASSEMBLEUR => "pm unifying",
            _ => "pm appointed",
        });
    };
    // Every (current, new) prime minister, with and without cohabitation.
    let base = g.realistic();
    for current in 0..=u8::MAX {
        for pm in 0..=u8::MAX {
            let mut c = base;
            (c.pm, c.cohab) = (current, u8::from((current ^ pm) % 7 == 0));
            let r = change_pm(&mut calls, &c, pm);
            outcome(&mut seen, &c, pm, r);
        }
    }
    // Every relation value around the clamp.
    for relation in 0..=u8::MAX {
        let mut c = base;
        (c.pm, c.cohab, c.relation) = (PM_NONE, 0, [relation; 5]);
        change_pm(&mut calls, &c, PM_RASSEMBLEUR);
    }
    for _ in 0..200_000 {
        let c = g.country();
        let pm = if g.below(2) == 0 {
            g.below(5) as u8
        } else {
            g.any_u8()
        };
        let r = change_pm(&mut calls, &c, pm);
        outcome(&mut seen, &c, pm, r);
    }

    let adopt_domain = |g: &mut Gen, mut c: Country| {
        c.n_pending %= SIM_MAX_PENDING as u8;
        if g.below(8) == 0 {
            c.n_pending = SIM_MAX_PENDING as u8 - 1;
        }
        c
    };
    let mut states: Vec<Country> = bounds().to_vec();
    states.extend((0..300).map(|_| g.country()));
    for s in states {
        let s = adopt_domain(&mut g, s);
        for id in 0..LOI_COUNT {
            for gov in [0, 1, 2, u8::MAX] {
                adopt(&mut calls, &s, id, gov);
            }
        }
    }
    for k in 0..250_000u32 {
        let s = g.country();
        let s = adopt_domain(&mut g, s);
        let id = (k % u32::from(LOI_COUNT)) as u8;
        let gov = if g.below(2) == 0 { 0 } else { g.any_u8() };
        seen.tick(if gov == 0 {
            "president law"
        } else {
            "government law"
        });
        adopt(&mut calls, &s, id, gov);
    }

    seen.require(
        "leaf outcomes",
        &[
            "sovereign",
            "not sovereign",
            "mandate running",
            "mandate over",
            "pm unknown",
            "pm already in office",
            "pm refused by cohabitation",
            "pm unifying",
            "pm appointed",
            "president law",
            "government law",
        ],
        1,
        0,
    );
    calls.require(
        "law and mandate leaves",
        &[
            "law_mask_set",
            "sim_law_adopt",
            "sim_mandate_over",
            "sim_change_pm",
        ],
        200_000,
        1_000_000,
    );
}

fn pillar_progress(calls: &mut Calls, seen: &mut Calls, c: &Country) {
    let (mut exact, mut wrapped, mut narrow) = (0i32, 0i16, false);
    for (p, start) in c.pillars.iter().zip(&c.pillars_start) {
        let d = i32::from(*p) - i32::from(*start);
        narrow |= i16::try_from(d).is_err();
        exact += i32::from(d as i16);
        wrapped = wrapped.wrapping_add(d as i16);
    }
    if narrow {
        seen.tick("difference over 16 bits");
    }
    seen.tick(if exact == i32::from(wrapped) {
        "sum in 16 bits"
    } else {
        "sum over 16 bits"
    });
    let input = || format!("pillars={:?}, start={:?}", c.pillars, c.pillars_start);
    let (a, b) = (refc::sim::pillar_progress(c), sim_pillar_progress(c));
    same(calls, "sim", "sim_pillar_progress", input, a, b);
}

fn theme_bonus(calls: &mut Calls, seen: &mut Calls, c: &Country, theme: u8, e: u8) {
    let input = || format!("theme={theme}, e={e}, country={c:?}");
    let (a, b) = (
        refc::sim::theme_bonus(c, theme, e),
        sim_theme_bonus(c, theme, e),
    );
    seen.tick(match theme {
        THEME_EMPLOI => "emploi",
        THEME_SECURITE => "securite",
        THEME_POUVOIR_ACHAT => "pouvoir d'achat",
        THEME_ECOLOGIE => "ecologie",
        THEME_SANTE_RETRAITES => "sante et retraites",
        THEME_NONE => "no theme",
        _ => "unknown theme",
    });
    same(calls, "sim", "sim_theme_bonus", input, a, b);
}

fn gauge_add(calls: &mut Calls, seen: &mut Calls, gauge: u8, d: i16) {
    let (mut c, mut rust) = (gauge, gauge);
    refc::sim::gauge_add(&mut c, d);
    sim_gauge_add(&mut rust, d);
    seen.tick(match c {
        0 => "floor",
        100 => "cap",
        _ => "inside",
    });
    calls.tick("sim_gauge_add");
    let input = || format!("gauge={gauge}, d={d}");
    check(compare(
        "sim_state",
        "sim_gauge_add",
        input,
        "gauge",
        c,
        rust,
    ));
}

/// Leaves of `sim` used by the election: `sim_quarter`, `sim_pillar_progress`, `sim_theme_bonus`, and
/// `sim_gauge_add`.
#[test]
fn quarter_pillars_themes_and_gauges() {
    let mut calls = Calls::default();
    let mut seen = Calls::default();
    let mut g = Gen::new(10);

    let quarter = |calls: &mut Calls, c: &Country| {
        let input = || format!("turns_per_year={}, turn={}", c.turns_per_year, c.turn);
        let (a, b) = (refc::sim::quarter(c), sim_quarter(c));
        same(calls, "sim", "sim_quarter", input, a, b);
    };
    let mut c = g.realistic();
    for tpy in 1..=u8::MAX {
        for turn in 0..=u8::MAX {
            (c.turns_per_year, c.turn) = (tpy, turn);
            quarter(&mut calls, &c);
        }
    }

    for c in bounds() {
        quarter(&mut calls, &c);
        pillar_progress(&mut calls, &mut seen, &c);
        for theme in 0..=u8::MAX {
            for e in 0..=u8::MAX {
                theme_bonus(&mut calls, &mut seen, &c, theme, e);
            }
        }
    }
    for k in 0..200_000u32 {
        let mut c = g.country();
        pillar_progress(&mut calls, &mut seen, &c);
        // Every theme with every electorate, then any ids.
        let (theme, e) = ((k % 6) as u8, (k / 6 % 6) as u8);
        theme_bonus(&mut calls, &mut seen, &c, theme, e);
        let (theme, e) = (g.any_u8(), g.any_u8());
        theme_bonus(&mut calls, &mut seen, &c, theme, e);
        // Large differences of the same sign.
        for (p, start) in c.pillars.iter_mut().zip(c.pillars_start.iter_mut()) {
            *p = g.range(5_000, i32::from(i16::MAX)) as i16;
            *start = g.range(i32::from(i16::MIN), 0) as i16;
        }
        pillar_progress(&mut calls, &mut seen, &c);
    }

    let edges = [i16::MIN, i16::MIN + 1, i16::MAX - 1, i16::MAX];
    for gauge in 0..=u8::MAX {
        for d in (-300..=300).chain(edges) {
            gauge_add(&mut calls, &mut seen, gauge, d);
        }
    }
    for _ in 0..200_000 {
        gauge_add(&mut calls, &mut seen, g.any_u8(), g.any_i16());
    }

    calls.require(
        "sim election leaves",
        &["sim_pillar_progress", "sim_theme_bonus", "sim_gauge_add"],
        200_000,
        1_000_000,
    );
    calls.require("sim election leaves", &["sim_quarter"], 255 * 256, 0);
    seen.require(
        "outcomes",
        &[
            "difference over 16 bits",
            "sum in 16 bits",
            "sum over 16 bits",
            "emploi",
            "securite",
            "pouvoir d'achat",
            "ecologie",
            "sante et retraites",
            "no theme",
            "unknown theme",
            "floor",
            "cap",
            "inside",
        ],
        1_000,
        0,
    );
}
