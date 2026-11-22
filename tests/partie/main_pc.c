// PC entry point of the reference game: prints the trace of every game, then one summary line per game.
#include <stdio.h>
#include "partie.h"

static void emit(const char *line) { puts(line); }

int main(void)
{
    u16 i;
    u32 total = 2166136261u;
    u32 turns = 0;
    for (i = 0; i < partie_count; i++) {
        PartieResult r;
        partie_play(i, &r, emit);
        printf("RESULT G%u checksum=%08x turns=%u status=%u mandate=%u reelected=%u score=%u\n", (unsigned)i,
               (unsigned)r.checksum, (unsigned)r.turns, (unsigned)r.status, (unsigned)r.mandate,
               (unsigned)r.reelected, (unsigned)r.score);
        total = partie_fold(total, r.checksum);
        turns += r.turns;
    }
    printf("TOTAL games=%u turns=%u checksum=%08x\n", (unsigned)partie_count, (unsigned)turns, (unsigned)total);
    return 0;
}
