// Exercise the production commands and DMA stripes against an SSD1677 address
// model. Host test only: no ESP headers, pins or connected hardware.
#include "logic.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

typedef uint8_t command_t[6];
enum mode { SKIP, FULL, FAST };
enum failure { NONE, REFERENCE, REFRESH, POWER_DOWN };
static const command_t startup[] = {
    {0x18, 1, 0x80},
    {0x01, 3, 0xdf, 0x01, 0x02}, // 480 gates, no odd/even split
    {0x3c, 1, 0x80},
};
static const command_t window[] = {
    {0x11, 1, 0x01},             // sources ascending, gates descending
    {0x44, 4, 0x00, 0x00, 0x1f, 0x03},
    {0x45, 4, 0xdf, 0x01, 0x00, 0x00},
    {0x4e, 2, 0x00, 0x00},
    {0x4f, 2, 0xdf, 0x01},
};
static const command_t clean[] = {
    {0x21, 1, 0x40}, {0x3c, 1, 0xc0}, {0x22, 1, 0xf7}, {0x20, 0},
};
static const command_t differential[] = {
    {0x21, 1, 0x00}, {0x3c, 1, 0xc0}, {0x22, 1, 0xfc}, {0x20, 0},
    {0x3c, 1, 0x80}, {0x22, 1, 0x03}, {0x20, 0},
};
static command_t commands[32];
static unsigned command_index, count, gate, source, rows, plane;
static uint8_t pixels[FRAME_BYTES], physical[FRAME_BYTES], previous[FRAME_BYTES];
static bool seen[PAGE_WIDTH], reset_expected, busy;
static enum mode mode;
static enum failure failure;

static int reset_panel(void)
{
    assert(reset_expected && command_index == 0);
    reset_expected = false;
    busy = false;
    return 0;
}

static void accept_command(uint8_t id, const uint8_t *args, size_t size)
{
    assert(!reset_expected && !busy && command_index < count);
    const uint8_t *expected = commands[command_index++];
    assert(id == expected[0] && size == expected[1]);
    if (size) assert(!memcmp(args, expected + 2, size));
    if (id == 0x4e) source = args[0] + 256U * args[1];
    if (id == 0x4f) gate = args[0] + 256U * args[1];
    if (id == 0x24 || id == 0x26) {
        plane = id;
        rows = 0;
        memset(seen, 0, sizeof seen);
    }
    if (id == 0x20) busy = true;
}

static int send_bytes(int dc, const uint8_t *data, size_t size)
{
    assert(dc && !busy && plane && size % 100 == 0 && size <= 4096);
    if (failure == REFERENCE && plane == 0x26 && rows) return -1;
    for (size_t i = 0; i < size; i++) {
        assert(gate < 480 && source < 800);
        if (!source) {
            assert(!seen[gate]);
            seen[gate] = true;
            ++rows;
        }
        for (unsigned bit = 128; bit; bit >>= 1) {
            unsigned offset = source * 60 + gate / 8;
            unsigned mask = 128U >> (gate % 8);
            if (data[i] & bit) physical[offset] |= mask;
            else physical[offset] &= ~mask;
            source++;
        }
        if (source == 800) {
            source = 0;
            gate = gate ? gate - 1 : 479;
        }
    }
    if (rows == 480) {
        assert(source == 0 && gate == 479);
        const uint8_t *expected = plane == 0x26 && mode == FAST ? previous : pixels;
        assert(!memcmp(physical, expected, sizeof physical));
        plane = 0;
    }
    return 0;
}

static int wait_idle(int ms)
{
    assert(!plane && busy);
    bool power_down = mode == FAST && command_index == count;
    assert(ms == (power_down ? 2000 : 15000));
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
static int64_t esp_timer_get_time(void) { return 0; }
#include "../main/panel.c"

static void draw(uint8_t interval, enum mode expected, enum failure fault)
{
    mode = expected;
    failure = fault;
    command_index = count = plane = 0;
    // A failed draw must never become the reference for a differential pass.
    static bool cold = true;
    reset_expected = cold;
#define APPEND(seq) do { \
    assert(count + sizeof(seq) / sizeof(command_t) <= 32); \
    memcpy(commands + count, seq, sizeof(seq)); \
    count += sizeof(seq) / sizeof(command_t); \
} while (0)
    if (cold) APPEND(startup);
    if (expected != SKIP) {
        APPEND(window);
        APPEND(((command_t[]){{0x24, 0}}));
        APPEND(window);
        APPEND(((command_t[]){{0x26, 0}}));
        if (expected == FULL) APPEND(clean);
        else APPEND(differential);
    }
#undef APPEND
    int rc = x4_panel_draw(pixels, interval);
    assert(!reset_expected);
    cold = fault != NONE;
    if (cold) {
        assert(rc != 0);
    } else {
        assert(rc == 0 && command_index == count && !busy && !plane);
        memcpy(previous, pixels, sizeof previous);
    }
}

int main(void)
{
    // Asymmetric content reaches all four corners and every gate. Inversion
    // detects stale bands across the middle as well as swapping old/new RAM.
    for (size_t i = 0; i < sizeof pixels; ++i) pixels[i] = (uint8_t)(i * 37 + i / 61);
    draw(5, FULL, NONE);
    for (size_t i = 0; i < sizeof pixels; ++i) pixels[i] ^= 0xff;
    draw(5, FAST, NONE);
    for (unsigned i = 1; i <= 4; ++i) {
        draw(5, SKIP, NONE); // no SPI, no debit against the cleaning interval
        pixels[i % 2 ? FRAME_BYTES - 1 : 0] ^= 1;
        draw(5, i == 4 ? FULL : FAST, NONE);
    }
    draw(1, SKIP, NONE);
    pixels[17] ^= 128;
    draw(1, FULL, NONE);
    draw(0, FULL, NONE); // explicit request even on an identical UI
    for (enum failure f = REFERENCE; f <= POWER_DOWN; ++f) {
        pixels[FRAME_BYTES / 2] ^= 8;
        draw(10, FAST, f);
        draw(10, FULL, NONE); // retry same page, no false cache hit
        draw(10, SKIP, NONE);
    }
    // A timeout on a forced clean also invalidates an identical old image.
    draw(0, FULL, REFRESH);
    draw(15, FULL, NONE);
    puts("X4 SSD1677 orientation, old/new planes, skipped frames, clean interval and failure recovery passed");
}
