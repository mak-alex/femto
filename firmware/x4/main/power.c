// Original Xteink X4 (ESP32-C3). Only app_main initiates a transition,
// after the power key has been released and input sampling has stopped.
#ifdef ESP_PLATFORM
#include "x4.h"
#include "esp_check.h"
#include "esp_sleep.h"
#include "esp_timer.h"
#include "esp_vfs_fat.h"
#endif

static const char *TAG = "x4-power";

static esp_err_t sleep_reader(void)
{
    // Keep battery power, both SPI devices deselected and the sleeping
    // panel out of reset. The SD mount and the live reader stay in RAM.
    ESP_RETURN_ON_ERROR(gpio_sleep_sel_dis(PIN_LATCH), TAG, "battery latch");
    ESP_RETURN_ON_ERROR(gpio_sleep_sel_dis(PIN_SD_CS), TAG, "SD select");
    ESP_RETURN_ON_ERROR(gpio_sleep_sel_dis(PIN_CS), TAG, "panel select");
    ESP_RETURN_ON_ERROR(gpio_sleep_sel_dis(PIN_RST), TAG, "panel reset");
    ESP_RETURN_ON_ERROR(gpio_wakeup_enable(PIN_POWER, GPIO_INTR_LOW_LEVEL), TAG, "power key");
    esp_err_t err = esp_sleep_enable_gpio_wakeup();
    if (err == ESP_OK) {
        // Manual light sleep. IDF handles the C3 USB PHY across the sleep
        // boundary. Neither timers nor the debug port are wake sources.
        err = esp_light_sleep_start();
        ESP_ERROR_CHECK_WITHOUT_ABORT(esp_sleep_disable_wakeup_source(ESP_SLEEP_WAKEUP_GPIO));
    }
    ESP_ERROR_CHECK_WITHOUT_ABORT(gpio_wakeup_disable(PIN_POWER));
    return err;
}

static esp_err_t shutdown_reader(sdmmc_card_t *card)
{
    // Check wake capability before closing anything. With USB power the
    // latch alone cannot turn the MCU off, so the next press must boot it.
    ESP_RETURN_ON_ERROR(esp_deep_sleep_enable_gpio_wakeup(
        1ULL << PIN_POWER, ESP_GPIO_WAKEUP_GPIO_LOW), TAG, "power key");
    folioink_x4_suspend();
    if (card) {
        // IDF can release the card even when unregistering the VFS fails.
        // No more filesystem calls until the next boot.
        ESP_ERROR_CHECK_WITHOUT_ABORT(esp_vfs_fat_sdcard_unmount(X4_MOUNT, card));
    }
    // Original X4 GPIO13 controls the battery MOSFET. Release it only
    // after the panel is idle and all SD writes have finished.
    ESP_ERROR_CHECK_WITHOUT_ABORT(gpio_set_level(PIN_LATCH, 0));
    ESP_ERROR_CHECK_WITHOUT_ABORT(gpio_hold_en(PIN_LATCH));
    gpio_deep_sleep_hold_en();
    esp_deep_sleep_start();
}

bool x4_power_transition(bool poweroff, sdmmc_card_t *card,
                         bool (*show_page)(int64_t, QueueHandle_t))
{
    int64_t start = esp_timer_get_time();
    folioink_x4_standby(poweroff);
    // If both draw attempts timed out the panel may still be busy.
    if (show_page(start, NULL)) ESP_ERROR_CHECK_WITHOUT_ABORT(x4_panel_sleep());

    // A second press held through the standby frame means wake now. In
    // particular, don't enter deep sleep with the wake level already set.
    if (gpio_get_level(PIN_POWER)) {
        esp_err_t err = poweroff ? shutdown_reader(card) : sleep_reader();
        if (err != ESP_OK) {
            ESP_LOGW(TAG, "sleep cancelled: %s", esp_err_to_name(err));
        } else {
            ESP_LOGI(TAG, "resumed, wake cause=%d", (int)esp_sleep_get_wakeup_cause());
        }
    }
    // Light sleep, a rejected sleep, and a failed wake setup are all
    // reversible. Sleeping the panel invalidates its differential planes.
    start = esp_timer_get_time();
    folioink_x4_resume();
    return show_page(start, NULL);
}
