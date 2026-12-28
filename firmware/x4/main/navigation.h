// Include after x4.h. The physical input queue has one producer and one
// consumer. USB debug commands never enter it and always get their own frame.
#pragma once

static inline bool x4_direction(x4_key_t key)
{
    return key == KEY_PREV || key == KEY_NEXT || key == KEY_UP || key == KEY_DOWN;
}

// Called once after a differential refresh in Fast mode. No SD access,
// no wait for new keys and no change to the order of non-direction keys.
static inline bool x4_next_focus(void *context)
{
    if (!folioink_x4_can_burst()) return false;
    QueueHandle_t queue = context;
    x4_key_t key;
    // On the single-core C3 prevent the producer's sleep reset between
    // peek and receive. Both operations are nonblocking. Resume before
    // rendering so input sampling continues throughout the draw.
    vTaskSuspendAll();
    bool move = xQueuePeek(queue, &key, 0) == pdTRUE && x4_direction(key)
             && xQueueReceive(queue, &key, 0) == pdTRUE;
    xTaskResumeAll();
    if (move) folioink_x4_key((uint8_t)key);
    return move;
}

// Consume at most one more move, without waiting for a future press.
static inline x4_key_t x4_take_move(QueueHandle_t queue, x4_key_t *first,
                                    bool display_ready, bool remote)
{
    x4_key_t next;
    if (remote || !display_ready || !x4_direction(*first) ||
        !folioink_x4_can_coalesce() || xQueuePeek(queue, &next, 0) != pdTRUE ||
        !x4_direction(next) || xQueueReceive(queue, &next, 0) != pdTRUE) {
        return KEY_NONE;
    }
    // input_task only appends, except when it resets the queue to request
    // sleep. That reset can occur between peek and receive. An empty queue
    // above leaves sleep for our next receive. A delivered sleep wins now.
    if (next == KEY_SLEEP) {
        *first = KEY_SLEEP;
        return KEY_NONE;
    }
    return next;
}
