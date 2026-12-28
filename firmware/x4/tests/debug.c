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

// PAIR has its own one-item queue. Exercise exactly the same focus callback
// as the physical reader, including the check before a second render.
#define pdTRUE 1
typedef struct { x4_key_t key; } StaticQueue_t, *QueueHandle_t;
static QueueHandle_t active;
static unsigned applied, draws, fail_draw;
static bool can_burst, warm, reject_second, suspended;
static uint8_t keys[2];

static QueueHandle_t xQueueCreateStatic(unsigned n, size_t size, uint8_t *data, StaticQueue_t *q)
{
    assert(n == 1 && size == sizeof(x4_key_t) && data && q && !active);
    q->key = KEY_NONE;
    active = q;
    return q;
}
static bool xQueueSend(QueueHandle_t q, const x4_key_t *key, unsigned wait)
{
    assert(!wait && q == active && q->key == KEY_NONE);
    q->key = *key;
    return true;
}
static bool xQueuePeek(QueueHandle_t q, x4_key_t *out, unsigned wait)
{
    assert(!wait && q == active);
    *out = q->key;
    return q->key != KEY_NONE;
}
static bool xQueueReceive(QueueHandle_t q, x4_key_t *out, unsigned wait)
{
    if (!xQueuePeek(q, out, wait)) return false;
    q->key = KEY_NONE;
    return true;
}
static void vQueueDelete(QueueHandle_t q)
{
    assert(q == active && q->key == KEY_NONE);
    active = NULL;
}
static void vTaskSuspendAll(void) { assert(!suspended); suspended = true; }
static void xTaskResumeAll(void) { assert(suspended); suspended = false; }
static bool folioink_x4_can_burst(void) { return can_burst && (!reject_second || !applied); }
static bool folioink_x4_can_coalesce(void) { return can_burst; }
static void folioink_x4_key(uint8_t key)
{
    assert(folioink_x4_can_burst() && !suspended && !sent && applied < 2);
    assert(key >= KEY_PREV && key <= KEY_DOWN);
    keys[applied++] = key;
}
#include "navigation.h"
#include "../main/debug.c"

static bool show(int64_t start, QueueHandle_t staged)
{
    assert(start == now && !sent && draws < 2 && applied == draws + 1);
    assert(staged == active && ((draws == 0) == (staged != NULL)));
    ++draws;
    if (warm && staged) assert(x4_next_focus(staged) == !reject_second);
    return draws != fail_draw;
}

static bool pair;
static x4_key_t feed(const char *data, size_t len)
{
    rx = (const uint8_t *)data;
    left = len;
    tx[0] = 0;
    sent = 0;
    x4_key_t key = KEY_NONE;
    do {
        const size_t previous = left;
        key = x4_debug_poll(page, &pair);
        assert(!pair || (key >= KEY_PREV && key <= KEY_DOWN));
        assert(previous - left <= 32);
    } while (left && key == KEY_NONE);
    return key;
}
#define INPUT(data) feed(data, sizeof(data) - 1)

static void test_pair(void)
{
    assert(INPUT("FI4 PAIR 0\nFI4 PAIR 5\nFI4 PAIR 8\nFI4 PAIR 1 \nFI4 PAIR 12\n") == KEY_NONE);
    assert(!sent && !pair);
    assert(INPUT("FI4 PAIR 1\0\nFI4 PAIR 2\r\r\nFI4 PAIR 4X\nFI4 PAIR 1FI4 KEY 1\n") == KEY_NONE);
    assert(!sent && !pair);
    assert(INPUT("FI4 PAIR ") == KEY_NONE);
    now += 1100000;
    assert(INPUT("2\n") == KEY_NONE && !sent && !pair);
    for (int i = 1; i <= 4; ++i) {
        char query[] = "FI4 PAIR 0\r\n", reply[] = "FI4 OK PAIR 0\n";
        query[9] = reply[12] = (char)('0' + i);
        for (unsigned speed = 0; speed <= 1; ++speed) {
            can_burst = true;
            warm = speed;
            draws = applied = 0;
            x4_key_t key = INPUT(query);
            assert(pair && !sent && key == (x4_key_t)i);
            assert(x4_debug_pair(key, true, show));
            assert(!active && draws == (warm ? 1u : 2u));
            assert(applied == 2 && keys[0] == i && keys[1] == i);
            assert(!strcmp(tx, reply));
            assert(INPUT("FI4 KEY 1\n") == KEY_PREV && !pair && !sent);
        }
    }
    // Block unsupported screens and stale displays before the first move.
    can_burst = false;
    applied = draws = 0;
    assert(x4_debug_pair(INPUT("FI4 PAIR 2\n"), true, show));
    assert(!applied && !draws && !active && !strcmp(tx, "FI4 ERR PAIR\n"));
    can_burst = true;
    assert(!x4_debug_pair(INPUT("FI4 PAIR 3\n"), false, show));
    assert(!applied && !draws && !active && !strcmp(tx, "FI4 ERR DISPLAY\n"));
    for (unsigned speed = 0; speed <= 1; ++speed) {
        warm = speed;
        reject_second = true;
        applied = draws = 0;
        assert(x4_debug_pair(INPUT("FI4 PAIR 1\n"), true, show));
        assert(applied == 1 && draws == 1 && !active && !strcmp(tx, "FI4 ERR PAIR\n"));
        reject_second = false;
        for (fail_draw = 1; fail_draw <= (warm ? 1u : 2u); ++fail_draw) {
            applied = draws = 0;
            assert(!x4_debug_pair(INPUT("FI4 PAIR 4\n"), true, show));
            assert(draws == fail_draw && applied == (warm ? 2u : fail_draw));
            assert(!active && !strcmp(tx, "FI4 ERR DISPLAY\n"));
        }
    }
}

int main(void)
{
    assert(!x4_debug_begin() && !vfs);
    installed = true;
    assert(x4_debug_begin() && vfs);
    assert(INPUT("") == KEY_NONE && !sent);
    assert(INPUT("FI4 PI") == KEY_NONE && !sent);
    assert(INPUT("NG\r\n") == KEY_NONE && !strcmp(tx, "FI4 OK PONG\n"));
    assert(INPUT("FI4 KEY 0\nFI4 KEY 8\nFI4 KEY 9\nFI4 KEY +1\nFI4 KEY 1 \n") == KEY_NONE && !sent);
    assert(INPUT("FI4 KEY 10\nFI4 PAIR 10\n") == KEY_NONE && !sent);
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
    test_pair();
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
