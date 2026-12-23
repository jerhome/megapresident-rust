// SGDK call bench (trial, step A): runs the bench of the linked side (C or Rust), then stays on its last image.
// The driver (essai/sgdk/pilote) reads banc_report and the video memory through the emulator.
#include "banc.h"

#define BANC_MAGIC 0x53474441
#define BANC_CALLS 100
#define BANC_CELLS 10
#define BANC_NO_PAGE 0xFFFF

typedef struct {
    u32 magic;      // written last
    u32 draw;       // subticks (1/76800 s) of BANC_CALLS bench_draw
    u32 cells;      // subticks of BANC_CELLS bench_cells
    u32 values[BENCH_VALUES];
} BancReport;

#define SHARED __attribute__((used, externally_visible))

SHARED volatile BancReport banc_report;
SHARED volatile u16 banc_page = BANC_NO_PAGE;   // written by the driver
SHARED volatile u16 banc_buffer[512];

static const u16 table[5] = { 0x3001, 0x3002, 0x3003, 0x3004, 0x3005 };

__attribute__((noinline)) const u16 *bench_c_pointer(u16 i) { return &table[i]; }

__attribute__((noinline)) u16 bench_c_callback(u16 (*callback)(u16, s8, u32), u16 n)
{
    return callback(n, -7, 0x12345678);
}

SHARED __attribute__((noinline)) void banc_marker(void) { __asm__ volatile("" ::: "memory"); }
SHARED __attribute__((noinline)) void banc_idle(void) { __asm__ volatile("" ::: "memory"); }

// 0-63: video memory, 1 KB each; 64: colours; 65: registers.
static void read_page(u16 page)
{
    u16 i;

    if (page == 65) {
        for (i = 0; i < 19; i++)
            banc_buffer[i] = VDP_getReg(i);
        return;
    }
    VDP_setAutoInc(2);
    if (page == 64)
        *(vu32 *)VDP_CTRL_PORT = VDP_READ_CRAM_ADDR(0);
    else
        *(vu32 *)VDP_CTRL_PORT = VDP_READ_VRAM_ADDR((u32)page << 10);
    for (i = 0; i < (page == 64 ? 64 : 512); i++)
        banc_buffer[i] = *(vu16 *)VDP_DATA_PORT;
}

int main(bool hard)
{
    u32 start, total, values[BENCH_VALUES];
    u16 i;

    (void)hard;
    // Each call starts right after a vertical blank, which empties the DMA queue filled by the previous one.
    total = 0;
    for (i = 0; i < BANC_CALLS; i++) {
        SYS_doVBlankProcess();
        start = getSubTick();
        bench_draw();
        total += getSubTick() - start;
    }
    banc_report.draw = total;
    total = 0;
    for (i = 0; i < BANC_CELLS; i++) {
        SYS_doVBlankProcess();
        start = getSubTick();
        bench_cells();
        total += getSubTick() - start;
    }
    banc_report.cells = total;
    VDP_clearPlane(BG_A, TRUE);

    bench_values(values);
    values[BENCH_VALUES - 1] = *bench_pointer(3);
    for (i = 0; i < BENCH_VALUES; i++)
        banc_report.values[i] = values[i];
    SYS_doVBlankProcess();
    banc_report.magic = BANC_MAGIC;

    while (TRUE) {
        SYS_doVBlankProcess();
        if (banc_page != BANC_NO_PAGE)
            read_page(banc_page);
        banc_idle();
    }
    return 0;
}
