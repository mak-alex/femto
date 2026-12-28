#include "x4.h"
#include "esp_adc/adc_oneshot.h"
#include "esp_adc/adc_cali.h"
#include "esp_adc/adc_cali_scheme.h"
#include "esp_check.h"
#include "esp_timer.h"
#include "freertos/task.h"

static const char *TAG = "x4-input";
static adc_oneshot_unit_handle_t adc;
static adc_cali_handle_t battery_calibration;
static TaskHandle_t input;

static int sample(adc_channel_t channel)
{
    int value = -1;
    return adc_oneshot_read(adc, channel, &value) == ESP_OK ? value : -1;
}

// GPIO0 has a 2:1 divider on the original X4. Use eFuse-backed curve
// calibration or show no reading. No voltage-to-percent estimate or charger
// status is exported. The reader task is the only caller of this function.
uint16_t x4_battery_mv(void)
{
    if (!battery_calibration) return 0;
    int sum = 0;
    for (int i = 0; i < 8; ++i) {
        int raw = sample(ADC_CHANNEL_0);
        if (raw < 0) return 0;
        sum += raw;
    }
    int mv = 0;
    if (adc_cali_raw_to_voltage(battery_calibration, sum / 8, &mv) != ESP_OK ||
        mv < 1400 || mv > 2200) return 0;
    return (uint16_t)(mv * 2);
}

static void input_task(void *arg)
{
    QueueHandle_t queue = arg;
    // Do not queue actions while the first frame is being prepared.
    // x4_sample also requires a stable release before accepting a press.
    ulTaskNotifyTake(pdTRUE, portMAX_DELAY);
    x4_buttons_t buttons = {.changed_ms = esp_timer_get_time() / 1000};
    for (;;) {
        int front = sample(ADC_CHANNEL_1);
        int side = sample(ADC_CHANNEL_2);
        x4_key_t raw = x4_decode(front, side, !gpio_get_level(PIN_POWER));
        x4_key_t previous = buttons.stable;
        x4_key_t key = x4_sample(&buttons, raw, esp_timer_get_time() / 1000);
        // One reading per debounced press, including an unrecognized ladder
        // value (KEY_INVALID). A held key and its release stay silent.
        if (previous == KEY_NONE && buttons.stable != KEY_NONE) {
            ESP_LOGI(TAG, "front=%d side=%d key=%u", front, side, (unsigned)buttons.stable);
        }
        if (x4_power_event(key)) {
            // A power transition supersedes pending navigation. Stop ADC
            // reads and prevent new actions until the screen is restored.
            xQueueReset(queue);
            if (xQueueSend(queue, &key, 0) == pdTRUE) {
                ulTaskNotifyTake(pdTRUE, portMAX_DELAY);
                buttons = (x4_buttons_t){.changed_ms = esp_timer_get_time() / 1000};
            }
        } else if (key != KEY_NONE) {
            // Never replay a long backlog of actions against a stale screen.
            xQueueSend(queue, &key, 0);
        }
        vTaskDelay(pdMS_TO_TICKS(20));
    }
}

void x4_enable_input(void)
{
    xTaskNotifyGive(input);
}

esp_err_t x4_start_input(QueueHandle_t queue)
{
    adc_oneshot_unit_init_cfg_t unit_config = { .unit_id = ADC_UNIT_1 };
    ESP_RETURN_ON_ERROR(adc_oneshot_new_unit(&unit_config, &adc), TAG, "ADC1");
    adc_oneshot_chan_cfg_t channel_config = {
        .atten = ADC_ATTEN_DB_12, .bitwidth = ADC_BITWIDTH_12,
    };
    ESP_RETURN_ON_ERROR(adc_oneshot_config_channel(adc, ADC_CHANNEL_1, &channel_config),
                        TAG, "front ladder");
    ESP_RETURN_ON_ERROR(adc_oneshot_config_channel(adc, ADC_CHANNEL_2, &channel_config),
                        TAG, "side ladder");
    adc_cali_curve_fitting_config_t battery = {
        .unit_id = ADC_UNIT_1, .chan = ADC_CHANNEL_0, .atten = ADC_ATTEN_DB_12,
        .bitwidth = ADC_BITWIDTH_12,
    };
    if (adc_oneshot_config_channel(adc, ADC_CHANNEL_0, &channel_config) != ESP_OK ||
        adc_cali_create_scheme_curve_fitting(&battery, &battery_calibration) != ESP_OK) {
        battery_calibration = NULL;
        ESP_LOGW(TAG, "battery measurement unavailable");
    }
    return xTaskCreate(input_task, "x4-keys", 3072, queue, 2, &input) == pdPASS
        ? ESP_OK : ESP_ERR_NO_MEM;
}
