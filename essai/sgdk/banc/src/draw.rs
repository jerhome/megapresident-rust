//! What the timed calls draw. Line for line the same as `rom/src/c_side.c`.
#![forbid(unsafe_code)]

use core::cell::Cell;
use sgdk_sys::TransferMethod::{CPU, DMA};
use sgdk_sys::VDPPlane::{BG_A, BG_B};
use sgdk_sys::res::*;
use sgdk_sys::*;

const ROWS: usize = 4;
const COLS: usize = 38;
const TEXT: &[u8] = b"ESSAI DES APPELS SGDK";

/// Rows waiting for the vertical blank.
static ROW_DATA: Shared<[[Cell<u16>; COLS]; ROWS]> =
    Shared::new([const { [const { Cell::new(0) }; COLS] }; ROWS]);

pub fn draw() -> u16 {
    let mut done = 0;
    let mut next = TILE_USER_INDEX;
    let mut load = |tileset: &'static TileSet| {
        let first = next;
        // Same room test as `ui_art.c`.
        if first as u32 + tileset.len() as u32 <= user_tile_max_index() as u32 + 1 {
            done = done << 1 | load_tile_set(tileset, first, DMA) as u16;
            next += tileset.len();
        }
        first
    };
    let font = load(&ts_ui_font);
    let frame = load(&ts_ui_frame);
    let gauge = load(&ts_ui_gauge);
    load(&ts_ui_icons);
    let title = load(art_title.tileset());

    set_palette(PAL0, &pal_ui_text, DMA);
    set_palette(PAL1, &pal_ui_highlight, DMA);
    set_palette(PAL2, art_title.palette(), DMA);
    set_palette(PAL3, &pal_ui_alert, DMA);

    let map = art_title.tilemap();
    let shown = set_tile_map(
        BG_B,
        map,
        tile_attr_full(PAL2, false, false, false, title),
        (3, 9),
        (2, 1),
        (map.width() - 6, map.height() - 3),
        CPU,
    );
    done = done << 1 | shown as u16;

    let fill = tile_attr_full(PAL1, false, true, true, frame + 1);
    fill_rect(BG_A, fill, 2, 1, 36, 5);
    let bars = tile_attr_full(PAL3, true, false, false, gauge);
    fill_rect_inc(BG_B, bars, 4, 7, 9, 1);
    for (x, &c) in (9..).zip(TEXT) {
        let glyph = font + (c - 32) as u16;
        set_tile(BG_A, tile_attr_full(PAL0, true, false, false, glyph), x, 3);
    }

    let mut n = 0;
    for (r, row) in (0..).zip(ROW_DATA.get()) {
        for cell in row {
            let glyph = font + 1 + (n & 63);
            cell.set(tile_attr_full(r & 1, false, false, false, glyph));
            n += 1;
        }
        queue_row(BG_A, row, 23 + r, 1);
    }
    done
}

/// Nothing but calls: one per tile of the screen.
pub fn cells() {
    for y in 0..28 {
        for x in 0..40 {
            set_tile(BG_A, TILE_USER_INDEX + ((x + y) & 63), x, y);
        }
    }
}
