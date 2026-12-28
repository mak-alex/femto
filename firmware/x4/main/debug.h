// Development build only. All callers run on the reader task.
#pragma once
#ifdef ESP_PLATFORM
#include "x4.h"
#else
#include "logic.h"
#endif

bool x4_debug_begin(void);
x4_key_t x4_debug_poll(const uint8_t *page, bool *pair);
void x4_debug_ack(x4_key_t key, bool success);
bool x4_debug_pair(x4_key_t key, bool ready, bool (*show)(int64_t, QueueHandle_t));
