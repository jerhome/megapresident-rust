//! Constants and macros of the SGDK headers. The driver has GCC compare every constant with the macro of that name.

pub const TILE_USER_INDEX: u16 = 16;
pub const PAL0: u16 = 0;
pub const PAL1: u16 = 1;
pub const PAL2: u16 = 2;
pub const PAL3: u16 = 3;
pub const JOY_1: u16 = 0;
pub const SOUND_PCM_CH2_MSK: u16 = 2;
pub const VDP_CTRL_PORT: u32 = 0xC0_0004;
pub const VDP_PALMODE_FLAG: u16 = 1;
pub const TILE_ATTR_PRIORITY_SFT: u16 = 15;
pub const TILE_ATTR_PALETTE_SFT: u16 = 13;
pub const TILE_ATTR_VFLIP_SFT: u16 = 12;
pub const TILE_ATTR_HFLIP_SFT: u16 = 11;

/// `TILE_ATTR_FULL`, same argument order.
pub const fn tile_attr_full(pal: u16, prio: bool, flip_v: bool, flip_h: bool, index: u16) -> u16 {
    ((flip_h as u16) << TILE_ATTR_HFLIP_SFT)
        + ((flip_v as u16) << TILE_ATTR_VFLIP_SFT)
        + (pal << TILE_ATTR_PALETTE_SFT)
        + ((prio as u16) << TILE_ATTR_PRIORITY_SFT)
        + index
}
