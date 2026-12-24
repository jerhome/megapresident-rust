#include "partie.h"

// Choice policy: a private xorshift32 (never the game's own generator, which would change the game) picks
// actions with percentages that depend on the policy, so that most rules of the core get exercised:
// laws (vote, 49.3, errors), budget (presets, custom plans, vote, 49.3, Senate amendment and definitive
// reading, reconduction), events, television, referendum, reshuffle, Prime minister change, dissolution,
// impeachment defences, cohabitation (budget of the PM, defence line), presidential election with a
// campaign theme, second mandate.

typedef struct {
    u8 laws_max, law_pct, force_pct;   // law attempts per turn, % that an attempt is a vote, % of 49.3
    u8 tv_pct, ref_pct, rsh_pct, dis_pct, pm_pct;
    u8 bud_custom_pct, bud_force_pct;
    u8 defend_pct;
    u8 ev_mode;                        // 0 random choice of event, 1 the choice that adds most scandal + defiance
} Policy;

static const Policy policies[5] = {
    // cautious
    { 1, 70, 0, 25, 3, 5, 0, 5, 0, 0, 40, 0 },
    // aggressive
    { 3, 90, 40, 40, 20, 10, 12, 20, 60, 50, 90, 0 },
    // varied
    { 2, 60, 15, 50, 10, 30, 6, 40, 40, 20, 70, 0 },
    // reckless: 49.3 everywhere, no defence (defiance and scandal grow: censure, impeachment)
    { 4, 100, 80, 0, 0, 0, 0, 0, 0, 100, 0, 1 },
    // dissolver: frequent dissolutions (legislatives, cohabitation), heavy use of the referendum
    { 3, 80, 10, 30, 40, 20, 60, 10, 30, 10, 60, 1 },
};

const PartieSpec partie_specs[] = {
    // orientation, pm, difficulty, turns/year, policy, seed
    { ORIENT_GAUCHE, PM_NONE,         DIFF_FACILE,    4, 0, 1u },
    { ORIENT_CENTRE, PM_RASSEMBLEUR,  DIFF_NORMAL,    4, 0, 2u },
    { ORIENT_DROITE, PM_TECHNOCRATE,  DIFF_DIFFICILE, 4, 0, 0u },
    { ORIENT_GAUCHE, PM_REFORMATEUR,  DIFF_NORMAL,    4, 1, 0xFFFFFFFFu },
    { ORIENT_CENTRE, PM_NONE,         DIFF_DIFFICILE, 4, 1, 12345u },
    { ORIENT_DROITE, PM_RASSEMBLEUR,  DIFF_FACILE,    4, 1, 777u },
    { ORIENT_GAUCHE, PM_TECHNOCRATE,  DIFF_DIFFICILE, 4, 2, 31337u },
    { ORIENT_CENTRE, PM_REFORMATEUR,  DIFF_FACILE,    4, 2, 99u },
    { ORIENT_DROITE, PM_NONE,         DIFF_NORMAL,    4, 2, 4242u },
    { ORIENT_GAUCHE, PM_RASSEMBLEUR,  DIFF_FACILE,   12, 0, 7u },
    { ORIENT_CENTRE, PM_NONE,         DIFF_NORMAL,   12, 0, 8u },
    { ORIENT_DROITE, PM_REFORMATEUR,  DIFF_DIFFICILE,12, 1, 9u },
    { ORIENT_GAUCHE, PM_NONE,         DIFF_DIFFICILE,12, 2, 10u },
    { ORIENT_CENTRE, PM_TECHNOCRATE,  DIFF_FACILE,   12, 1, 11u },
    { ORIENT_DROITE, PM_NONE,         DIFF_NORMAL,   12, 2, 0x80000000u },
    { ORIENT_CENTRE, PM_RASSEMBLEUR,  DIFF_NORMAL,    4, 1, 5u },
    { ORIENT_CENTRE, PM_NONE,         DIFF_NORMAL,    4, 1, 6u },
    { ORIENT_GAUCHE, PM_NONE,         DIFF_NORMAL,    4, 2, 3u },
    { ORIENT_DROITE, PM_TECHNOCRATE,  DIFF_NORMAL,    4, 2, 4u },
    { ORIENT_GAUCHE, PM_REFORMATEUR,  DIFF_FACILE,    4, 1, 13u },
    { ORIENT_DROITE, PM_RASSEMBLEUR,  DIFF_DIFFICILE, 4, 1, 14u },
    { ORIENT_CENTRE, PM_REFORMATEUR,  DIFF_DIFFICILE, 4, 2, 15u },
    { ORIENT_GAUCHE, PM_NONE,         DIFF_FACILE,   12, 1, 16u },
    { ORIENT_DROITE, PM_TECHNOCRATE,  DIFF_FACILE,   12, 2, 17u },
    { ORIENT_GAUCHE, PM_NONE,         DIFF_NORMAL,    4, 3, 21u },
    { ORIENT_CENTRE, PM_RASSEMBLEUR,  DIFF_DIFFICILE, 4, 3, 22u },
    { ORIENT_DROITE, PM_NONE,         DIFF_DIFFICILE, 4, 3, 23u },
    { ORIENT_GAUCHE, PM_REFORMATEUR,  DIFF_DIFFICILE,12, 3, 24u },
    { ORIENT_CENTRE, PM_NONE,         DIFF_NORMAL,   12, 3, 25u },
    { ORIENT_GAUCHE, PM_NONE,         DIFF_FACILE,    4, 4, 31u },
    { ORIENT_CENTRE, PM_RASSEMBLEUR,  DIFF_NORMAL,    4, 4, 32u },
    { ORIENT_DROITE, PM_NONE,         DIFF_NORMAL,    4, 4, 33u },
    { ORIENT_CENTRE, PM_TECHNOCRATE,  DIFF_DIFFICILE, 4, 4, 34u },
    { ORIENT_DROITE, PM_REFORMATEUR,  DIFF_FACILE,   12, 4, 35u },
    { ORIENT_GAUCHE, PM_NONE,         DIFF_NORMAL,   12, 4, 36u },
    { ORIENT_CENTRE, PM_NONE,         DIFF_FACILE,    4, 4, 37u },
};
const u16 partie_count = (u16)(sizeof(partie_specs) / sizeof(partie_specs[0]));

typedef struct {
    u32 rs;            // driver generator
    u32 h;             // running checksum of the whole game
    const Policy *pol;
    PartieEmit emit;
    u16 index, turn_no;
} Drv;

u32 partie_fold(u32 acc, u32 v)
{
    // FNV-1a step on a 32-bit word, without multiplication (16777619 = 1 + 2 + 16 + 128 + 256 + 2^24).
    acc ^= v;
    acc += (acc << 1) + (acc << 4) + (acc << 7) + (acc << 8) + (acc << 24);
    return acc;
}

static u32 hash_bytes(u32 h, const void *p, u16 n)
{
    const u8 *b = (const u8 *)p;
    u16 i;
    for (i = 0; i < n; i++) h = partie_fold(h, b[i]);
    return h;
}

static void zero(void *p, u16 n)
{
    u8 *b = (u8 *)p;
    u16 i;
    for (i = 0; i < n; i++) b[i] = 0;
}

static u32 drand(Drv *d)
{
    u32 x = d->rs;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    d->rs = x;
    return x >> 8;
}

static u8 pct(Drv *d, u8 p) { return (u8)((drand(d) % 100u) < p); }
static u8 pick(Drv *d, u8 n) { return (u8)(drand(d) % n); }

// Folds a value into the running checksum (action results).
static void note(Drv *d, u32 v) { d->h = partie_fold(d->h, v); }
static void note_obj(Drv *d, const void *p, u16 n) { d->h = hash_bytes(d->h, p, n); }

// --- text formatting (no libc) -------------------------------------------------------------------

static char *put_str(char *p, const char *s)
{
    while (*s) *p++ = *s++;
    return p;
}

static char *put_hex(char *p, u32 v)
{
    s8 i;
    for (i = 28; i >= 0; i = (s8)(i - 4)) *p++ = "0123456789abcdef"[(v >> i) & 15u];
    return p;
}

static char *put_dec(char *p, s32 v)
{
    char t[12];
    u8 n = 0;
    u32 u = v < 0 ? (u32)(-v) : (u32)v;
    if (v < 0) *p++ = '-';
    do { t[n++] = (char)('0' + u % 10u); u /= 10u; } while (u);
    while (n) *p++ = t[--n];
    return p;
}

static void trace(Drv *d, const char *tag, const Country *c, const TurnReport *rep)
{
    char line[200], *p = line;
    u8 i;
    u32 cs = hash_bytes(2166136261u, c, (u16)sizeof(Country));
    if (!d->emit) return;
    p = put_str(p, "G"); p = put_dec(p, d->index);
    p = put_str(p, " "); p = put_str(p, tag);
    p = put_str(p, " t="); p = put_dec(p, c->turn);
    p = put_str(p, " m="); p = put_dec(p, c->mandate);
    p = put_str(p, " cs="); p = put_hex(p, cs);
    p = put_str(p, " rep="); p = put_hex(p, rep ? hash_bytes(2166136261u, rep, (u16)sizeof(TurnReport)) : 0);
    p = put_str(p, " acc="); p = put_hex(p, d->h);
    p = put_str(p, " pop="); p = put_dec(p, sim_popularity(c));
    p = put_str(p, " cp="); p = put_dec(p, c->cp);
    p = put_str(p, " g="); p = put_dec(p, c->growth);
    p = put_str(p, " u="); p = put_dec(p, c->unemployment);
    p = put_str(p, " d="); p = put_dec(p, c->debt);
    p = put_str(p, " ga="); p = put_dec(p, c->gauges[0]);
    for (i = 1; i < JAUGE_COUNT; i++) { p = put_str(p, "/"); p = put_dec(p, c->gauges[i]); }
    p = put_str(p, " seats=");
    for (i = 0; i < GRP_COUNT; i++) { if (i) p = put_str(p, "/"); p = put_dec(p, c->seats[i]); }
    p = put_str(p, " pm="); p = put_dec(p, c->pm);
    p = put_str(p, " cohab="); p = put_dec(p, c->cohab);
    p = put_str(p, " st="); p = put_dec(p, c->status);
    p = put_str(p, " rng="); p = put_hex(p, c->rng.state);
    *p = 0;
    d->emit(line);
}

// --- actions -------------------------------------------------------------------------------------

static void act_budget(Drv *d, Country *c)
{
    const Policy *pol = d->pol;
    BudgetPlan plan;
    VoteResult vr;
    u8 i, r;
    if (!sim_budget_due(c)) return;
    if (pct(d, pol->bud_custom_pct)) {
        for (i = 0; i < BUD_LINES; i++) plan.lvl[i] = (s8)((s8)pick(d, 7) - 3);   // -3..+3: exercises clamp
        sim_budget_plan_clamp(&plan);
    } else {
        sim_budget_preset_plan(pick(d, BUDGET_COUNT), &plan);
    }
    note(d, sim_budget_plan_preset(&plan));
    note(d, (u32)sim_plan_orientation(c, &plan) + (u32)sim_plan_deficit(&plan) + (u32)sim_plan_growth(&plan)
            + (u32)sim_plan_tension(&plan) + (u32)sim_plan_insincere_malus(&plan));
    note(d, sim_budget_senate_amend_line(c, &plan));
    zero(&vr, sizeof vr);
    sim_budget_plan_preview(c, &plan, &vr);
    note_obj(d, &vr, sizeof vr);
    if (pct(d, pol->bud_force_pct)) {
        r = sim_budget_plan_force(c, &plan);
        note(d, r);
        if (r != BUDGET_OK) {   // not enough CP: vote instead
            zero(&vr, sizeof vr);
            r = sim_budget_plan_vote(c, &plan, &vr);
            note(d, r); note_obj(d, &vr, sizeof vr);
        }
    } else {
        zero(&vr, sizeof vr);
        r = sim_budget_plan_vote(c, &plan, &vr);
        note(d, r); note_obj(d, &vr, sizeof vr);
        if (r == BUDGET_OK && !vr.adopted && pct(d, 50)) {   // retry once, then 49.3
            zero(&vr, sizeof vr);
            r = sim_budget_plan_vote(c, &plan, &vr);
            note(d, r); note_obj(d, &vr, sizeof vr);
            if (!vr.adopted && pct(d, 50)) note(d, sim_budget_plan_force(c, &plan));
        }
    }
    if (sim_budget_amended_line(c) && pct(d, 60)) note(d, sim_budget_definitive_reading(c));
}

static void act_laws(Drv *d, Country *c)
{
    const Policy *pol = d->pol;
    u8 n = pick(d, (u8)(pol->laws_max + 1)), k;
    for (k = 0; k < n; k++) {
        u8 id = pick(d, LOI_COUNT + 1);   // LOI_COUNT itself: invalid id
        VoteResult vr;
        u8 r;
        note(d, law_can_propose(c, id));
        note(d, sim_can_force_law(c, id));
        note(d, sim_law_cost(c, id));
        {   // pointer returned by Rust, then read by C (0 for an invalid id)
            const LawDef *law = law_get(id);
            note(d, law ? ((u32)law->cost << 8) | (u8)law->orientation : 0xFFFFFFFFu);
        }
        zero(&vr, sizeof vr);
        if (pct(d, pol->force_pct)) {
            r = sim_force_law(c, id);
            note(d, r);
        } else if (pct(d, pol->law_pct)) {
            r = sim_propose_law(c, id, &vr);
            note(d, r); note_obj(d, &vr, sizeof vr);
        }
    }
}

static void act_misc(Drv *d, Country *c)
{
    const Policy *pol = d->pol;
    u8 id;
    if (sim_cohabitation(c)) {
        sim_cohab_set_defense(c, (s8)((s8)pick(d, 3) - 1));
        note(d, sim_cohab_next_law(c));
        note(d, sim_cohab_camp(c));
    }
    if (c->pm >= PM_COUNT || pct(d, pol->pm_pct / 4)) note(d, sim_change_pm(c, pick(d, PM_COUNT)));
    if (sim_tv_available(c) && pct(d, pol->tv_pct)) {
        note(d, sim_tv_flop_chance(c));
        note(d, sim_tv(c));
    }
    if (pct(d, pol->ref_pct)) {
        RefResult rr;
        id = pick(d, LOI_COUNT);
        note(d, sim_referendum_check(c, id));
        zero(&rr, sizeof rr);
        sim_referendum_preview(c, id, &rr);
        note_obj(d, &rr, sizeof rr);
        zero(&rr, sizeof rr);
        note(d, sim_referendum(c, id, &rr));
        note_obj(d, &rr, sizeof rr);
    }
    if (pct(d, pol->rsh_pct)) {
        id = pick(d, PM_COUNT);
        note(d, sim_reshuffle_check(c, id));
        note(d, sim_reshuffle(c, id));
    }
    if (pct(d, pol->dis_pct) && sim_can_dissolve(c)) {
        LegislativeResult lr;
        zero(&lr, sizeof lr);
        note(d, sim_dissolve(c, &lr));
        note_obj(d, &lr, sizeof lr);
    }
}

static void act_defend(Drv *d, Country *c)
{
    u8 def;
    if (!sim_impeach_pending(c)) return;
    note(d, sim_impeach_votes(c));
    note(d, sim_impeach_senate_votes(c));
    for (def = 0; def < DEFENSE_COUNT; def++)
        if (sim_defense_available(c, def) && pct(d, d->pol->defend_pct)) note(d, sim_defend(c, def, pick(d, GRP_COUNT)));
}

static void act_event(Drv *d, Country *c)
{
    s16 ev = events_draw(c);
    note(d, (u32)(s32)ev);
    if (ev >= 0) {
        const EventDef *e = event_get((u8)ev);
        u8 ch = pick(d, e ? e->n_choices : 1);
        if (e && d->pol->ev_mode) {
            s16 best = -32767;
            u8 k, j;
            for (k = 0; k < e->n_choices; k++) {
                s16 sc = 0;
                for (j = 0; j < e->choices[k].n_effects; j++)
                    if (e->choices[k].effects[j].key == EFF_SCANDALE || e->choices[k].effects[j].key == EFF_DEFIANCE)
                        sc = (s16)(sc + e->choices[k].effects[j].value);
                if (sc > best) { best = sc; ch = k; }
            }
        }
        note(d, events_choose(c, (u8)ev, ch));
    }
}

static void probe(Drv *d, const Country *c)
{
    u8 i;
    note(d, (u32)(s32)sim_core_opinion(c));
    note(d, (u32)(s32)sim_pillar_progress(c));
    note(d, sim_cp_gain(c));
    note(d, sim_cp_turns_to_next(c));
    note(d, sim_senate_renewal_in(c));
    note(d, sim_censure_threat(c));
    for (i = 0; i < REG_COUNT; i += 4) note(d, (u32)(s32)sim_region_popularity(c, i));
}

void partie_play(u16 index, PartieResult *res, PartieEmit emit)
{
    const PartieSpec *sp = &partie_specs[index];
    Country c;
    SimSetup s;
    Drv d;
    u16 guard;

    zero(&c, sizeof c);
    zero(res, sizeof *res);
    d.rs = 0x9E3779B9u ^ (sp->seed * 2654435761u) ^ ((u32)index << 8);
    if (d.rs == 0) d.rs = 1;
    d.h = 2166136261u;
    d.pol = &policies[sp->policy];
    d.emit = emit;
    d.index = index;
    d.turn_no = 0;

    s.orientation = sp->orientation;
    s.pm = sp->pm;
    s.difficulty = sp->difficulty;
    s.turns_per_year = sp->turns_per_year;
    s.seed = sp->seed;
    sim_init_ex(&c, &s);
    trace(&d, "init", &c, 0);
    note_obj(&d, &c, sizeof c);

    for (guard = 0; guard < 400; guard++) {
        TurnReport rep;
        if (sim_game_over(&c)) break;
        if (sim_election_due(&c)) {
            ElectionResult er;
            u8 theme = pick(&d, THEME_COUNT);
            u8 k;
            partie_clock(index, CLOCK_START);
            for (k = 0; k < THEME_COUNT; k++) note(&d, (u32)(s32)sim_theme_bonus(&c, k, pick(&d, ELEC_COUNT)));
            sim_set_theme(&c, theme);
            note(&d, (u32)(s32)sim_campaign_popularity(&c));
            zero(&er, sizeof er);
            sim_election(&c, &er);
            note_obj(&d, &er, sizeof er);
            res->reelected = er.elected;
            note(&d, sim_mandate_score(&c, er.elected));
            partie_clock(index, CLOCK_STOP);
            trace(&d, "elec", &c, 0);
            if (!er.elected) break;
            {
                LegislativeResult lr;
                zero(&lr, sizeof lr);
                partie_clock(index, CLOCK_START);
                sim_start_second_mandate(&c, &lr);
                partie_clock(index, CLOCK_STOP);
                note_obj(&d, &lr, sizeof lr);
            }
            trace(&d, "mand2", &c, 0);
            continue;
        }
        partie_clock(index, CLOCK_START);
        act_budget(&d, &c);
        act_laws(&d, &c);
        act_misc(&d, &c);
        probe(&d, &c);
        zero(&rep, sizeof rep);
        partie_clock(index, CLOCK_END_TURN);
        sim_end_turn(&c, &rep);
        partie_clock(index, CLOCK_TURN_ENDED);
        d.turn_no++;
        act_defend(&d, &c);
        if (!sim_game_over(&c) && !sim_mandate_over(&c)) act_event(&d, &c);
        partie_clock(index, CLOCK_STOP);
        d.h = hash_bytes(d.h, &c, (u16)sizeof c);
        d.h = hash_bytes(d.h, &rep, (u16)sizeof rep);
        trace(&d, "turn", &c, &rep);
    }
    note(&d, sim_score_total(&c));
    res->checksum = d.h;
    res->turns = d.turn_no;
    res->status = c.status;
    res->mandate = c.mandate;
    res->score = sim_score_total(&c);
    trace(&d, "end", &c, 0);
}
