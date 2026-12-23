//! Values returned by SGDK, noted one by one (`names.rs` gives their order).
#![forbid(unsafe_code)]

use crate::{N, callback_result, dirty_bool, dirty_u16, marker};
use core::cell::Cell;
use sgdk_sys::SoundPCMChannel::SOUND_PCM_CH2;
use sgdk_sys::res::*;
use sgdk_sys::*;

const FADE_FRAMES: u16 = 10;

fn sum(colors: &[u16]) -> u32 {
    colors.iter().map(|c| *c as u32).sum()
}

pub fn note(out: &[Cell<u32>; N]) {
    let mut cells = out.iter();
    let mut note = |value: u32| {
        if let Some(cell) = cells.next() {
            cell.set(value);
        }
    };

    note(crate::draw::draw() as u32);
    vblank_process();
    note(user_tile_max_index() as u32);
    note(sum(black()));
    note(art_title.tilemap().width() as u32);
    note(art_title.tilemap().height() as u32);
    note(ts_ui_font.len() as u32);
    note(sum(pal_ui_text.colors()));
    note(sfx_ok.len() as u32);

    fade(black(), pal_ui_text.colors(), FADE_FRAMES);
    note(is_fading() as u32);
    let mut frames = 0;
    while is_fading() && frames < 100 {
        vblank_process();
        frames += 1;
    }
    note(frames);
    note(is_fading() as u32);

    marker();
    note(read_joypad(JOY_1) as u32);

    let start = tick();
    vblank_process();
    vblank_process();
    note(tick() - start);
    note(is_pal_system() as u32);

    sram_write(0x1234, 0xA5);
    sram_write(0x1235, 0x5A);
    note(sram_read(0x1234) as u32);
    note(sram_read(0x1235) as u32);

    note(play_pcm(&sfx_ok, SOUND_PCM_CH2, 10) as u32);
    vblank_process();
    vblank_process();
    note(playing_pcm(SOUND_PCM_CH2_MSK) as u32);
    note(play_pcm(&sfx_ok, SOUND_PCM_CH2, 3) as u32);

    note(crate::c_pointer_target(2) as u32);
    note(dirty_bool(0) as u32);
    note(dirty_bool(1) as u32);
    note(dirty_u16(0x1234) as u32);
    note(callback_result(1000) as u32);
    note(vblank_process() as u32);
    note(art_title.palette().colors().len() as u32);
}
