#ifndef PARTIE_H
#define PARTIE_H

// Reference game driver (ADR 0004). Plays complete games through the public API of the core only
// (sim/*.h), with a deterministic choice policy, and traces the state after every turn.
// No libc, no SGDK: the same file is built for the PC and for the 68000.

#include "sim/sim.h"
#include "sim/events.h"

typedef struct {
    u8  orientation;     // ORIENT_*
    u8  pm;              // PM_* (PM_NONE: none)
    u8  difficulty;      // DIFF_*
    u8  turns_per_year;  // 4 or 12
    u8  policy;          // index into the policy table of partie.c
    u32 seed;
} PartieSpec;

typedef struct {
    u32 checksum;        // fold of the per-turn checksums and of every action result
    u16 turns;           // turns played (both mandates)
    u8  status;          // final Country.status
    u8  reelected;       // 1 if the presidential election was won
    u8  mandate;         // final Country.mandate
    u16 score;           // final score
} PartieResult;

extern const PartieSpec partie_specs[];
extern const u16 partie_count;

// Receives one text line (no newline) per trace record; NULL: no trace.
typedef void (*PartieEmit)(const char *line);

// Plays game `index` of partie_specs. The state is checksummed byte by byte: Country is zeroed by
// sim_init_ex and every out-structure is zeroed before the call, so padding is deterministic.
void partie_play(u16 index, PartieResult *res, PartieEmit emit);

// Fold of all the game checksums (global checksum), and the total number of turns.
u32 partie_fold(u32 acc, u32 v);

// Marks for the timing ROM (make vitesse); nothing in every other build.
enum { CLOCK_START, CLOCK_END_TURN, CLOCK_TURN_ENDED, CLOCK_STOP };
#ifdef PARTIE_CLOCK
void partie_clock(u16 game, u8 mark);
#else
#define partie_clock(game, mark) ((void)0)
#endif

#endif
