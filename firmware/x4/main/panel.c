// SSD1677 Rev 1.0 sections 7–9. Monochrome, full refresh via panel OTP.
// This path intentionally supplies no custom voltage settings or waveforms.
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
    do {
        vTaskDelay(pdMS_TO_TICKS(20));
        if (!gpio_get_level(PIN_BUSY)) return ESP_OK;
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
        .clock_speed_hz = 8 * 1000 * 1000,
        .mode = 0, .spics_io_num = PIN_CS, .queue_size = 1,
    };
    ESP_RETURN_ON_ERROR(spi_bus_add_device(X4_SPI, &config, &panel), TAG, "SPI");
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

esp_err_t x4_panel_start(void)
{
    ESP_RETURN_ON_ERROR(reset_panel(), TAG, "reset");
    COMMAND(0x18, 0x80); // Internal temperature sensor.
    // Original X4, GDEQ0426T82. With SM=0 the SSD1677 splits odd and
    // even gates between the two banks (datasheet §8.1, table 8-2).
    // This glass needs SM=1 so all 480 columns are driven consecutively.
    COMMAND(0x01, (PAGE_WIDTH - 1) & 0xff, (PAGE_WIDTH - 1) >> 8, 0x02);
    COMMAND(0x3c, 0x01);
    return ESP_OK;
}

esp_err_t x4_panel_draw(const uint8_t *page)
{
    // 16 rotated rows at a time, without a second framebuffer.
    enum { ROWS = 16 };
    static DMA_ATTR uint8_t stripe[ROWS * PANEL_ROW_BYTES];
    _Static_assert(PAGE_WIDTH % ROWS == 0, "whole number of stripes");
    // x4_row streams the rightmost portrait column first. The glass
    // connects RAM gate 479 to that column. Count gates DOWN to zero,
    // advancing sources 0..799 within each gate. Reset both the full
    // window and counters before every frame, including after wake.
    enum { SOURCE_END = PAGE_HEIGHT - 1, GATE_START = PAGE_WIDTH - 1 };
    COMMAND(0x11, 0x01);
    COMMAND(0x44, 0, 0, SOURCE_END & 0xff, SOURCE_END >> 8);
    COMMAND(0x45, GATE_START & 0xff, GATE_START >> 8, 0, 0);
    COMMAND(0x4e, 0, 0);
    COMMAND(0x4f, GATE_START & 0xff, GATE_START >> 8);
    COMMAND(0x24);
    for (int y = 0; y < PAGE_WIDTH; y += ROWS) {
        for (int i = 0; i < ROWS; ++i) {
            x4_row(page, y + i, stripe + i * PANEL_ROW_BYTES);
        }
        ESP_RETURN_ON_ERROR(send_bytes(1, stripe, sizeof stripe), TAG, "pixel rows");
    }
    COMMAND(0x21, 0x40); // Bypass the red RAM plane for this monochrome update.
    COMMAND(0x22, 0xf7); // OTP mode 1, temperature compensation, power off after refresh.
    COMMAND(0x20);
    return wait_idle(15000);
}

#ifndef X4_PANEL_HOST_TEST
esp_err_t x4_panel_sleep(void)
{
    COMMAND(0x10, 0x01);
    vTaskDelay(pdMS_TO_TICKS(20));
    return ESP_OK;
}
#endif
