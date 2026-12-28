#include "x4.h"
#include "esp_adc/adc_oneshot.h"
#include "esp_check.h"
#include "esp_timer.h"
#include "freertos/task.h"

static const char *TAG = "x4-input";
static adc_oneshot_unit_handle_t adc;

static int sample(adc_channel_t channel)
{
    int value = -1;
    return adc_oneshot_read(adc, channel, &value) == ESP_OK ? value : -1;
}

static void input_task(void *arg)
{
    QueueHandle_t queue = arg;
    x4_buttons_t buttons = {0};
    for (;;) {
        int front = sample(ADC_CHANNEL_1);
        int side = sample(ADC_CHANNEL_2);
        x4_key_t raw = x4_decode(front, side, !gpio_get_level(PIN_POWER));
        x4_key_t key = x4_sample(&buttons, raw, esp_timer_get_time() / 1000);
        if (key == KEY_SLEEP) {
            xQueueReset(queue);
            xQueueSend(queue, &key, 0);
        } else if (key != KEY_NONE) {
            // Never replay a long backlog of actions against a stale screen.
            xQueueSend(queue, &key, 0);
        }
        vTaskDelay(pdMS_TO_TICKS(20));
    }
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
    return xTaskCreate(input_task, "x4-keys", 3072, queue, 2, NULL) == pdPASS
        ? ESP_OK : ESP_ERR_NO_MEM;
}
