// Essai : appelle les fonctions Rust de libessai.a et compare aux résultats C.
#include <genesis.h>
#define offsetof(t, m) __builtin_offsetof(t, m)

typedef struct {
    u8  a;
    u32 b;
    s8  c;
    s16 d;
    u8  e[3];
    s32 f;
} Mixed;

typedef struct { u32 state; } Rng;

extern u32    essai_add(u16 a, u16 b);
extern s16    essai_neg(s16 a, s8 b);
extern s32    essai_div(s32 a, s32 b);
extern u32    essai_mul32(u32 a, u32 b);
extern Mixed *essai_touch(Mixed *m);
extern u16    essai_layout(u8 i);
extern u32    essai_rng_next(Rng *r);
static u32 c_rng_next(Rng *r);
extern u16    rng_below(Rng *r, u16 n);
extern s16    rng_range(Rng *r, s16 lo, s16 hi);

static u16 c_rng_below(Rng *r, u16 n)
{
    u16 hi = (u16)(c_rng_next(r) >> 16);
    return (u16)(((u32)hi * n) >> 16);
}

static s16 c_rng_range(Rng *r, s16 lo, s16 hi)
{
    return (s16)(lo + (s16)c_rng_below(r, (u16)(hi - lo + 1)));
}

static u32 c_rng_next(Rng *r)
{
    u32 x = r->state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    r->state = x;
    return x;
}

static u16 row = 2;
static u16 fails = 0;

static void check(const char *name, u32 got, u32 want)
{
    char buf[40];
    const u16 ok = got == want;
    if (!ok) fails++;
    sprintf(buf, "%-10s %s %08lX", name, ok ? "OK" : "KO", got);
    VDP_drawText(buf, 1, row++);
}

int main(bool hard)
{
    (void)hard;
    VDP_drawText("ESSAI RUST 68000", 1, 0);

    check("add", essai_add(40000, 30000), 70000UL);
    check("neg", (u16)essai_neg(-1234, -7), (u16)(s16)(-1234 * -7 - 1));
    check("div", (u32)essai_div(-100000L, 7), (u32)(-100000L / 7 + -100000L % 7));
    check("mul32", essai_mul32(123456789UL, 987654321UL), 123456789UL * 987654321UL);

    check("size", essai_layout(0), sizeof(Mixed));
    check("off_b", essai_layout(1), offsetof(Mixed, b));
    check("off_c", essai_layout(2), offsetof(Mixed, c));
    check("off_d", essai_layout(3), offsetof(Mixed, d));
    check("off_e", essai_layout(4), offsetof(Mixed, e));
    check("off_f", essai_layout(5), offsetof(Mixed, f));

    Mixed m = { 255, 0x11111111UL, -5, 300, { 0x0F, 0xF0, 0 }, -123456L };
    Mixed *p = essai_touch(&m);
    check("ptr_ret", p == &m, 1);
    check("m.a", m.a, 0);
    check("m.b", m.b, 0x33333333UL);
    check("m.c", (u8)m.c, 5);
    check("m.d", (u16)m.d, (u16)(s16)-700);
    check("m.e", m.e[2], 0xFF);
    check("m.f", (u32)m.f, 123456UL);

    Rng rr = { 0x2545F491UL }, rc = { 0x2545F491UL };
    u16 same = 1;
    for (u16 i = 0; i < 1000; i++)
        if (essai_rng_next(&rr) != c_rng_next(&rc)) same = 0;
    check("rng1000", same, 1);
    check("rng_state", rr.state, rc.state);
    same = 1;
    for (u16 i = 0; i < 2000; i++) {
        u16 n = (u16)(i * 37 + 1);
        if (rng_below(&rr, n) != c_rng_below(&rc, n)) same = 0;
        s16 lo = (s16)(i * 13) - 9000, hi = lo + (s16)(i % 500);
        if (rng_range(&rr, lo, hi) != c_rng_range(&rc, lo, hi)) same = 0;
        if (rng_range(&rr, -100, 100) != c_rng_range(&rc, -100, 100)) same = 0;
    }
    check("below/range", same, 1);

    char buf[40];
    sprintf(buf, "BILAN: %u KO", fails);
    VDP_drawText(buf, 1, row + 1);
    while (TRUE) SYS_doVBlankProcess();
    return 0;
}
