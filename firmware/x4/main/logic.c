#include "logic.h"

// ADC1, 12 bits at 12 dB. Reject gaps between nominal ladder readings,
// simultaneous presses across inputs and invalid conversions.
x4_key_t x4_decode(int front, int side, bool power)
{
    if (front < 0 || front > 4095 || side < 0 || side > 4095) return KEY_INVALID;
    bool f = front < 3800, s = side < 3800;
    if (f + s + power > 1) return KEY_INVALID;
    if (power) return KEY_POWER;
    if (f) {
        if (front < 450) return KEY_NEXT;
        if (front >= 1050 && front <= 1900) return KEY_PREV;
        if (front >= 2250 && front <= 3020) return KEY_BACK;
        if (front >= 3150 && front <= 3740) return KEY_OK;
        return KEY_INVALID;
    }
    if (s) {
        if (side < 450) return KEY_DOWN;
        if (side >= 1700 && side <= 2700) return KEY_UP;
        return KEY_INVALID;
    }
    return KEY_NONE;
}

x4_key_t x4_sample(x4_buttons_t *b, x4_key_t raw, int64_t now_ms)
{
    if (raw != b->candidate) {
        b->candidate = raw;
        b->changed_ms = now_ms;
        return KEY_NONE;
    }
    if (now_ms - b->changed_ms < 40) return KEY_NONE;
    if (!b->armed) {
        // In particular, ignore the button that woke the MCU.
        if (raw == KEY_NONE) b->armed = true;
        return KEY_NONE;
    }
    if (raw == b->stable) return KEY_NONE;
    x4_key_t old = b->stable;
    b->stable = raw;
    if (raw == KEY_NONE) {
        if (old == KEY_POWER) {
            return b->changed_ms - b->pressed_ms >= 1500 ? KEY_SHUTDOWN : KEY_SLEEP;
        }
        return KEY_NONE;
    }
    if (old != KEY_NONE || raw == KEY_INVALID) {
        b->stable = KEY_INVALID;  // Require a clean release after a chord.
        return KEY_NONE;
    }
    b->pressed_ms = b->changed_ms;
    return raw == KEY_POWER ? KEY_NONE : raw;
}

// X4 portrait (270 degrees clockwise). Native source y, gate 479 - x.
// The reader's 480x800 page stays intact between Rust calls.
void x4_row(const uint8_t *page, int panel_y, uint8_t *row)
{
    const int page_x = PAGE_WIDTH - 1 - panel_y;
    const unsigned mask = 0x80u >> (page_x & 7);
    for (int x = 0; x < PANEL_ROW_BYTES; ++x) {
        unsigned bits = 0;
        for (int i = 0; i < 8; ++i) {
            int y = 8 * x + i;
            bits = (bits << 1) | !!(page[y * (PAGE_WIDTH / 8) + page_x / 8] & mask);
        }
        row[x] = (uint8_t)bits;
    }
}
