// Exercise the production frame commands and DMA stripes against an SSD1677
// address model. Host test only: no ESP headers, pins or connected hardware.
#include "logic.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

static uint8_t pixels[FRAME_BYTES], physical[FRAME_BYTES];
static bool seen[PAGE_WIDTH];
static unsigned command_index, gate, source, rows, frames;
static const uint8_t commands[][6] = {
    {0x18, 1, 0x80},
    {0x01, 3, 0xdf, 0x01, 0x02}, // 480 gates, no odd/even split
    {0x3c, 1, 0x01},
    {0x11, 1, 0x01},             // sources ascending, gates descending
    {0x44, 4, 0x00, 0x00, 0x1f, 0x03},
    {0x45, 4, 0xdf, 0x01, 0x00, 0x00},
    {0x4e, 2, 0x00, 0x00},
    {0x4f, 2, 0xdf, 0x01},
    {0x24, 0},
    {0x21, 1, 0x40},
    {0x22, 1, 0xf7},
    {0x20, 0},
};

static void accept_command(uint8_t id, const uint8_t *args, size_t size)
{
    assert(command_index < sizeof commands / sizeof commands[0]);
    const uint8_t *expected = commands[command_index++];
    assert(id == expected[0] && size == expected[1]);
    if (size) assert(!memcmp(args, expected + 2, size));
    if (id == 0x4e) source = args[0] + 256U * args[1];
    if (id == 0x4f) gate = args[0] + 256U * args[1];
    if (id == 0x24) {
        rows = 0;
        memset(seen, 0, sizeof seen);
    }
    if (id == 0x20) {
        assert(rows == 480 && source == 0);
        assert(!memcmp(physical, pixels, sizeof physical));
        command_index = 3;
        ++frames;
    }
}

static int send_bytes(int dc, const uint8_t *data, size_t size)
{
    assert(dc && command_index == 9 && size % 100 == 0);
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
    return 0;
}

#define X4_PANEL_HOST_TEST
#define DMA_ATTR
#define ESP_OK 0
typedef int esp_err_t;
#define COMMAND(id, ...) do { const uint8_t a[] = {__VA_ARGS__}; accept_command(id, a, sizeof a); } while (0)
#define ESP_RETURN_ON_ERROR(op, ...) do { if ((op) != 0) return -1; } while (0)
static int reset_panel(void) { return 0; }
static int wait_idle(int ms) { assert(ms == 15000); return 0; }
#include "../main/panel.c"

int main(void)
{
    assert(x4_panel_start() == 0);
    // Asymmetric content reaches all four corners and every gate. A second
    // inverted frame catches stale bands, including the central columns.
    for (size_t i = 0; i < sizeof pixels; ++i) pixels[i] = (uint8_t)(i * 37 + i / 61);
    assert(x4_panel_draw(pixels) == 0);
    for (size_t i = 0; i < sizeof pixels; ++i) pixels[i] ^= 0xff;
    assert(x4_panel_draw(pixels) == 0);
    assert(frames == 2);
    puts("X4 SSD1677 gate order, orientation and complete frame replacement passed");
}
