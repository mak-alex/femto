// Run the board power transitions against a deterministic C3/SD/panel model.
#include <assert.h>
#include <setjmp.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef int esp_err_t;
typedef int sdmmc_card_t;
typedef void *QueueHandle_t;
enum {
    ESP_OK, GPIO_INTR_LOW_LEVEL, ESP_SLEEP_WAKEUP_GPIO, ESP_GPIO_WAKEUP_GPIO_LOW,
    PIN_LATCH = 13, PIN_POWER = 3, PIN_SD_CS = 12, PIN_CS = 21, PIN_RST = 5,
};
#define X4_MOUNT "/sdcard"
#define ESP_RETURN_ON_ERROR(expr, ...) do { int rc = (expr); if (rc) return rc; } while (0)
#define ESP_ERROR_CHECK_WITHOUT_ABORT(expr) ((void)(expr))
#define ESP_LOGI(tag, ...) ((void)(tag))
#define ESP_LOGW(tag, ...) ((void)(tag))

static sdmmc_card_t card;
static jmp_buf powered_off;
enum fault {
    NONE, REPRESSED, DRAW, LATCH, GPIO, WAKE_SOURCE, REJECTED,
    REDRAW, DEEP_WAKE, UNMOUNT,
};
static struct {
    enum fault fault;
    bool off, saved, displayed, panel_asleep, resumed, redrawn;
    bool wake_pin, source, slept, deep_wake, closed, mounted, cut, held;
    unsigned retained;
} state;

static int64_t esp_timer_get_time(void) { return 1; }
static void folioink_x4_standby(bool off)
{
    assert(!state.saved && !state.closed && state.off == off);
    state.saved = true;
}
static bool show_page(int64_t start, QueueHandle_t burst)
{
    assert(start && !burst && state.saved && !state.closed);
    if (state.resumed) {
        assert(!state.redrawn);
        state.redrawn = true;
        return state.fault != REDRAW;
    }
    assert(!state.displayed);
    state.displayed = true;
    return state.fault != DRAW;
}
static int x4_panel_sleep(void)
{
    assert(state.displayed && state.fault != DRAW && !state.panel_asleep);
    state.panel_asleep = true;
    return ESP_OK;
}
static int gpio_get_level(int pin)
{
    assert(pin == PIN_POWER && state.displayed);
    return state.fault != REPRESSED;
}
static int gpio_sleep_sel_dis(int pin)
{
    state.retained |= 1u << pin;
    return pin == PIN_LATCH && state.fault == LATCH;
}
static int gpio_wakeup_enable(int pin, int mode)
{
    assert(!state.off && pin == PIN_POWER && mode == GPIO_INTR_LOW_LEVEL);
    state.wake_pin = state.fault != GPIO;
    return !state.wake_pin;
}
static int esp_sleep_enable_gpio_wakeup(void)
{
    assert(state.wake_pin);
    state.source = state.fault != WAKE_SOURCE;
    return !state.source;
}
static int esp_light_sleep_start(void)
{
    assert(state.source && state.wake_pin && !state.closed && !state.cut);
    assert(state.retained == ((1u << PIN_LATCH) | (1u << PIN_SD_CS) |
                              (1u << PIN_CS) | (1u << PIN_RST)));
    assert(state.panel_asleep || state.fault == DRAW);
    state.slept = state.fault != REJECTED;
    return !state.slept;
}
static int esp_sleep_disable_wakeup_source(int source)
{
    assert(source == ESP_SLEEP_WAKEUP_GPIO && state.source);
    state.source = false;
    return ESP_OK;
}
static int gpio_wakeup_disable(int pin)
{
    assert(pin == PIN_POWER && state.wake_pin);
    state.wake_pin = false;
    return ESP_OK;
}
static void folioink_x4_resume(void)
{
    assert(!state.wake_pin && !state.source && !state.closed && !state.cut);
    assert(!state.resumed && state.displayed);
    state.resumed = true;
}
static int esp_deep_sleep_enable_gpio_wakeup(uint64_t mask, int mode)
{
    assert(state.off && mask == 1ULL << PIN_POWER && mode == ESP_GPIO_WAKEUP_GPIO_LOW);
    state.deep_wake = state.fault != DEEP_WAKE;
    return !state.deep_wake;
}
static void folioink_x4_suspend(void)
{
    assert(state.deep_wake && !state.closed && state.saved && state.displayed);
    state.closed = true;
}
static int esp_vfs_fat_sdcard_unmount(const char *path, sdmmc_card_t *sd)
{
    assert(state.closed && state.mounted && sd == &card && !strcmp(path, X4_MOUNT));
    state.mounted = false;
    return state.fault == UNMOUNT;
}
static int gpio_set_level(int pin, int level)
{
    assert(pin == PIN_LATCH && !level && !state.cut && state.closed && !state.mounted);
    assert(state.panel_asleep || state.fault == DRAW);
    state.cut = true;
    return ESP_OK;
}
static int gpio_hold_en(int pin)
{
    assert(pin == PIN_LATCH && state.cut);
    state.held = true;
    return ESP_OK;
}
static void gpio_deep_sleep_hold_en(void) { assert(state.held); }
static _Noreturn void esp_deep_sleep_start(void)
{
    assert(state.deep_wake && state.held && !state.resumed);
    longjmp(powered_off, 1); // USB kept the MCU powered.
}

#include "../main/power.c"

static void run(bool off, bool mounted, enum fault fault)
{
    memset(&state, 0, sizeof state);
    state.off = off;
    state.mounted = mounted;
    state.fault = fault;
    bool shutdown = off && fault != DEEP_WAKE && fault != REPRESSED;
    if (setjmp(powered_off)) {
        assert(shutdown);
        return;
    }
    bool ready = x4_power_transition(off, mounted ? &card : NULL, show_page);
    assert(!shutdown && state.resumed && state.redrawn && ready == (fault != REDRAW));
    assert(state.mounted == mounted && !state.closed && !state.cut);
    assert(state.slept == (!off && (fault == NONE || fault == DRAW || fault == REDRAW)));
}

int main(void)
{
    for (enum fault f = NONE; f <= REDRAW; ++f) run(false, true, f);
    run(false, false, NONE);
    run(true, false, NONE);
    run(true, true, NONE);
    run(true, true, REPRESSED);
    run(true, true, DRAW);
    run(true, true, DEEP_WAKE);
    run(true, true, UNMOUNT);
    puts("X4 standby, power-off and wake recovery passed");
}
