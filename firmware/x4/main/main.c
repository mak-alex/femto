// Xteink X4 (original ESP32-C3). The Picco boot and update code is not linked.
#include "x4.h"
#include "driver/sdspi_host.h"
#include "esp_check.h"
#include "esp_sleep.h"
#include "esp_system.h"
#include "esp_timer.h"
#include "esp_vfs_fat.h"
#include "freertos/task.h"
#include "navigation.h"
#include "sdmmc_cmd.h"
#ifdef FOLIOINK_X4_DEBUG
#include "debug.h"
#endif

static const char *TAG = "x4";
static uint8_t page[FRAME_BYTES];
static sdmmc_card_t *card;

static esp_err_t pins_start(void)
{
    // Set output latches before enabling drivers, including after deep sleep.
    gpio_config_t outputs = {
        .pin_bit_mask = (1ULL << PIN_LATCH) | (1ULL << PIN_CS) | (1ULL << PIN_SD_CS),
        .mode = GPIO_MODE_OUTPUT,
    };
    ESP_RETURN_ON_ERROR(gpio_set_level(PIN_LATCH, 1), TAG, "battery latch");
    ESP_RETURN_ON_ERROR(gpio_set_level(PIN_CS, 1), TAG, "display idle");
    ESP_RETURN_ON_ERROR(gpio_set_level(PIN_SD_CS, 1), TAG, "SD idle");
    ESP_RETURN_ON_ERROR(gpio_config(&outputs), TAG, "latch and CS");
    ESP_RETURN_ON_ERROR(gpio_hold_dis(PIN_LATCH), TAG, "release hold");
    gpio_deep_sleep_hold_dis();
    gpio_config_t button = {
        .pin_bit_mask = 1ULL << PIN_POWER, .mode = GPIO_MODE_INPUT,
        .pull_up_en = GPIO_PULLUP_ENABLE,
    };
    return gpio_config(&button);
}

static esp_err_t mount_card(void)
{
    // SD must enter SPI mode before other devices on the bus issue commands.
    sdmmc_host_t host = SDSPI_HOST_DEFAULT();
    host.slot = X4_SPI;
    host.max_freq_khz = 10000;
    sdspi_device_config_t slot = SDSPI_DEVICE_CONFIG_DEFAULT();
    slot.host_id = X4_SPI;
    slot.gpio_cs = PIN_SD_CS;
    esp_vfs_fat_sdmmc_mount_config_t cfg = {
        .format_if_mount_failed = false, .max_files = 4,
    };
    sdmmc_card_t *mounted = NULL;
    esp_err_t err = esp_vfs_fat_sdspi_mount(X4_MOUNT, &host, &slot, &cfg, &mounted);
    if (err == ESP_OK) card = mounted;
    return err;
}

static bool show_page(int64_t action_start, QueueHandle_t burst)
{
    // Time the reader separately from the display. Neither the input queue
    // wait nor sleep time is part of an open/page turn.
    const int64_t draw_start = esp_timer_get_time();
    static bool first = true;
    esp_err_t err = x4_panel_draw(page, folioink_x4_refresh_interval(), folioink_x4_fast_mode(),
                                  burst ? x4_next_focus : NULL, burst);
    if (err != ESP_OK) {
        ESP_LOGW(TAG, "display: %s, retrying full frame", esp_err_to_name(err));
        err = x4_panel_draw(page, 0, false, NULL, NULL);
    }
    const int64_t draw_end = esp_timer_get_time();
    ESP_LOGI("x4-perf", "reader_ms=%u eink_ms=%u stack_min_bytes=%u heap_free_bytes=%u",
             (unsigned)((draw_start - action_start) / 1000),
             (unsigned)((draw_end - draw_start) / 1000),
             (unsigned)uxTaskGetStackHighWaterMark(NULL),
             (unsigned)esp_get_free_heap_size());
    if (err != ESP_OK) {
        ESP_LOGE(TAG, "display retry failed: %s", esp_err_to_name(err));
        return false;
    }
    if (first) {
        first = false;
        ESP_LOGI(TAG, "first frame ready");
        folioink_books_first_frame();
    }
    return true;
}

// No outstanding I/O. The power key is active low and has been released.
static void sleep_reader(bool display_ready)
{
    esp_err_t wake = esp_deep_sleep_enable_gpio_wakeup(
        1ULL << PIN_POWER, ESP_GPIO_WAKEUP_GPIO_LOW);
    if (wake != ESP_OK) {
        ESP_LOGE(TAG, "power key wake unavailable: %s", esp_err_to_name(wake));
        return;
    }
    folioink_x4_suspend();
    if (card) {
        // IDF may free the card even if VFS unregister reports an error.
        // In either case, leave it alone until a fresh mount on wake.
        esp_err_t err = esp_vfs_fat_sdcard_unmount(X4_MOUNT, card);
        if (err != ESP_OK) {
            ESP_LOGE(TAG, "cannot unmount SD for sleep: %s", esp_err_to_name(err));
        }
        card = NULL;
    }
    if (display_ready) ESP_ERROR_CHECK_WITHOUT_ABORT(x4_panel_sleep());
    ESP_ERROR_CHECK(gpio_hold_en(PIN_LATCH));
    gpio_deep_sleep_hold_en();
    esp_deep_sleep_start();
}

void app_main(void)
{
    ESP_ERROR_CHECK(pins_start());
    ESP_LOGI(TAG, "FolioInk X4 starting");
    spi_bus_config_t bus = {
        .sclk_io_num = PIN_SCK, .mosi_io_num = PIN_MOSI, .miso_io_num = PIN_MISO,
        .quadwp_io_num = -1, .quadhd_io_num = -1, .max_transfer_sz = 4096,
    };
    ESP_ERROR_CHECK(spi_bus_initialize(X4_SPI, &bus, SPI_DMA_CH_AUTO));
    esp_err_t sd = mount_card();
    if (sd != ESP_OK) {
        // An absent card must still give the user a readable screen.
        ESP_LOGW(TAG, "SD not mounted: %s", esp_err_to_name(sd));
        gpio_set_direction(PIN_SD_CS, GPIO_MODE_OUTPUT);
        gpio_set_level(PIN_SD_CS, 1);
    }
    if (card) ESP_LOGI(TAG, "SD mounted");
    QueueHandle_t queue = xQueueCreate(2, sizeof(x4_key_t));
    ESP_ERROR_CHECK(queue ? ESP_OK : ESP_ERR_NO_MEM);
    ESP_ERROR_CHECK(x4_start_input(queue));
    int64_t action_start = esp_timer_get_time();
    folioink_x4_init(page, card != NULL);
    bool display_ready = show_page(action_start, NULL);
    // Arm only after the initial frame. Even after a failed retry allow
    // Power and the recovery path below, without replaying startup presses.
    x4_enable_input();
#ifdef FOLIOINK_X4_DEBUG
    const bool debug = x4_debug_begin();
    if (!debug) ESP_LOGW(TAG, "USB debug unavailable");
#endif
    for (;;) {
        x4_key_t key;
        bool remote = false;
#ifdef FOLIOINK_X4_DEBUG
        // USB input is handled on app_main. Physical keys have priority.
        if (xQueueReceive(queue, &key, debug ? pdMS_TO_TICKS(20) : portMAX_DELAY) != pdTRUE) {
            if (!debug) continue;
            bool pair;
            key = x4_debug_poll(page, &pair);
            if (key == KEY_NONE) continue;
            if (pair) {
                display_ready = x4_debug_pair(key, display_ready, show_page);
                continue;
            }
            remote = true;
        }
#else
        if (xQueueReceive(queue, &key, portMAX_DELAY) != pdTRUE) continue;
#endif
        x4_key_t next = x4_take_move(queue, &key, display_ready, remote);
        ESP_LOGI(TAG, "key %u", (unsigned)key);
        if (key == KEY_SLEEP) {
            sleep_reader(display_ready);
        } else {
            // After a failed retry, the next key must recover the pending
            // frame instead of advancing the UI while the screen is stale.
            action_start = esp_timer_get_time();
            const bool applied = display_ready;
            if (next != KEY_NONE) {
                ESP_LOGI(TAG, "queued move %u", (unsigned)next);
                folioink_x4_move_pair((uint8_t)key, (uint8_t)next);
            } else if (applied) {
                folioink_x4_key((uint8_t)key);
            }
            bool burst = applied && !remote && x4_direction(key) && next == KEY_NONE;
            display_ready = show_page(action_start, burst ? queue : NULL);
#ifdef FOLIOINK_X4_DEBUG
            if (remote) x4_debug_ack(key, applied && display_ready);
#endif
        }
    }
}
