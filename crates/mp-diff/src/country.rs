//! Comparison of a whole `Country`, field by field, naming the first field (and element) that differs.

use std::fmt::Debug;

use mp_core::sim_state::Country;

use crate::{Mismatch, compare};

/// `Ok` if every field of `c` (state left by the reference) equals the one of `rust`.
pub fn compare_country(
    module: &'static str,
    function: &'static str,
    input: &dyn Fn() -> String,
    c: &Country,
    rust: &Country,
) -> Result<(), Box<Mismatch>> {
    if c == rust {
        return Ok(());
    }
    // No `..`: a field added to `Country` must be listed here.
    macro_rules! fields {
        (scalars: $($s:ident),*; arrays: $($a:ident),*;) => {{
            let Country { $($s,)* $($a,)* } = *c;
            $(compare(module, function, input, stringify!($s), $s, rust.$s)?;)*
            $(elements(module, function, input, stringify!($a), &$a, &rust.$a)?;)*
        }};
    }
    fields! {
        scalars: growth, unemployment, debt, unemployment_start, debt_start, debt_acc, grace, acc_growth,
            acc_unemp, acc_tension, cp, turn, turns_per_year, orientation, player_group, laws_adopted,
            events_done, last_event, n_pending, pm, difficulty, mandate, theme, budget, budget_done,
            art49_year, tv_turn, tv_fatigue, dissolve_turn, impeach, impeach_def, impeach_cool, status,
            censures, score_first, events_done_hi, cohab, cohab_group, pm_prev, referendum_done,
            reshuffle_year, grace_pm, gov_laws, cohabitations, bud_amend_line, bud_amend_from,
            cohab_def_adj, rng;
        arrays: opinion, pillars, pillars_start, acc_opinion, gauges, relation, relation_base, seats,
            pending, senate, region_gap, budget_lvl;
    }
    unreachable!("Country differs but no listed field does");
}

fn elements<T: PartialEq + Debug + Copy>(
    module: &'static str,
    function: &'static str,
    input: &dyn Fn() -> String,
    name: &str,
    c: &[T],
    rust: &[T],
) -> Result<(), Box<Mismatch>> {
    for (i, (&a, &b)) in c.iter().zip(rust).enumerate() {
        if a != b {
            return compare(module, function, input, &format!("{name}[{i}]"), a, b);
        }
    }
    Ok(())
}
