// Development build only. All callers run on the reader task.
#pragma once
#include "logic.h"

bool x4_debug_begin(void);
x4_key_t x4_debug_poll(const uint8_t *page);
void x4_debug_ack(x4_key_t key, bool success);
