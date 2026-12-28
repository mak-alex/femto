// Exercise the actual debug firmware parser using bounded USB and timer stubs.
#include "logic.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

#define FOLIOINK_X4_DEBUG 1
#define ESP_OK 0
#define pdMS_TO_TICKS(ms) ((ms) / 10)
typedef struct { int tx_buffer_size, rx_buffer_size; } usb_serial_jtag_driver_config_t;
static bool connected = true, installed, vfs;
static int64_t now, increment;
static const uint8_t *rx;
static size_t left, sent, tx_limit;
static char tx[110000];
static uint8_t page[FRAME_BYTES];

static int usb_serial_jtag_driver_install(usb_serial_jtag_driver_config_t *cfg)
{
    assert(cfg->tx_buffer_size >= 128 && cfg->rx_buffer_size >= 32);
    return installed ? ESP_OK : -1;
}
static void usb_serial_jtag_vfs_use_driver(void) { vfs = true; }
static bool usb_serial_jtag_is_connected(void) { return connected; }
static int64_t esp_timer_get_time(void) { return now += increment; }
static int usb_serial_jtag_read_bytes(void *out, size_t n, unsigned delay)
{
    assert(!delay);
    if (!left) return 0;
    if (n > left) n = left;
    memcpy(out, rx, n);
    rx += n;
    left -= n;
    return (int)n;
}
static int usb_serial_jtag_write_bytes(const void *bytes, size_t n, unsigned delay)
{
    assert(connected && delay > 0 && delay <= 10 && n <= 128);
    if (tx_limit && sent + n > tx_limit) return 0;
    assert(sent + n < sizeof(tx));
    memcpy(tx + sent, bytes, n);
    sent += n;
    tx[sent] = 0;
    return (int)n;
}
static uint32_t esp_rom_crc32_le(uint32_t crc, const uint8_t *bytes, size_t n)
{
    assert(!crc && bytes == page && n == FRAME_BYTES);
    return 0xa6f9ba7f; // zlib.crc32(bytes(i % 256 for i in range(48000)))
}

#include "../main/debug.c"

static x4_key_t feed(const char *data, size_t len)
{
    rx = (const uint8_t *)data;
    left = len;
    tx[0] = 0;
    sent = 0;
    x4_key_t key = KEY_NONE;
    do {
        const size_t previous = left;
        key = x4_debug_poll(page);
        assert(previous - left <= 32);
    } while (left && key == KEY_NONE);
    return key;
}
#define INPUT(data) feed(data, sizeof(data) - 1)

int main(void)
{
    assert(!x4_debug_begin() && !vfs);
    installed = true;
    assert(x4_debug_begin() && vfs);
    assert(INPUT("") == KEY_NONE && !sent);
    assert(INPUT("FI4 PI") == KEY_NONE && !sent);
    assert(INPUT("NG\r\n") == KEY_NONE && !strcmp(tx, "FI4 OK PONG\n"));
    assert(INPUT("FI4 KEY 0\nFI4 KEY 8\nFI4 KEY 9\nFI4 KEY +1\nFI4 KEY 1 \n") == KEY_NONE && !sent);
    assert(INPUT("FI4 KEY 1\0\nFI4 KEY 2\r\r\n\xff\nFI4 FRAME extra\n") == KEY_NONE && !sent);
    assert(INPUT("abcdefghijklmnopqrstuvwxyz0123456789FI4 KEY 3\n") == KEY_NONE && !sent);
    assert(INPUT("FI4 KEY ") == KEY_NONE);
    now += 1100000;
    assert(INPUT("4\n") == KEY_NONE);
    assert(INPUT("FI4 KEY ") == KEY_NONE);
    connected = false;
    assert(INPUT("5\nFI4 FRAME\n") == KEY_NONE && !sent);
    connected = true;
    assert(INPUT("6\n") == KEY_NONE);
    for (int i = 1; i <= 7; ++i) {
        char query[] = "FI4 KEY 0\n", reply[] = "FI4 OK KEY 0\n";
        query[8] = reply[11] = (char)('0' + i);
        x4_key_t key = INPUT(query);
        assert(key == (x4_key_t)i && !sent);
        x4_debug_ack(key, true);
        assert(!strcmp(tx, reply));
    }
    assert(INPUT("FI4 KEY 5\n") == KEY_OK);
    x4_debug_ack(KEY_OK, false);
    assert(!strcmp(tx, "FI4 ERR DISPLAY\n"));
    for (unsigned i = 0; i < FRAME_BYTES; ++i) page[i] = (uint8_t)i;
    assert(INPUT("FI4 FRAME\n") == KEY_NONE);
    const char *p = tx;
    assert(!strncmp(p, "FI4 BEGIN 480 800\n", 18));
    p += 18;
    for (unsigned y = 0; y < 800; ++y) {
        assert(!strncmp(p, "FI4 D ", 6));
        p += 6;
        for (unsigned x = 0; x < 60; ++x) {
            char pair[3];
            snprintf(pair, sizeof(pair), "%02x", (unsigned)page[y * 60 + x]);
            assert(!memcmp(p, pair, 2));
            p += 2;
        }
        assert(*p++ == '\n');
    }
    assert(!strcmp(p, "FI4 END a6f9ba7f\n"));
    tx_limit = 300;
    assert(INPUT("FI4 FRAME\n") == KEY_NONE && sent <= tx_limit && !strstr(tx, "FI4 END"));
    tx_limit = 0;
    increment = 100000;
    assert(INPUT("FI4 FRAME\n") == KEY_NONE && sent < 4096 && !strstr(tx, "FI4 END"));
    puts("X4 debug USB protocol passed");
}
