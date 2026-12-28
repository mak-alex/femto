// Explicitly requested debug firmware only. No shell, storage operations,
// memory addresses, arbitrary arguments, or autonomous screen transmission.
#include "debug.h"
#include <string.h>

#ifndef FOLIOINK_X4_DEBUG
#error "USB commands require an explicit X4 debug build"
#endif

#ifdef ESP_PLATFORM
#include "driver/usb_serial_jtag.h"
#include "driver/usb_serial_jtag_vfs.h"
#include "esp_rom_crc.h"
#include "esp_timer.h"
#endif

bool x4_debug_begin(void)
{
    usb_serial_jtag_driver_config_t cfg = {
        .tx_buffer_size = 1024, .rx_buffer_size = 256,
    };
    if (usb_serial_jtag_driver_install(&cfg) != ESP_OK) return false;
    // Console diagnostics must share the driver's TX queue, not the raw FIFO.
    usb_serial_jtag_vfs_use_driver();
    return true;
}

static bool send_line(const char *line, size_t len)
{
    return usb_serial_jtag_is_connected() &&
           usb_serial_jtag_write_bytes(line, len, pdMS_TO_TICKS(100)) == (int)len;
}

#define SEND_LITERAL(s) send_line(s, sizeof(s) - 1)

static void frame(const uint8_t *page)
{
    // On a slow or disconnected host abort the transfer. A partial frame has
    // no END marker and cannot be mistaken for a complete screen.
    const int64_t deadline = esp_timer_get_time() + 3000000;
    static const char hex[] = "0123456789abcdef";
    enum { BYTES = PAGE_WIDTH / 8, PREFIX = sizeof("FI4 D ") - 1 };
    _Static_assert(PAGE_WIDTH == 480 && PAGE_HEIGHT == 800, "FI4 frame shape");
    if (!SEND_LITERAL("FI4 BEGIN 480 800\n")) return;
    char row[PREFIX + 2 * BYTES + 1] = "FI4 D ";
    row[sizeof(row) - 1] = '\n';
    for (unsigned y = 0; y < PAGE_HEIGHT; ++y) {
        for (unsigned x = 0; x < BYTES; ++x) {
            uint8_t p = page[y * BYTES + x];
            row[PREFIX + x * 2] = hex[p >> 4];
            row[PREFIX + x * 2 + 1] = hex[p & 15];
        }
        if (esp_timer_get_time() >= deadline || !send_line(row, sizeof(row))) return;
    }
    char end[] = "FI4 END 00000000\n";
    uint32_t crc = esp_rom_crc32_le(0, page, FRAME_BYTES);
    for (unsigned i = 0; i < 8; ++i) {
        end[8 + i] = hex[(crc >> (28 - 4 * i)) & 15];
    }
    send_line(end, sizeof(end) - 1);
}

void x4_debug_ack(x4_key_t key, bool success)
{
    if (!success) {
        SEND_LITERAL("FI4 ERR DISPLAY\n");
        return;
    }
    char reply[] = "FI4 OK KEY 0\n";
    reply[11] = (char)('0' + key);
    send_line(reply, sizeof(reply) - 1);
}

// A private, single-item queue simulates the next direction arriving
// during the first draw. The normal panel callback can take it exactly
// once. Neither USB commands nor the real input queue can reach it.
bool x4_debug_pair(x4_key_t key, bool ready, bool (*show)(int64_t, QueueHandle_t))
{
    if (!ready) {
        SEND_LITERAL("FI4 ERR DISPLAY\n");
        return false;
    }
    if (key < KEY_PREV || key > KEY_DOWN || !folioink_x4_can_burst()) {
        SEND_LITERAL("FI4 ERR PAIR\n");
        return true;
    }
    StaticQueue_t storage;
    uint8_t item[sizeof(key)];
    QueueHandle_t staged = xQueueCreateStatic(1, sizeof(key), item, &storage);
    if (!staged || xQueueSend(staged, &key, 0) != pdTRUE) {
        if (staged) vQueueDelete(staged);
        SEND_LITERAL("FI4 ERR PAIR\n");
        return true;
    }
    int64_t start = esp_timer_get_time();
    folioink_x4_key((uint8_t)key);
    ready = show(start, staged);
    // Normal mode, a clean or an unchanged frame leaves the second move.
    x4_key_t next;
    bool pending = xQueueReceive(staged, &next, 0) == pdTRUE;
    vQueueDelete(staged);
    if (ready && pending) {
        if (next != key || !folioink_x4_can_burst()) {
            SEND_LITERAL("FI4 ERR PAIR\n");
            return true;
        }
        start = esp_timer_get_time();
        folioink_x4_key((uint8_t)next);
        ready = show(start, NULL);
    }
    if (!ready) {
        SEND_LITERAL("FI4 ERR DISPLAY\n");
        return false;
    }
    char reply[] = "FI4 OK PAIR 0\n";
    reply[12] = (char)('0' + key);
    send_line(reply, sizeof(reply) - 1);
    return true;
}

x4_key_t x4_debug_poll(const uint8_t *page, bool *pair)
{
    // Consume at most 32 bytes and one line per poll. Invalid lines are
    // discarded in full, including a valid-looking suffix. No input echo.
    static uint8_t line[11];
    static unsigned used;
    static bool invalid;
    static int64_t started;
    *pair = false;
    if (!usb_serial_jtag_is_connected()) {
        used = 0;
        invalid = false;
        uint8_t discard[32];
        usb_serial_jtag_read_bytes(discard, sizeof(discard), 0);
        return KEY_NONE;
    }
    if (used && esp_timer_get_time() - started > 1000000) invalid = true;
    for (unsigned i = 0; i < 32; ++i) {
        uint8_t byte;
        if (usb_serial_jtag_read_bytes(&byte, 1, 0) != 1) break;
        if (byte != '\n') {
            if (!used) started = esp_timer_get_time();
            if (used == sizeof(line)) invalid = true;
            else line[used++] = byte;
            continue;
        }
        unsigned n = used;
        used = 0;
        if (invalid) {
            invalid = false;
            break;
        }
        if (n && line[n - 1] == '\r') --n;
        if (n == 8 && !memcmp(line, "FI4 PING", 8)) {
            SEND_LITERAL("FI4 OK PONG\n");
        } else if (n == 9 && !memcmp(line, "FI4 FRAME", 9)) {
            frame(page);
        } else if (n == 9 && !memcmp(line, "FI4 KEY ", 8) && line[8] >= '1' && line[8] <= '7') {
            return (x4_key_t)(line[8] - '0');
        } else if (n == 10 && !memcmp(line, "FI4 PAIR ", 9) && line[9] >= '1' && line[9] <= '4') {
            *pair = true;
            return (x4_key_t)(line[9] - '0');
        }
        break;
    }
    return KEY_NONE;
}
