// Exercise the actual command stream and DMA bytes against an SSD1677 model.
// RAM survives analog shutdown. The two planes can exchange roles after a
// waveform, so compare all pixels in both RAMs before every activation.
#include "logic.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

typedef uint8_t command_t[6];
enum mode { SKIP, FULL, FAST, REUSE, WARM };
enum failure { NONE, PIXELS, REFERENCE, REFRESH, POWER_DOWN };
static const command_t startup[] = {
    {0x18, 1, 0x80},
    {0x01, 3, 0xdf, 0x01, 0x02}, // 480 gates, no odd/even split
    {0x3c, 1, 0x80},
};
static const command_t clean[] = {
    {0x21, 1, 0x40}, {0x3c, 1, 0xc0}, {0x22, 1, 0xf7}, {0x20, 0},
};
static const command_t differential[] = {
    {0x21, 1, 0x00}, {0x3c, 1, 0xc0}, {0x22, 1, 0xfc}, {0x20, 0},
};
static const command_t shutdown[] = {
    {0x3c, 1, 0x80}, {0x22, 1, 0x03}, {0x20, 0},
};
static uint8_t pixels[FRAME_BYTES], bw[FRAME_BYTES], red[FRAME_BYTES], previous[FRAME_BYTES];
static bool reset_expected, busy, swap_planes, powered;
static unsigned down, stops;
static int64_t clock_us;
static unsigned init, update, writes, step, remaining, payload;
static unsigned gate, source, s0, s1, g0, g1, plane;
static enum mode mode;
static enum failure failure;

static int reset_panel(void)
{
    assert(reset_expected && !writes && !update);
    reset_expected = false;
    busy = false;
    powered = false;
    // Reset invalidates all cached content.
    memset(bw, 0x55, sizeof bw);
    memset(red, 0xaa, sizeof red);
    return 0;
}

static unsigned le16(const uint8_t *p)
{
    return p[0] + 256U * p[1];
}

static void accept_command(uint8_t id, const uint8_t *args, size_t size)
{
    assert(!reset_expected && !busy);
    const uint8_t *expected;
    if (init < 3) {
        expected = startup[init++];
    } else if (down || (id == 0x3c && size == 1 && args[0] == 0x80)) {
        assert(powered && down < 3 && (!remaining || failure != NONE));
        expected = shutdown[down++];
        if (id == 0x20) busy = true;
    } else if (id == 0x21 || update) {
        assert(!remaining && !step && writes && update < 4 && mode != SKIP);
        assert(powered == (mode == WARM));
        expected = (mode == FULL ? clean : differential)[update++];
        if (id == 0x22 && (mode == REUSE || mode == WARM)) {
            assert(update == 3 && size == 1 && args[0] == (mode == WARM ? 0x1c : 0xdc));
            return;
        }
        if (id == 0x20) busy = true;
    } else {
        assert(!remaining && mode != SKIP);
        switch (step++) {
        case 0:
            assert(id == 0x11 && size == 1 && args[0] == 1);
            break;
        case 1:
            assert(id == 0x44 && size == 4);
            s0 = le16(args);
            s1 = le16(args + 2);
            assert(s0 <= s1 && s1 < PAGE_HEIGHT && s0 % 8 == 0 && s1 % 8 == 7);
            break;
        case 2:
            assert(id == 0x45 && size == 4);
            g0 = le16(args);
            g1 = le16(args + 2);
            assert(g0 >= g1 && g0 < PAGE_WIDTH && g0 % 8 == 7 && g1 % 8 == 0);
            break;
        case 3:
            assert(id == 0x4e && size == 2 && le16(args) == s0);
            source = s0;
            break;
        case 4:
            assert(id == 0x4f && size == 2 && le16(args) == g0);
            gate = g0;
            break;
        case 5:
            assert((id == 0x24 || id == 0x26) && !size && writes < 3);
            if (!writes) assert(id == 0x24);
            if (mode == FULL) {
                assert(!s0 && !g1 && s1 == PAGE_HEIGHT - 1 && g0 == PAGE_WIDTH - 1);
                assert(id == (writes ? 0x26 : 0x24));
            }
            plane = id;
            ++writes;
            remaining = (g0 - g1 + 1) * (s1 - s0 + 1) / 8;
            step = 0;
            break;
        default: assert(0);
        }
        return;
    }
    assert(id == expected[0] && size == expected[1]);
    if (size) assert(!memcmp(args, expected + 2, size));
}

static int send_bytes(int dc, const uint8_t *data, size_t size)
{
    assert(dc && !busy && remaining && size && size % 4 == 0 && size <= remaining && size <= 4096);
    if (failure == PIXELS || (failure == REFERENCE && plane == 0x26)) return -1;
    uint8_t *physical = plane == 0x24 ? bw : red;
    for (size_t i = 0; i < size; ++i) {
        assert(gate >= g1 && gate <= g0 && source >= s0 && source <= s1);
        for (unsigned bit = 128; bit; bit >>= 1) {
            unsigned offset = source * 60 + gate / 8;
            unsigned mask = 128U >> (gate % 8);
            if (data[i] & bit) physical[offset] |= mask;
            else physical[offset] &= ~mask;
            ++source;
        }
        if (source > s1) {
            source = s0;
            gate = gate == g1 ? g0 : gate - 1;
        }
    }
    remaining -= size;
    payload += size;
    if (!remaining) assert(source == s0 && gate == g0);
    return 0;
}

static int wait_idle(int ms)
{
    assert(busy && !step);
    bool power_down = down == 3;
    assert(ms == (power_down ? 2000 : 15000));
    if (!power_down) {
        assert(!remaining && update == 4);
        assert(!memcmp(bw, pixels, sizeof bw));
        assert(!memcmp(red, mode == FULL ? pixels : previous, sizeof red));
        if (swap_planes) {
            memcpy(bw, red, sizeof red);
            memcpy(red, pixels, sizeof red);
        }
        powered = mode != FULL;
    } else {
        assert(powered);
        ++stops;
        powered = false;
        down = 0;
    }
    if (failure == (power_down ? POWER_DOWN : REFRESH)) return -1;
    busy = false;
    return 0;
}

#define X4_PANEL_HOST_TEST
#define DMA_ATTR
#define ESP_OK 0
typedef int esp_err_t;
#define COMMAND(id, ...) do { const uint8_t a[] = {__VA_ARGS__}; accept_command(id, a, sizeof a); } while (0)
#define ESP_RETURN_ON_ERROR(op, ...) do { if ((op) != 0) return -1; } while (0)
#define ESP_LOGI(tag, ...) do { if (0) printf(__VA_ARGS__); } while (0)
static int64_t esp_timer_get_time(void) { return clock_us; }
#include "../main/panel.c"

typedef struct {
    enum mode mode;
    enum failure fault;
    int64_t elapsed;
    bool called;
} Move;

static bool next_focus(void *context)
{
    Move *move = context;
    assert(powered && !busy && update == 4 && !stops && !move->called);
    move->called = true;
    memcpy(previous, pixels, sizeof previous);
    if (move->mode == SKIP) return true; // no pixel changed
    clock_us += move->elapsed;
    pixels[123] ^= 0x80;
    mode = move->mode;
    failure = move->fault;
    update = writes = payload = 0;
    return true;
}

static void exercise(uint8_t interval, enum mode expected, enum failure fault, bool fast, Move *move)
{
    static bool cold = true;
    mode = expected;
    failure = fault;
    reset_expected = cold;
    init = cold ? 0 : 3;
    update = writes = step = remaining = payload = stops = down = 0;
    int rc = x4_panel_draw(pixels, interval, fast, move ? next_focus : NULL, move);
    assert(!reset_expected && init == 3);
    cold = failure != NONE;
    if (cold) {
        assert(rc != 0 && (busy || !powered));
    } else {
        assert(rc == 0 && !busy && !step && !remaining && !powered && !down);
        assert(payload <= 2 * FRAME_BYTES);
        if (mode == SKIP) assert(!writes && !update && !payload);
        if (mode == FULL) assert(writes == 2 && update == 4 && payload == 2 * FRAME_BYTES);
        if (mode == FAST || mode == REUSE || mode == WARM) assert(writes && update == 4);
        memcpy(previous, pixels, sizeof previous);
    }
}

static void draw(uint8_t interval, enum mode expected, enum failure fault)
{
    exercise(interval, expected, fault, false, NULL);
}

static void test_windows(void)
{
    // Asymmetric data exercises every gate and every bit in every tile.
    for (size_t i = 0; i < sizeof pixels; ++i) pixels[i] = (uint8_t)(i * 37 + i / 61);
    draw(0, FULL, NONE);
    for (size_t i = 0; i < sizeof pixels; ++i) pixels[i] ^= 0xff;
    draw(5, FAST, NONE);
    assert(payload == FRAME_BYTES);
    for (unsigned i = 1; i <= 4; ++i) {
        draw(5, SKIP, NONE);
        pixels[i % 2 ? FRAME_BYTES - 1 : 0] ^= 1;
        draw(5, i == 4 ? FULL : FAST, NONE);
        if (i == 2 || i == 3) assert(payload == 24); // disjoint corners
    }
    draw(1, SKIP, NONE);
    pixels[17] ^= 128;
    draw(1, FULL, NONE);
    draw(0, FULL, NONE);
    // Two vertically adjacent focus moves with overlapping rows.
    for (unsigned n = 0; n < 2; ++n) {
        for (unsigned y = 131 + n * 64; y < 259 + n * 64; ++y)
            for (unsigned x = 2; x < 58; ++x)
                pixels[y * 60 + x] ^= (uint8_t)(y + x);
        draw(10, FAST, NONE);
        assert(payload == (n ? 42 : 17) * 56 * 8);
    }
    // Mix arbitrary partial windows, including edges and odd stripe tails.
    unsigned rand = 42;
    for (unsigned n = 0; n < 90; ++n) {
        rand = rand * 1664525u + 1013904223u;
        unsigned a = rand % FRAME_BYTES;
        pixels[a] ^= 1u << (n & 7);
        if (n % 3) pixels[(a + 21 + n * 13) % FRAME_BYTES] ^= 0x55;
        draw(0, FULL, NONE);
        pixels[a] ^= 0x80;
        draw(15, FAST, NONE);
        assert(payload == 8);
        pixels[(a + 8100) % FRAME_BYTES] ^= 0x38;
        pixels[(a + 28500) % FRAME_BYTES] ^= 0x17;
        draw(15, FAST, NONE);
    }
}

static void test_auto(void)
{
    draw(0, FULL, NONE);
    for (unsigned n = 0; n < 10; ++n) {
        // Bytes in one 32x32 region cost a single local pulse.
        pixels[n * 60 + 1] ^= 2;
        pixels[n * 60 + 2] ^= 4;
        draw(n < 7 ? 15 : 255, n == 9 ? FULL : FAST, NONE);
        draw(255, SKIP, NONE);
    }
    for (unsigned n = 0; n < 16; ++n) {
        pixels[n * 32 * 60] ^= 0x20;
        draw(255, n == 15 ? FULL : FAST, NONE);
    }
    for (unsigned n = 0; n < 5; ++n) {
        pixels[n * 32 * 60 + 59] ^= 0x08;
        draw(n < 4 ? 255 : 5, n == 4 ? FULL : FAST, NONE);
    }
    // A manual interval of 15 remains exact even on a single pixel.
    for (unsigned n = 1; n <= 15; ++n) {
        pixels[FRAME_BYTES - 1] ^= 0x80;
        draw(15, n == 15 ? FULL : FAST, NONE);
    }
}

static void test_recovery(void)
{
    for (enum failure f = PIXELS; f <= POWER_DOWN; ++f) {
        pixels[2] ^= 1;
        draw(10, FAST, NONE);
        pixels[FRAME_BYTES / 2] ^= 8;
        draw(10, FAST, f);
        draw(10, FULL, NONE);
        draw(10, SKIP, NONE);
    }
    draw(0, FULL, REFRESH);
    draw(15, FULL, NONE);
}

static void test_speed(void)
{
    Move move = {.mode = WARM};
    exercise(0, FULL, NONE, true, &move);
    exercise(10, SKIP, NONE, true, &move);
    pixels[2] ^= 4;
    exercise(10, FAST, NONE, false, &move);
    assert(!move.called && stops == 1);

    // A differential using a cached temperature never extends its life.
    clock_us += 59999999;
    pixels[2] ^= 4;
    exercise(10, REUSE, NONE, true, NULL);
    assert(stops == 1);
    ++clock_us;
    pixels[2] ^= 4;
    exercise(10, FAST, NONE, true, &move);
    assert(move.called && stops == 1);
    pixels[2] ^= 4;
    move = (Move){.mode = WARM};
    exercise(10, REUSE, NONE, true, &move);
    assert(move.called && stops == 1);

    // Never strand power on an unchanged second frame or use stale data
    // if the measurement window expires in the middle of a burst.
    pixels[2] ^= 4;
    move = (Move){.mode = SKIP};
    exercise(10, REUSE, NONE, true, &move);
    assert(move.called && stops == 1);
    pixels[2] ^= 4;
    clock_us += 59999999;
    move = (Move){.mode = FAST, .elapsed = 1};
    exercise(10, REUSE, NONE, true, &move);
    assert(move.called && stops == 2);

    // The second frame still counts toward a manual clean and Auto.
    for (unsigned a = 0; a <= 1; ++a) {
        uint8_t interval = a ? 255 : 10;
        draw(0, FULL, NONE);
        for (unsigned i = 0; i < 8; ++i) {
            pixels[123] ^= 1;
            exercise(interval, REUSE, NONE, true, NULL);
        }
        pixels[123] ^= 1;
        move = (Move){.mode = FULL};
        exercise(interval, REUSE, NONE, true, &move);
        assert(move.called && stops == 1);
    }

    for (enum failure f = PIXELS; f <= POWER_DOWN; ++f) {
        pixels[3] ^= 0x55;
        move = (Move){.mode = WARM, .fault = f};
        exercise(10, REUSE, NONE, true, &move);
        assert(move.called && stops == (f == REFRESH ? 0u : 1u));
        move = (Move){.mode = WARM};
        exercise(10, FULL, NONE, true, &move);
        assert(!move.called);
    }
}

int main(void)
{
    for (int i = 0; i < 2; ++i) {
        swap_planes = i != 0;
        test_windows();
        test_auto();
        test_recovery();
        test_speed();
    }
    puts("X4 SSD1677 windows, orientation, old/new planes, Auto, speed, bursts and recovery passed");
}
