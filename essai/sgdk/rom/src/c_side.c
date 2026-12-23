// C side of the call bench, written as src/ui writes it. Rust side: banc/src/draw.rs and values.rs.
#include "banc.h"
#if !BANC_RUST
#include "gfx_ui.h"
#include "gfx_art.h"
#include "snd_audio.h"

#define ROWS 4
#define COLS 38
#define FADE_FRAMES 10

static u16 row_data[ROWS][COLS];

static u16 done, next;

static u16 load(const TileSet *ts)
{
    u16 first = next;

    if ((u32)first + ts->numTile <= (u32)TILE_USER_MAX_INDEX + 1) {
        done = (u16)(done << 1 | (VDP_loadTileSet(ts, first, DMA) != 0));
        next += ts->numTile;
    }
    return first;
}

u16 bench_draw(void)
{
    static const char text[] = "ESSAI DES APPELS SGDK";
    const TileMap *map = art_title.tilemap;
    u16 font, frame, gauge, title, i, r, c, n = 0;

    done = 0;
    next = TILE_USER_INDEX;
    font = load(&ts_ui_font);
    frame = load(&ts_ui_frame);
    gauge = load(&ts_ui_gauge);
    load(&ts_ui_icons);
    title = load(art_title.tileset);

    PAL_setPalette(PAL0, pal_ui_text.data, DMA);
    PAL_setPalette(PAL1, pal_ui_highlight.data, DMA);
    PAL_setPalette(PAL2, art_title.palette->data, DMA);
    PAL_setPalette(PAL3, pal_ui_alert.data, DMA);

    done = (u16)(done << 1 | (VDP_setTileMapEx(BG_B, map, TILE_ATTR_FULL(PAL2, FALSE, FALSE, FALSE, title),
                                               3, 9, 2, 1, map->w - 6, map->h - 3, CPU) != 0));

    VDP_fillTileMapRect(BG_A, TILE_ATTR_FULL(PAL1, FALSE, TRUE, TRUE, frame + 1), 2, 1, 36, 5);
    VDP_fillTileMapRectInc(BG_B, TILE_ATTR_FULL(PAL3, TRUE, FALSE, FALSE, gauge), 4, 7, 9, 1);
    for (i = 0; text[i]; i++)
        VDP_setTileMapXY(BG_A, TILE_ATTR_FULL(PAL0, TRUE, FALSE, FALSE, font + (text[i] - 32)), 9 + i, 3);

    for (r = 0; r < ROWS; r++) {
        for (c = 0; c < COLS; c++, n++)
            row_data[r][c] = TILE_ATTR_FULL(r & 1, FALSE, FALSE, FALSE, font + 1 + (n & 63));
        VDP_setTileMapDataRow(BG_A, row_data[r], 23 + r, 1, COLS, DMA_QUEUE);
    }
    return done;
}

void bench_cells(void)
{
    u16 x, y;

    for (y = 0; y < 28; y++)
        for (x = 0; x < 40; x++)
            VDP_setTileMapXY(BG_A, TILE_USER_INDEX + ((x + y) & 63), x, y);
}

static u32 sum(const u16 *colors, u16 n)
{
    u32 total = 0;

    while (n--)
        total += *colors++;
    return total;
}

static u16 on_call(u16 a, s8 b, u32 c) { return (u16)((u16)(a * 3 + b) ^ (u16)(c >> 16)); }

static void sram_write(u32 offset, u8 value)
{
    SRAM_enable();
    SRAM_writeByte(offset, value);
    SRAM_disable();
}

static u8 sram_read(u32 offset)
{
    u8 value;

    SRAM_enable();
    value = SRAM_readByte(offset);
    SRAM_disable();
    return value;
}

void bench_values(u32 *out)
{
    u32 start, frames = 0;

    *out++ = bench_draw();
    SYS_doVBlankProcess();
    *out++ = TILE_USER_MAX_INDEX;
    *out++ = sum(palette_black, 64);
    *out++ = art_title.tilemap->w;
    *out++ = art_title.tilemap->h;
    *out++ = ts_ui_font.numTile;
    *out++ = sum(pal_ui_text.data, pal_ui_text.length);
    *out++ = sizeof(sfx_ok);

    PAL_fade(0, pal_ui_text.length - 1, palette_black, pal_ui_text.data, FADE_FRAMES, TRUE);
    *out++ = PAL_isDoingFade();
    while (PAL_isDoingFade() && frames < 100) {
        SYS_doVBlankProcess();
        frames++;
    }
    *out++ = frames;
    *out++ = PAL_isDoingFade();

    banc_marker();
    *out++ = JOY_readJoypad(JOY_1);

    start = getTick();
    SYS_doVBlankProcess();
    SYS_doVBlankProcess();
    *out++ = getTick() - start;
    *out++ = IS_PAL_SYSTEM != 0;

    sram_write(0x1234, 0xA5);
    sram_write(0x1235, 0x5A);
    *out++ = sram_read(0x1234);
    *out++ = sram_read(0x1235);

    *out++ = XGM2_playPCMEx(sfx_ok, sizeof(sfx_ok), SOUND_PCM_CH2, 10, FALSE, FALSE);
    SYS_doVBlankProcess();
    SYS_doVBlankProcess();
    *out++ = XGM2_isPlayingPCM(SOUND_PCM_CH2_MSK);
    *out++ = XGM2_playPCMEx(sfx_ok, sizeof(sfx_ok), SOUND_PCM_CH2, 3, FALSE, FALSE);

    *out++ = *bench_c_pointer(2);
    *out++ = bench_dirty_bool(0) != 0;
    *out++ = bench_dirty_bool(1) != 0;
    *out++ = bench_dirty_u16(0x1234);
    *out++ = bench_c_callback(on_call, 1000);
    *out++ = SYS_doVBlankProcess() != 0;
    *out++ = art_title.palette->length;
}

const u16 *bench_pointer(u16 i)
{
    static const u16 rows[5] = { 0x4001, 0x4002, 0x4003, 0x4004, 0x4005 };

    return &rows[i % 5];
}
#endif
