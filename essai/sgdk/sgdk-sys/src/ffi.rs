//! Raw declarations. The driver (`pilote/src/control.rs`) parses this file and has GCC compare every item with the
//! headers of the pinned SGDK: it refuses any kind of item it does not know, so nothing here goes unchecked.
//!
//! - `bool` is `u8` in SGDK: declared `u8`, because Rust requires 0 or 1 of a `bool` it receives.
//! - No return type is a pointer (LLVM reads it in `a0`, GCC gives it in `d0`, ADR 0003).

#[repr(C)]
pub struct TileSet {
    pub(crate) compression: u16,
    pub(crate) numTile: u16,
    pub(crate) tiles: *const u32,
}

#[repr(C)]
pub struct TileMap {
    pub(crate) compression: u16,
    pub(crate) w: u16,
    pub(crate) h: u16,
    pub(crate) tilemap: *const u16,
}

#[repr(C)]
pub struct Palette {
    pub(crate) length: u16,
    pub(crate) data: *const u16,
}

#[repr(C)]
pub struct Image {
    pub(crate) palette: &'static Palette,
    pub(crate) tileset: &'static TileSet,
    pub(crate) tilemap: &'static TileMap,
}

#[repr(u32)]
#[derive(Clone, Copy)]
pub enum VDPPlane {
    BG_A = 0,
    BG_B = 1,
}

#[repr(u32)]
#[derive(Clone, Copy)]
pub enum TransferMethod {
    CPU = 0,
    DMA = 1,
    DMA_QUEUE = 2,
}

/// Signed: `SOUND_PCM_CH_AUTO` is -1.
#[repr(i32)]
#[derive(Clone, Copy)]
pub enum SoundPCMChannel {
    SOUND_PCM_CH2 = 1,
}

unsafe extern "C" {
    pub static palette_black: *const u16;
    pub static mut userTileMaxIndex: u16;

    pub fn VDP_loadTileSet(tileset: *const TileSet, index: u16, tm: TransferMethod) -> u16;
    pub fn VDP_setTileMapEx(
        plane: VDPPlane,
        tilemap: *const TileMap,
        basetile: u16,
        xp: u16,
        yp: u16,
        x: u16,
        y: u16,
        w: u16,
        h: u16,
        tm: TransferMethod,
    ) -> u8;
    pub fn VDP_fillTileMapRect(plane: VDPPlane, tile: u16, x: u16, y: u16, w: u16, h: u16);
    pub fn VDP_fillTileMapRectInc(plane: VDPPlane, basetile: u16, x: u16, y: u16, w: u16, h: u16);
    pub fn VDP_setTileMapXY(plane: VDPPlane, tile: u16, x: u16, y: u16);
    pub fn VDP_setTileMapDataRow(
        plane: VDPPlane,
        data: *const u16,
        row: u16,
        x: u16,
        w: u16,
        tm: TransferMethod,
    );

    pub fn PAL_setPalette(numPal: u16, pal: *const u16, tm: TransferMethod);
    pub fn PAL_fade(
        fromCol: u16,
        toCol: u16,
        palSrc: *const u16,
        palDst: *const u16,
        numFrame: u16,
        asynchronous: u8,
    );
    pub fn PAL_isDoingFade() -> u8;

    pub fn JOY_readJoypad(joy: u16) -> u16;
    pub fn getTick() -> u32;
    pub fn SYS_doVBlankProcess() -> u8;

    pub fn SRAM_enable();
    pub fn SRAM_disable();
    pub fn SRAM_writeByte(offset: u32, val: u8);
    pub fn SRAM_readByte(offset: u32) -> u8;

    pub fn XGM2_playPCMEx(
        sample: *const u8,
        len: u32,
        channel: SoundPCMChannel,
        priority: u8,
        halfRate: u8,
        looping: u8,
    ) -> u8;
    pub fn XGM2_isPlayingPCM(channel_mask: u16) -> u8;
}
