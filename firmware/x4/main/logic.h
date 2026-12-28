// Host-testable key and pixel conversion for the original X4.
#pragma once

#include <stdbool.h>
#include <stdint.h>

enum {
    PAGE_WIDTH = 480, PAGE_HEIGHT = 800,
    FRAME_BYTES = PAGE_WIDTH * PAGE_HEIGHT / 8,
    PANEL_ROW_BYTES = PAGE_HEIGHT / 8,
};

typedef enum {
    KEY_NONE = 0,
    KEY_PREV = 1, KEY_NEXT = 2, KEY_UP = 3, KEY_DOWN = 4,
    KEY_OK = 5, KEY_BACK = 6, KEY_POWER = 7,
    KEY_SLEEP = 8, // Handled locally. Never forwarded to Rust.
    KEY_INVALID = 9,
} x4_key_t;

typedef struct {
    x4_key_t candidate, stable;
    int64_t changed_ms, pressed_ms;
    bool armed;
} x4_buttons_t;

x4_key_t x4_decode(int front, int side, bool power);
x4_key_t x4_sample(x4_buttons_t *buttons, x4_key_t raw, int64_t now_ms);
void x4_row(const uint8_t *page, int panel_y, uint8_t *row);
