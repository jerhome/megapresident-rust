// SGDK ROM of the reference game (ADR 0004): plays the games of partie_specs, then shows a STATIC final screen
// (global checksum per game and number of turns). The backdrop turns green only when everything is done, so a
// capture can tell "finished" from "still computing". Only this file uses SGDK; partie.c is the PC one.
#include <genesis.h>
#include "partie.h"

int main(bool hard)
{
    char buf[48];
    u16 i;
    u32 total = 2166136261u;
    u32 turns = 0;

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
    sprintf(buf, "PARTIES %u  TOURS %lu", (unsigned)partie_count, (unsigned long)turns);
    VDP_drawText(buf, 1, 22);
    sprintf(buf, "TOTAL %08lX", (unsigned long)total);
    VDP_drawText(buf, 1, 24);
    VDP_drawText("FIN", 1, 26);
    PAL_setColor(0, RGB24_TO_VDPCOLOR(0x008800));   // backdrop: green = finished
    while (TRUE) SYS_doVBlankProcess();
    return 0;
}
