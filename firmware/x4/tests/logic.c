#include "logic.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

static void test_keys(void)
{
    assert(x4_decode(4095, 4095, false) == KEY_NONE);
    // Left-to-right ADC1 readings on the original X4 before user remapping.
    assert(x4_decode(3594, 4095, false) == KEY_OK);
    assert(x4_decode(2749, 4095, false) == KEY_BACK);
    assert(x4_decode(1529, 4095, false) == KEY_PREV);
    assert(x4_decode(6, 4095, false) == KEY_NEXT);
    assert(x4_decode(3470, 4095, false) == KEY_OK);
    assert(x4_decode(2655, 4095, false) == KEY_BACK);
    assert(x4_decode(1470, 4095, false) == KEY_PREV);
    assert(x4_decode(3, 4095, false) == KEY_NEXT);
    assert(x4_decode(4095, 2205, false) == KEY_UP);
    assert(x4_decode(4095, 3, false) == KEY_DOWN);
    assert(x4_decode(4095, 4095, true) == KEY_POWER);
    assert(x4_decode(3470, 3, false) == KEY_INVALID);
    assert(x4_decode(3470, 4095, true) == KEY_INVALID);
    assert(x4_decode(3070, 4095, false) == KEY_INVALID);
    assert(x4_decode(-1, 4095, false) == KEY_INVALID);
    assert(x4_decode(4095, 4096, false) == KEY_INVALID);

    x4_buttons_t b = {0};
    // Held at boot, followed by release and a bouncing press.
    assert(x4_sample(&b, KEY_POWER, 0) == KEY_NONE);
    assert(x4_sample(&b, KEY_POWER, 1750) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 1800) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 1840) == KEY_NONE);
    assert(x4_sample(&b, KEY_OK, 1880) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 1900) == KEY_NONE);
    assert(x4_sample(&b, KEY_OK, 1920) == KEY_NONE);
    assert(x4_sample(&b, KEY_OK, 1960) == KEY_OK);
    assert(x4_sample(&b, KEY_OK, 2600) == KEY_NONE);
    assert(x4_sample(&b, KEY_NEXT, 2620) == KEY_NONE);
    assert(x4_sample(&b, KEY_NEXT, 2660) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 2680) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 2720) == KEY_NONE);
    // Power actions are emitted only on release.
    assert(x4_sample(&b, KEY_POWER, 2800) == KEY_NONE);
    assert(x4_sample(&b, KEY_POWER, 2840) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 3000) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 3040) == KEY_SLEEP);
    assert(x4_sample(&b, KEY_POWER, 3200) == KEY_NONE);
    assert(x4_sample(&b, KEY_POWER, 3240) == KEY_NONE);
    assert(x4_sample(&b, KEY_POWER, 4700) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 4700) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 4740) == KEY_SHUTDOWN);
    assert(x4_sample(&b, KEY_NONE, 4800) == KEY_NONE);

    // Release debounce must not turn a 1499 ms press into a shutdown.
    assert(x4_sample(&b, KEY_POWER, 5000) == KEY_NONE);
    assert(x4_sample(&b, KEY_POWER, 5040) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 6499) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 6539) == KEY_SLEEP);
    // Wake while still holding power, even across a long press and bounce.
    b = (x4_buttons_t){.changed_ms = 10000};
    assert(x4_sample(&b, KEY_NONE, 10000) == KEY_NONE);
    assert(x4_sample(&b, KEY_POWER, 10020) == KEY_NONE);
    assert(x4_sample(&b, KEY_POWER, 10060) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 12000) == KEY_NONE);
    assert(x4_sample(&b, KEY_POWER, 12020) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 12040) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 12080) == KEY_NONE);
    assert(x4_sample(&b, KEY_OK, 12100) == KEY_NONE);
    assert(x4_sample(&b, KEY_OK, 12140) == KEY_OK);
    // A chord or a bad ADC reading must cancel the pending hold.
    assert(x4_sample(&b, KEY_NONE, 12200) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 12240) == KEY_NONE);
    assert(x4_sample(&b, KEY_POWER, 12400) == KEY_NONE);
    assert(x4_sample(&b, KEY_POWER, 12440) == KEY_NONE);
    assert(x4_sample(&b, KEY_INVALID, 14000) == KEY_NONE);
    assert(x4_sample(&b, KEY_INVALID, 14040) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 14100) == KEY_NONE);
    assert(x4_sample(&b, KEY_NONE, 14140) == KEY_NONE);
}

static void test_frame(void)
{
    static uint8_t page[FRAME_BYTES];
    uint8_t row[PANEL_ROW_BYTES];
    assert(sizeof page == 48000 && sizeof row == 100);
    // Top-left and bottom-right black dots in portrait should reach opposite
    // ends of the native gate scan on the X4, with white kept high.
    memset(page, 0xff, sizeof page);
    page[0] = 0x7f;
    page[sizeof page - 1] = 0xfe;
    x4_row(page, 479, row);
    assert(row[0] == 0x7f && row[99] == 0xff);
    x4_row(page, 0, row);
    assert(row[0] == 0xff && row[99] == 0xfe);
    for (size_t i = 0; i < sizeof page; ++i) page[i] = (uint8_t)(i ^ (i / 127));
    for (int y = 0; y < PAGE_WIDTH; ++y) {
        memset(row, 0xaa, sizeof row);
        x4_row(page, y, row);
        for (int x = 0; x < PAGE_HEIGHT; ++x) {
            int source_bit = x * PAGE_WIDTH + PAGE_WIDTH - 1 - y;
            bool expected = page[source_bit >> 3] & (128 >> (source_bit & 7));
            bool actual = row[x / 8] & (128 >> (x & 7));
            assert(actual == expected);
        }
    }
}

int main(void)
{
    test_keys();
    test_frame();
    puts("X4 input and 480x800 rotation passed");
}
