//! Translation of `src/sim/cohab.c` / `cohab.h` (reference tag v4.1), in progress: only the
//! constant and the leaf function needed by the translated modules. Not exported: cohab.c still
//! defines the C symbols.

use crate::laws::LAW_DEFS;

/// Opinion target under which a cohabitation absorbs a third of the gap (cohab.h).
pub const COHAB_OPINION_REF: i32 = 420;

/// 1 for a sovereignty law, reserved to the president during a cohabitation (cohab.c:9-12).
#[inline(always)]
pub fn sim_law_sovereign(law_id: u8) -> u8 {
    LAW_DEFS
        .get(law_id as usize)
        .is_some_and(|l| l.sovereign != 0) as u8
}
