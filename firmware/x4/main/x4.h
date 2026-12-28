#pragma once

#include "logic.h"
#include "esp_err.h"
#include "driver/gpio.h"
#include "driver/spi_master.h"
#include "freertos/FreeRTOS.h"
#include "freertos/queue.h"
#include "sdmmc_cmd.h"

#define PIN_LATCH GPIO_NUM_13
#define PIN_POWER GPIO_NUM_3
#define PIN_SCK   GPIO_NUM_8
#define PIN_MOSI  GPIO_NUM_10
#define PIN_MISO  GPIO_NUM_7
#define PIN_SD_CS GPIO_NUM_12
#define PIN_CS    GPIO_NUM_21
#define PIN_DC    GPIO_NUM_4
#define PIN_RST   GPIO_NUM_5
#define PIN_BUSY  GPIO_NUM_6

#define X4_SPI SPI2_HOST
#define X4_MOUNT "/sdcard"

uint16_t x4_battery_mv(void);
esp_err_t x4_start_input(QueueHandle_t queue);
void x4_enable_input(void);
bool x4_power_transition(bool poweroff, sdmmc_card_t *card,
                         bool (*show_page)(int64_t, QueueHandle_t));
// First draw and recovery initialize the controller. Zero forces a clean
// refresh even if the page is unchanged. 1/5/10/15 clean on changed frame N.
// Auto (255) cleans on a region's tenth change or after 15 fast frames.
// next may render at most one extra in-memory frame without waiting for
// input. The panel is shut down before returning to the main loop.
esp_err_t x4_panel_draw(const uint8_t *page, uint8_t interval, bool fast,
                        bool (*next)(void *), void *context);
esp_err_t x4_panel_sleep(void);
void folioink_books_first_frame(void);

// Rust owns the page contents for the life of the process. All calls are
// synchronous, serialized on app_main, with no input during a Rust call.
extern void folioink_x4_init(uint8_t *frame, bool sd_ready);
extern void folioink_x4_key(uint8_t key);
extern bool folioink_x4_can_coalesce(void);
extern bool folioink_x4_can_burst(void);
extern bool folioink_x4_fast_mode(void);
extern void folioink_x4_move_pair(uint8_t first, uint8_t second);
extern uint8_t folioink_x4_refresh_interval(void);
// Standby saves and draws into the shared frame. Only shutdown closes
// storage. Resume redraws the existing session after light sleep.
extern void folioink_x4_standby(bool poweroff);
extern void folioink_x4_resume(void);
extern void folioink_x4_suspend(void);
