//! The bench itself, on the PC: green on the reference, red and precise on a wrong function.
#![allow(unsafe_code)]

use mp_bench68k::{
    ALL_MODULES, Bench, Func, GREEN, MAGIC, MODULES, NAMES, OUT_FLAG, RED, Report, State,
    min_cases, run,
};
use mp_core::parliament::VoteResult;
use std::mem::offset_of;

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
        assert!(*n >= min_cases(name.1), "{name:?}: {n} cases");
    }
}

#[test]
fn a_wrong_state_is_reported_byte_by_byte() {
    const APPLY: Func = Func::named("sim_apply_effect");
    let mut r = Report::new();
    let mut b = Bench::new(&mut r);
    let mut before = State::ZERO;
    before.country().cp = 7;
    let same = b.case(APPLY, [17, 0, 0], &before, |_| 0, |_| 0);
    assert!(same.is_ok());
    let wrong = b.case(
        APPLY,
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
    assert_eq!((r.verdict, r.func, r.case), (RED, APPLY.0, 1));
    assert_eq!((r.args, r.n_diffs), ([17, 2, 0], 1));
    let d = r.diffs[0];
    assert_eq!(
        d.offset as usize,
        offset_of!(mp_core::sim_state::Country, cp)
    );
    assert_eq!((d.before, d.c, d.rust), (7, 9, 15));
}

#[test]
fn a_wrong_return_value_is_red() {
    let mut r = Report::new();
    let mut b = Bench::new(&mut r);
    let wrong = b.case(
        Func::named("sim_effect_scale"),
        [1, 0, 0],
        &State::ZERO,
        |_| 10,
        |_| 5,
    );
    b.finish(wrong);
    assert_eq!((r.verdict, r.ret_c, r.ret_rust, r.n_diffs), (RED, 10, 5, 0));
}

#[test]
fn the_mask_selects_the_modules() {
    let mut r = Report::new();
    let effects = MODULES.iter().position(|m| *m == "effects").unwrap();
    run(&mut r, 1 << effects);
    assert_eq!(r.verdict, GREEN);
    for (n, name) in r.calls.iter().zip(NAMES) {
        assert_eq!(*n > 0, name.0 == "effects", "{name:?}");
    }
}

/// A function filling a structure by pointer (`parl_vote`): the output area is compared byte by byte, too.
#[test]
fn a_wrong_output_is_reported_apart_from_the_country() {
    let mut r = Report::new();
    let mut b = Bench::new(&mut r);
    let vote = |votes: u16| {
        move |s: &mut State| {
            let (_, out) = s.country_and_out::<VoteResult>();
            // SAFETY: the output area holds a `VoteResult`, aligned and exclusively borrowed.
            unsafe { (&raw mut (*out).votes_pour).write(votes) };
            0
        }
    };
    let func = Func::named("sim_apply_effect");
    assert!(b.case(func, [0; 3], &State::ZERO, vote(3), vote(3)).is_ok());
    let wrong = b.case(func, [0; 3], &State::ZERO, vote(3), vote(4));
    b.finish(wrong);
    assert_eq!((r.verdict, r.n_diffs), (RED, 1));
    let d = r.diffs[0];
    // The low byte of the `u16`, whatever the byte order of the machine.
    let low = offset_of!(VoteResult, votes_pour) + usize::from(cfg!(target_endian = "big"));
    assert_eq!(d.offset, OUT_FLAG | low as u16);
    assert_eq!((d.before, d.c, d.rust), (0, 3, 4));
}
