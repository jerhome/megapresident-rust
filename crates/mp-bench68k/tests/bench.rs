//! The bench itself, on the PC: green on the reference, red and precise on a wrong function.

use mp_bench68k::{
    ALL_MODULES, Bench, Func, GREEN, MAGIC, NAMES, RANDOM_CASES, RED, Report, State, run,
};

#[test]
fn every_module_is_green_with_enough_cases() {
    let mut r = Report::new();
    run(&mut r, ALL_MODULES);
    let name = NAMES[r.func as usize];
    assert_eq!(
        (r.magic, r.verdict),
        (MAGIC, GREEN),
        "first difference in {name:?}: {r:?}"
    );
    for (n, name) in r.calls.iter().zip(NAMES) {
        let want = if name.1 == "region_profiles" {
            13
        } else {
            RANDOM_CASES
        };
        assert!(*n >= want, "{name:?}: {n} cases");
    }
}

#[test]
fn a_wrong_state_is_reported_byte_by_byte() {
    let mut r = Report::new();
    let mut b = Bench::new(&mut r);
    let mut before = State::ZERO;
    before.country().cp = 7;
    let same = b.case(Func::ApplyEffect, [17, 0, 0], &before, |_| 0, |_| 0);
    assert!(same.is_ok());
    let wrong = b.case(
        Func::ApplyEffect,
        [17, 2, 0],
        &before,
        |s| {
            s.country().cp = 9;
            0
        },
        |s| {
            s.country().cp = 15;
            0
        },
    );
    assert!(wrong.is_err());
    b.finish(wrong);
    assert_eq!(
        (r.verdict, r.func, r.case),
        (RED, Func::ApplyEffect as u16, 1)
    );
    assert_eq!((r.args, r.n_diffs), ([17, 2, 0], 1));
    let d = r.diffs[0];
    assert_eq!(
        d.offset as usize,
        std::mem::offset_of!(mp_core::sim_state::Country, cp)
    );
    assert_eq!((d.before, d.c, d.rust), (7, 9, 15));
}

#[test]
fn a_wrong_return_value_is_red() {
    let mut r = Report::new();
    let mut b = Bench::new(&mut r);
    let wrong = b.case(Func::EffectScale, [1, 0, 0], &State::ZERO, |_| 10, |_| 5);
    b.finish(wrong);
    assert_eq!((r.verdict, r.ret_c, r.ret_rust, r.n_diffs), (RED, 10, 5, 0));
}

#[test]
fn the_mask_selects_the_modules() {
    let mut r = Report::new();
    run(&mut r, 0b010);
    assert_eq!(r.verdict, GREEN);
    for (n, name) in r.calls.iter().zip(NAMES) {
        assert_eq!(*n > 0, name.0 == "effects", "{name:?}");
    }
}
