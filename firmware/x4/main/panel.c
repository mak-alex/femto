// SSD1677 Rev 1.0 sections 7–9. X4 monochrome updates via panel OTP.
// This path intentionally supplies no custom voltage settings or waveforms.
// Board commands: Free-Ink/freeink-sdk, Ssd1677Driver.cpp, ssd1677DefaultConfig.
#ifndef X4_PANEL_HOST_TEST
#include "x4.h"
#include <string.h>
#include "esp_check.h"
#include "esp_timer.h"
#include "freertos/task.h"

static spi_device_handle_t panel;
static const char *TAG = "x4-display";

// Interrupt-driven SPI completion lets FreeRTOS run other tasks during DMA.
static esp_err_t send_bytes(int dc, const uint8_t *data, size_t bytes)
{
    ESP_RETURN_ON_ERROR(gpio_set_level(PIN_DC, dc), TAG, "D/C");
    spi_transaction_t transfer = { .length = bytes * 8 };
    if (bytes <= sizeof(transfer.tx_data)) {
        transfer.flags = SPI_TRANS_USE_TXDATA;
        memcpy(transfer.tx_data, data, bytes);
    } else {
        transfer.tx_buffer = data;
    }
    return spi_device_transmit(panel, &transfer);
}

static esp_err_t cmd(uint8_t command, const uint8_t *args, size_t size)
{
    ESP_RETURN_ON_ERROR(send_bytes(0, &command, 1), TAG, "command %02x", command);
    return size ? send_bytes(1, args, size) : ESP_OK;
}

#define COMMAND(code, ...) do { \
    const uint8_t args[] = { __VA_ARGS__ }; \
    ESP_RETURN_ON_ERROR(cmd(code, args, sizeof args), TAG, "command %02x", code); \
} while (0)

static esp_err_t wait_idle(int timeout_ms)
{
    int64_t deadline = esp_timer_get_time() + timeout_ms * 1000LL;
    // Allow BUSY to assert before sampling it after reset/master activation.
    vTaskDelay(pdMS_TO_TICKS(20));
    do {
        if (!gpio_get_level(PIN_BUSY)) return ESP_OK;
        vTaskDelay(1);
    } while (esp_timer_get_time() < deadline);
    return ESP_ERR_TIMEOUT;
}

static esp_err_t reset_panel(void)
{
    gpio_config_t dc_rst = {
        .pin_bit_mask = (1ULL << PIN_DC) | (1ULL << PIN_RST), .mode = GPIO_MODE_OUTPUT,
    };
    gpio_config_t busy = { .pin_bit_mask = 1ULL << PIN_BUSY, .mode = GPIO_MODE_INPUT };
    ESP_RETURN_ON_ERROR(gpio_config(&dc_rst), TAG, "D/C + reset");
    ESP_RETURN_ON_ERROR(gpio_config(&busy), TAG, "busy");
    spi_device_interface_config_t config = {
        // SSD1677 §12.1: 40 ns SI hold. Mode 0 at 10 MHz provides 50 ns.
        .clock_speed_hz = 10 * 1000 * 1000,
        .mode = 0, .spics_io_num = PIN_CS, .queue_size = 1,
    };
    if (!panel) {
        ESP_RETURN_ON_ERROR(spi_bus_add_device(X4_SPI, &config, &panel), TAG, "SPI");
    }
    ESP_RETURN_ON_ERROR(gpio_set_level(PIN_RST, 1), TAG, "reset high");
    vTaskDelay(pdMS_TO_TICKS(20));
    ESP_RETURN_ON_ERROR(gpio_set_level(PIN_RST, 0), TAG, "reset low");
    vTaskDelay(pdMS_TO_TICKS(20));
    ESP_RETURN_ON_ERROR(gpio_set_level(PIN_RST, 1), TAG, "reset release");
    ESP_RETURN_ON_ERROR(wait_idle(2000), TAG, "hardware reset");
    COMMAND(0x12);
    ESP_RETURN_ON_ERROR(wait_idle(2000), TAG, "software reset");

    return ESP_OK;
}
#endif

static bool synced;

static esp_err_t start_panel(void)
{
    ESP_RETURN_ON_ERROR(reset_panel(), TAG, "reset");
    COMMAND(0x18, 0x80); // Internal temperature sensor.
    // Original X4, GDEQ0426T82. With SM=0 the SSD1677 splits odd and
    // even gates between the two banks (datasheet §8.1, table 8-2).
    // This glass needs SM=1 so all 480 columns are driven consecutively.
    COMMAND(0x01, (PAGE_WIDTH - 1) & 0xff, (PAGE_WIDTH - 1) >> 8, 0x02);
    COMMAND(0x3c, 0x80);
    return ESP_OK;
}

// Exclusive ranges in 8x8 tiles. A portrait X step spans 8 descending
// gates, a portrait Y step spans one byte of increasing source addresses.
enum { STRIDE = PAGE_WIDTH / 8 };
_Static_assert(PAGE_HEIGHT % 8 == 0 && PAGE_WIDTH % 8 == 0, "whole tiles");
typedef struct { unsigned x0, y0, x1, y1; } Window;
static const Window screen = { 0, 0, STRIDE, PANEL_ROW_BYTES };

// Count only changes in each 32x32 region. Both the global and local
// histories span mode switches until a successful cleaning refresh.
enum { REGION = 32, COLS = PAGE_WIDTH / REGION, ROWS = PAGE_HEIGHT / REGION,
       AUTO = 255, LOCAL_LIMIT = 10, FAST_LIMIT = 15 };
_Static_assert(COLS <= 16 && PAGE_HEIGHT % REGION == 0 && PAGE_WIDTH % REGION == 0,
               "16-bit row masks require whole regions");
static uint8_t history[ROWS][COLS];

static bool needs_clean(const uint16_t *touched)
{
    for (unsigned y = 0; y < ROWS; ++y) {
        for (unsigned x = 0; x < COLS; ++x) {
            if ((touched[y] & (1u << x)) && history[y][x] >= LOCAL_LIMIT - 1) return true;
        }
    }
    return false;
}

static void count_changes(const uint16_t *touched)
{
    for (unsigned y = 0; y < ROWS; ++y) {
        for (unsigned x = 0; x < COLS; ++x) {
            if (touched[y] & (1u << x)) ++history[y][x];
        }
    }
}

static unsigned bytes_in(Window w)
{
    return (w.x1 - w.x0) * (w.y1 - w.y0) * 8;
}

static Window changes(const uint8_t *page, const uint8_t *shown, uint16_t *touched)
{
    Window w = { STRIDE, PANEL_ROW_BYTES, 0, 0 };
    for (unsigned y = 0; y < PAGE_HEIGHT; ++y, page += STRIDE, shown += STRIDE) {
        if (!memcmp(page, shown, STRIDE)) continue;
        if (y / 8 < w.y0) w.y0 = y / 8;
        w.y1 = y / 8 + 1;
        for (unsigned x = 0; x < STRIDE; ++x) {
            if (page[x] == shown[x]) continue;
            touched[y / REGION] |= 1u << (x * 8 / REGION);
            if (x < w.x0) w.x0 = x;
            if (x >= w.x1) w.x1 = x + 1;
        }
    }
    return w;
}

// Transpose four rows of a tile in two stages. Exchange bits across
// adjacent bytes, then pairs of bits across adjacent halfwords. Processing
// the two halves separately avoids 64-bit shifts on the 32-bit C3.
static inline uint32_t columns(const uint8_t *p)
{
    uint32_t v = ((uint32_t)p[0] << 24) | ((uint32_t)p[STRIDE] << 16)
        | ((uint32_t)p[2 * STRIDE] << 8) | p[3 * STRIDE];
    uint32_t flip = (v ^ (v >> 7)) & 0x00aa00aa;
    v ^= flip ^ (flip << 7);
    flip = (v ^ (v >> 14)) & 0x0000cccc;
    return v ^ flip ^ (flip << 14);
}

static void rotate(const uint8_t *src, uint8_t *dest, unsigned pitch)
{
    for (unsigned i = 0; i < pitch; ++i) {
        const uint8_t *tile = src + i * STRIDE * 8;
        uint32_t top = columns(tile), bottom = columns(tile + STRIDE * 4);
        uint32_t first = ((top & 0x0f0f0f0f) << 4) | (bottom & 0x0f0f0f0f);
        uint32_t last = (top & 0xf0f0f0f0) | ((bottom >> 4) & 0x0f0f0f0f);
        for (unsigned j = 0; j < 4; ++j) {
            dest[j * pitch + i] = first >> (8 * j);
            dest[(j + 4) * pitch + i] = last >> (8 * j);
        }
    }
}

static esp_err_t write_plane(uint8_t plane, const uint8_t *page, Window w)
{
    static DMA_ATTR uint8_t stripe[16 * PANEL_ROW_BYTES];
    const unsigned s0 = w.y0 * 8, s1 = w.y1 * 8 - 1;
    const unsigned g0 = w.x1 * 8 - 1, g1 = w.x0 * 8;
    const unsigned pitch = w.y1 - w.y0;
    // Program both bounds and counters even for an isolated edge tile.
    COMMAND(0x11, 0x01);
    COMMAND(0x44, s0 & 0xff, s0 >> 8, s1 & 0xff, s1 >> 8);
    COMMAND(0x45, g0 & 0xff, g0 >> 8, g1 & 0xff, g1 >> 8);
    COMMAND(0x4e, s0 & 0xff, s0 >> 8);
    COMMAND(0x4f, g0 & 0xff, g0 >> 8);
    COMMAND(plane);
    unsigned used = 0;
    for (unsigned x = w.x1; x > w.x0; --x) {
        rotate(page + s0 * STRIDE + x - 1, stripe + used, pitch);
        used += pitch * 8;
        if (x > w.x0 + 1 && used + pitch * 8 <= sizeof stripe) continue;
        ESP_RETURN_ON_ERROR(send_bytes(1, stripe, used), TAG, "pixel rows");
        used = 0;
    }
    return ESP_OK;
}

// A display activation compares the whole panel, not just the SPI window.
// Outside the last change both RAMs match. Inside it the old/new planes
// may have exchanged roles, so restore RED there and cover that region
// in BW too. Prefer separate writes if combining would bridge a wide gap.
static esp_err_t transfer(const uint8_t *page, const uint8_t *shown, Window now,
                          Window last, unsigned *bytes)
{
    Window bw = now;
    *bytes = bytes_in(last);
    if (*bytes) {
        if (last.x0 < bw.x0) bw.x0 = last.x0;
        if (last.y0 < bw.y0) bw.y0 = last.y0;
        if (last.x1 > bw.x1) bw.x1 = last.x1;
        if (last.y1 > bw.y1) bw.y1 = last.y1;
        if (bytes_in(bw) > bytes_in(now) + bytes_in(last) + 256) {
            ESP_RETURN_ON_ERROR(write_plane(0x24, page, last), TAG, "previous window");
            *bytes += bytes_in(last);
            bw = now;
        }
    }
    ESP_RETURN_ON_ERROR(write_plane(0x24, page, bw), TAG, "new image");
    *bytes += bytes_in(bw);
    if (bytes_in(last)) {
        ESP_RETURN_ON_ERROR(write_plane(0x26, shown, last), TAG, "reference");
    }
    return ESP_OK;
}

// A burst is scoped to a single call. There is no powered idle state or
// timer task. A second frame is allowed only while its source is ready.
typedef struct {
    bool powered, full;
    unsigned bytes;
#ifdef FOLIOINK_X4_DEBUG
    unsigned transfer_us, refresh_us, powerdown_us;
#endif
} Update;

static esp_err_t power_down(Update *u)
{
    if (!u->powered) return ESP_OK;
    u->powered = false;
#ifdef FOLIOINK_X4_DEBUG
    int64_t start = esp_timer_get_time();
#endif
    COMMAND(0x3c, 0x80);
    COMMAND(0x22, 0x03);
    COMMAND(0x20);
    ESP_RETURN_ON_ERROR(wait_idle(2000), TAG, "power down");
#ifdef FOLIOINK_X4_DEBUG
    u->powerdown_us += (unsigned)(esp_timer_get_time() - start);
#endif
    return ESP_OK;
}

static esp_err_t draw_one(Update *u, const uint8_t *page, uint8_t interval, bool fast)
{
    // Only a completed update can serve as the reference for the next one.
    // Compare every byte, including the very first and last portrait columns.
    static uint8_t shown[FRAME_BYTES];
    static Window last;
    static unsigned fast_count;
    static int64_t sample_time;
#ifdef FOLIOINK_X4_DEBUG
    int64_t started = esp_timer_get_time();
#endif
    if (synced && interval && !memcmp(shown, page, FRAME_BYTES)) return ESP_OK;

    uint16_t touched[ROWS] = {0};
    bool full = !synced || (interval == AUTO ? fast_count >= FAST_LIMIT
                                             : fast_count + 1 >= interval);
    Window now = full ? screen : changes(page, shown, touched);
    if (!full && interval == AUTO && needs_clean(touched)) {
        full = true;
        now = screen;
    }
    if (!synced) ESP_RETURN_ON_ERROR(start_panel(), TAG, "panel reset");
    synced = false; // An interrupted transfer requires a reset and a clean frame.

    unsigned bytes;
    ESP_RETURN_ON_ERROR(transfer(page, full ? page : shown, now, full ? screen : last, &bytes),
                        TAG, "transfer");
    u->bytes += bytes;
    u->full = full;
#ifdef FOLIOINK_X4_DEBUG
    u->transfer_us += (unsigned)(esp_timer_get_time() - started);
#endif
    // SSD1677 R22h. Always load the panel's OTP waveform. Only the Fast
    // preference may reuse a recent real internal-sensor measurement. A
    // clean, recovery or expired sample runs the original absolute sequence.
    int64_t activate = esp_timer_get_time();
    bool reuse = fast && !full && activate - sample_time < 60000000;
    if (!reuse) ESP_RETURN_ON_ERROR(power_down(u), TAG, "end burst");
    uint8_t sequence = full ? 0xf7 : !reuse ? 0xfc : u->powered ? 0x1c : 0xdc;
    activate = esp_timer_get_time();
    COMMAND(0x21, full ? 0x40 : 0x00); // Only full updates bypass RED.
    COMMAND(0x3c, 0xc0);
    COMMAND(0x22, sequence);
    COMMAND(0x20);
    // On a BUSY timeout do not interrupt the waveform with SPI commands.
    // The caller will reset the controller before the mandatory full retry.
    u->powered = false;
    ESP_RETURN_ON_ERROR(wait_idle(15000), TAG, "refresh");
    u->powered = !full;
    if (!reuse) sample_time = activate;
#ifdef FOLIOINK_X4_DEBUG
    u->refresh_us += (unsigned)(esp_timer_get_time() - activate);
#endif
    memcpy(shown, page, FRAME_BYTES);
    last = full ? (Window){0} : now;
    if (full) memset(history, 0, sizeof history);
    else count_changes(touched);
    fast_count = full ? 0 : fast_count + 1;
    synced = true;
    return ESP_OK;
}

esp_err_t x4_panel_draw(const uint8_t *page, uint8_t interval, bool fast,
                        bool (*next)(void *), void *context)
{
    int64_t started = esp_timer_get_time();
    Update u = {0};
    esp_err_t err = draw_one(&u, page, interval, fast);
    if (err == ESP_OK && fast && u.powered && next && next(context)) {
        err = draw_one(&u, page, interval, true);
    }
    // Includes a no-op second move and failures during its RAM transfer.
    esp_err_t off = power_down(&u);
    if (err != ESP_OK || off != ESP_OK) {
        synced = false;
        return err != ESP_OK ? err : off;
    }
#ifdef FOLIOINK_X4_DEBUG
    if (u.bytes) {
        ESP_LOGI("x4-panel", "bytes=%u transfer_us=%u refresh_us=%u powerdown_us=%u",
                 u.bytes, u.transfer_us, u.refresh_us, u.powerdown_us);
    }
#endif
    ESP_LOGI(TAG, "%s %u ms", !u.bytes ? "skipped" : u.full ? "full" : "fast",
             (unsigned)((esp_timer_get_time() - started) / 1000));
    return ESP_OK;
}

#ifndef X4_PANEL_HOST_TEST
esp_err_t x4_panel_sleep(void)
{
    synced = false;
    COMMAND(0x10, 0x01);
    vTaskDelay(pdMS_TO_TICKS(20));
    return ESP_OK;
}
#endif
