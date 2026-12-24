// SGDK ROM of the reference game (ADR 0004): plays the games of partie_specs, then shows a STATIC final screen
// (global checksum per game and number of turns). The backdrop turns green only when everything is done, so a
// capture can tell "finished" from "still computing". Only this file uses SGDK; partie.c is the PC one.
#include <genesis.h>
#include "partie.h"

#ifdef PARTIE_CLOCK
// Timing ROM (make vitesse, read by cargo xtask vitesse): duration of each turn in video lines, NTSC only.
// In C because it is part of the driver of the reference game, which must be the same in both ROMs.
#define SAMPLES_MAX 1600
typedef struct { u8 game, turn; u16 whole, end_turn; } Sample;
_Static_assert(sizeof(Sample) == 6, "layout read by cargo xtask vitesse");
__attribute__((used)) Sample partie_samples[SAMPLES_MAX];
__attribute__((used)) vu16 partie_sample_count;
__attribute__((used)) vu32 partie_total_lines;

// Lines since the start: SGDK counts the vertical blanks (line 0xE0), the VDP gives the line, whose sequence is
// E0-EA, E5-FF, 00-DF. E5-EA come twice, 6 lines apart: the middle is taken (error of 3 lines at most).
static u32 lines(void)
{
    u32 frame;
    u16 v;
    do {
        frame = vtimer;
        v = GET_VCOUNTER;
    } while (v == 0xE0 || frame != vtimer);   // line E0: the interrupt may not have been served yet
    if (v < 0xE0) v += 38;
    else if (v > 0xEA) v -= 0xDA;
    else if (v < 0xE5) v -= 0xE0;
    else v -= 0xDD;
    return frame * 262 + v;
}

__attribute__((noinline)) void partie_clock(u16 game, u8 mark)
{
    static u32 start, end_turn;
    static u16 turn, last_game = 0xFFFF;
    u32 now;
    __asm__ volatile ("" ::: "memory");   // the work before the mark is done before the clock is read
    now = lines();
    if (mark == CLOCK_START) { start = now; end_turn = 0; }
    else if (mark == CLOCK_END_TURN) end_turn = now;
    else if (mark == CLOCK_TURN_ENDED) end_turn = now - end_turn;
    else {
        Sample *s = &partie_samples[partie_sample_count];
        if (game != last_game) { last_game = game; turn = 0; }
        if (partie_sample_count >= SAMPLES_MAX) SYS_die("SAMPLES_MAX");
        s->game = (u8)game;
        s->turn = (u8)turn++;
        s->whole = (u16)(now - start);
        s->end_turn = (u16)end_turn;
        partie_sample_count++;
    }
    __asm__ volatile ("" ::: "memory");
}
#endif

int main(bool hard)
{
    char buf[48];
    u16 i;
    u32 total = 2166136261u;
    u32 turns = 0;

#ifdef PARTIE_CLOCK
    u32 start = lines();
#endif

    (void)hard;
    VDP_drawText("PARTIE DE REFERENCE (ADR 0004)", 1, 0);
    for (i = 0; i < partie_count; i++) {
        PartieResult r;
        partie_play(i, &r, 0);
        total = partie_fold(total, r.checksum);
        turns += r.turns;
        sprintf(buf, "%02u %08lX %3u", (unsigned)i, (unsigned long)r.checksum, (unsigned)r.turns);
        VDP_drawText(buf, (u16)(1 + (i / 18) * 20), (u16)(2 + i % 18));
    }
#ifdef PARTIE_CLOCK
    partie_total_lines = lines() - start;
#endif
    sprintf(buf, "PARTIES %u  TOURS %lu", (unsigned)partie_count, (unsigned long)turns);
    VDP_drawText(buf, 1, 22);
    sprintf(buf, "TOTAL %08lX", (unsigned long)total);
    VDP_drawText(buf, 1, 24);
    VDP_drawText("FIN", 1, 26);
    PAL_setColor(0, RGB24_TO_VDPCOLOR(0x008800));   // backdrop: green = finished
    while (TRUE) SYS_doVBlankProcess();
    return 0;
}
