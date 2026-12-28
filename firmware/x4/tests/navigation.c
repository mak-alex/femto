// Run the board's physical-key filter with a deterministic FreeRTOS queue.
#include "logic.h"
#include <assert.h>
#include <stdio.h>

#define pdTRUE 1
typedef struct {
    x4_key_t head;
    bool reset;
    x4_key_t replacement;
    unsigned peeks, receives;
} queue_t, *QueueHandle_t;
static bool allowed, suspended;
static unsigned rendered;
static bool folioink_x4_can_coalesce(void) { return allowed; }
static bool folioink_x4_can_burst(void) { return allowed; }
static void vTaskSuspendAll(void) { assert(!suspended); suspended = true; }
static void xTaskResumeAll(void) { assert(suspended); suspended = false; }
static void folioink_x4_key(uint8_t key)
{
    assert(!suspended && !rendered && key >= KEY_PREV && key <= KEY_DOWN);
    rendered = key;
}

static bool xQueuePeek(QueueHandle_t q, x4_key_t *out, unsigned wait)
{
    q->peeks++;
    assert(wait == 0 && q->peeks == 1);
    *out = q->head;
    return q->head != KEY_NONE;
}

static bool xQueueReceive(QueueHandle_t q, x4_key_t *out, unsigned wait)
{
    q->receives++;
    assert(wait == 0 && q->receives == 1);
    if (q->reset && !suspended) q->head = q->replacement;
    *out = q->head;
    q->head = KEY_NONE;
    return *out != KEY_NONE;
}

#include "navigation.h"

int main(void)
{
    // A queued OK, back or power key must stay in order. No USB, screen
    // recovery, reading, or gameplay command can consume the next key.
    for (unsigned mode = 0; mode <= 3; ++mode) {
        allowed = mode != 1;
        for (x4_key_t a = KEY_NONE; a <= KEY_SHUTDOWN; ++a) {
            for (x4_key_t b = KEY_NONE; b <= KEY_SHUTDOWN; ++b) {
                queue_t q = {.head = b};
                x4_key_t first = a;
                const bool peek = !mode && a >= KEY_PREV && a <= KEY_DOWN;
                const bool take = peek && b >= KEY_PREV && b <= KEY_DOWN;
                x4_key_t next = x4_take_move(&q, &first, mode != 2, mode == 3);
                assert(first == a && next == (take ? b : KEY_NONE));
                assert(q.peeks == peek && q.receives == take);
                assert(q.head == (take ? KEY_NONE : b));
            }
        }
    }

    // input_task preempts the consumer between peek and receive. Either
    // the power request is delivered now, or input_task has yet to enqueue it.
    allowed = true;
    x4_key_t events[] = {KEY_NONE, KEY_SLEEP, KEY_SHUTDOWN};
    for (unsigned i = 0; i < sizeof(events) / sizeof(events[0]); ++i) {
        queue_t q = {.head = KEY_UP, .reset = true, .replacement = events[i]};
        x4_key_t first = KEY_NEXT;
        assert(x4_take_move(&q, &first, true, false) == KEY_NONE);
        assert(first == (events[i] == KEY_NONE ? KEY_NEXT : events[i]));
        assert(q.head == KEY_NONE && q.receives == 1);
    }
    for (unsigned safe = 0; safe <= 1; ++safe) {
        allowed = safe;
        for (x4_key_t key = KEY_NONE; key <= KEY_SHUTDOWN; ++key) {
            queue_t q = {.head = key, .reset = true, .replacement = KEY_SHUTDOWN};
            bool move = safe && key >= KEY_PREV && key <= KEY_DOWN;
            rendered = 0;
            assert(x4_next_focus(&q) == move);
            assert(!suspended && q.peeks == safe && q.receives == move);
            assert(q.head == (move ? KEY_NONE : key));
            assert(rendered == (move ? key : 0));
        }
    }
    puts("X4 navigation queue tests passed");
}
