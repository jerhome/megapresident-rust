//! Translation of `src/sim/parliament.c` / `parliament.h` (reference tag v4.1), in progress:
//! only the shared type.

use crate::sim_state::GRP_COUNT;

/// Result of a vote (`VoteResult`, parliament.h), 22 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoteResult {
    /// 1 if the group votes for.
    pub pour: [u8; GRP_COUNT as usize],
    /// Relation + affinity.
    pub score: [i16; GRP_COUNT as usize],
    pub votes_pour: u16,
    pub votes_contre: u16,
    pub adopted: u8,
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{offset_of, size_of};

    // Values printed by the C reference; no field is wider than 16 bits, so the layout is the
    // same on the PC and on the 68000.
    #[test]
    fn vote_result_layout_matches_c() {
        assert_eq!(size_of::<VoteResult>(), 22);
        assert_eq!(offset_of!(VoteResult, score), 6);
        assert_eq!(offset_of!(VoteResult, votes_pour), 16);
        assert_eq!(offset_of!(VoteResult, votes_contre), 18);
        assert_eq!(offset_of!(VoteResult, adopted), 20);
    }
}
