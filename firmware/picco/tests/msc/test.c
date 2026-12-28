// SPDX-License-Identifier: MIT
// Emulate the SD, USB peripheral and software resets. All descriptors,
// transfers, SCSI command handling and status notifications run the firmware.
#include <assert.h>
#include <stdio.h>
#include <string.h>
#include "tusb.h"
#include "device/dcd.h"

#define RTC_NOINIT_ATTR
#define pdMS_TO_TICKS(ms) (ms)
typedef int esp_err_t;
typedef void *esp_pm_lock_handle_t;
typedef void *usb_phy_handle_t;
typedef struct { int controller, target, otg_mode, otg_speed; } usb_phy_config_t;
typedef struct { bool is_mem; struct { int capacity, sector_size; } csd; } sdmmc_card_t;
enum {
    ESP_OK, ESP_FAIL, ESP_ERR_INVALID_STATE, ESP_ERR_INVALID_ARG, ESP_RST_SW, ESP_PM_NO_LIGHT_SLEEP,
    USB_PHY_CTRL_OTG, USB_PHY_TARGET_INT, USB_OTG_MODE_DEVICE, USB_PHY_SPEED_FULL
};

static int reason;
static int64_t now;
static bool serial_enabled = true;
static bool io_fault;
static uint8_t sd[16 * 512];
static sdmmc_card_t card = { true, {16, 512} };

static int esp_reset_reason(void) { return reason; }
static int64_t esp_timer_get_time(void) { return now; }
static void vTaskDelay(int ms) { now += ms * 1000; }
static int esp_efuse_mac_get_default(uint8_t *mac) { memset(mac, 0xab, 6); return ESP_OK; }
static int esp_pm_lock_create(int type, int arg, const char *name, void **handle) { return ESP_OK; }
static int esp_pm_lock_acquire(void *handle) { return ESP_OK; }
static void esp_pm_lock_release(void *handle) {}
static void esp_pm_lock_delete(void *handle) {}
static int usb_new_phy(const usb_phy_config_t *cfg, void **phy) { *phy = sd; return ESP_OK; }
static void usb_del_phy(void *phy) {}
static void usb_serial_jtag_ll_phy_enable_external(bool external) { assert(!external); }
static void usb_serial_jtag_ll_phy_enable_pad(bool enabled) { serial_enabled = enabled; }
static int sdmmc_get_status(sdmmc_card_t *c) { return io_fault ? ESP_FAIL : ESP_OK; }
static int sdmmc_write_sectors(sdmmc_card_t *c, const void *src, size_t lba, size_t n) {
    assert(c == &card && lba + n <= 16);
    if (io_fault) return ESP_FAIL;
    memcpy(sd + lba * 512, src, n * 512);
    return ESP_OK;
}
static int sdmmc_read_sectors(sdmmc_card_t *c, void *dst, size_t lba, size_t n) {
    assert(c == &card && lba + n <= 16);
    memcpy(dst, sd + lba * 512, n * 512);
    return ESP_OK;
}

#include "../../components/folioink_msc/folioink_msc.c"

static uint8_t *data[256];
static uint16_t bytes[256];
uint32_t tusb_time_millis_api(void) { return now / 1000; }
bool dcd_init(uint8_t p, const tusb_rhport_init_t *init) { return true; }
void dcd_int_handler(uint8_t p) {}
void dcd_int_enable(uint8_t p) {}
void dcd_int_disable(uint8_t p) {}
void dcd_set_address(uint8_t p, uint8_t addr) {}
void dcd_remote_wakeup(uint8_t p) {}
void dcd_sof_enable(uint8_t p, bool en) {}
bool dcd_edpt_open(uint8_t p, const tusb_desc_endpoint_t *desc) { return true; }
void dcd_edpt_close_all(uint8_t p) {}
void dcd_edpt_close(uint8_t p, uint8_t ep) {}
void dcd_edpt_stall(uint8_t p, uint8_t ep) { assert(io_fault && ep == 1); }
void dcd_edpt_clear_stall(uint8_t p, uint8_t ep) {}
bool dcd_edpt_xfer(uint8_t p, uint8_t ep, uint8_t *buf, uint16_t n) {
    data[ep] = buf;
    bytes[ep] = n;
    return true;
}

static int complete(uint8_t ep) {
    dcd_event_xfer_complete(0, ep, bytes[ep], XFER_RESULT_SUCCESS, false);
    return folioink_msc_poll();
}

static void configure_host(void) {
    tusb_control_request_t cfg = {.bRequest = TUSB_REQ_SET_CONFIGURATION, .wValue = 1};
    dcd_event_setup_received(0, (uint8_t *)&cfg, false);
    assert(folioink_msc_poll() == CONNECTED);
    assert(complete(0x80) == CONNECTED);
}

static void connect_host(void) {
    assert(folioink_msc_start(&card) == ESP_OK && !serial_enabled);
    assert(folioink_msc_start(&card) == ESP_ERR_INVALID_STATE);
    dcd_event_bus_reset(0, TUSB_SPEED_FULL, false);
    assert(folioink_msc_poll() == WAITING);
    configure_host();
    now += 2 * ATTACH_US;
    assert(folioink_msc_poll() == CONNECTED);
}

static void command(uint8_t code, uint8_t flags, uint8_t sectors) {
    msc_cbw_t cbw = {
        .signature = MSC_CBW_SIGNATURE, .tag = 7, .cmd_len = sectors || code == 0x35 ? 10 : 6,
        .total_bytes = sectors * 512, .dir = code == SCSI_CMD_READ_10 ? 0x80 : 0,
        .command = {code, 0, 0, 0, flags, sectors ? 1 : 0, 0, 0, sectors},
    };
    if (code == SCSI_CMD_REQUEST_SENSE) {
        cbw.dir = 0x80;
        cbw.total_bytes = flags;
    } else if (code == SCSI_CMD_READ_CAPACITY_10) {
        cbw.dir = 0x80;
        cbw.cmd_len = 10;
        cbw.total_bytes = 8;
    }
    assert(bytes[1] == sizeof(cbw));
    memcpy(data[1], &cbw, sizeof(cbw));
    assert(complete(1) == CONNECTED);
}

static void status(uint8_t expected, int after_ack) {
    assert(bytes[0x81] == sizeof(msc_csw_t));
    msc_csw_t csw;
    memcpy(&csw, data[0x81], sizeof(csw));
    assert(csw.signature == MSC_CSW_SIGNATURE && csw.tag == 7 && csw.status == expected);
    assert(folioink_msc_poll() == CONNECTED);
    assert(complete(0x81) == after_ack);
}

int main(void) {
    folioink_storage_prepare();
    assert(!folioink_storage_take()); // power-on
    reason = ESP_RST_SW;
    assert(!folioink_storage_take());
    folioink_storage_prepare();
    assert(folioink_storage_take() && !folioink_storage_take());
    folioink_storage_finish(EJECTED);
    assert(folioink_storage_result() == EJECTED && !folioink_storage_result());

    assert(folioink_msc_start(NULL) == ESP_ERR_INVALID_ARG);
    sdmmc_card_t invalid = {true, {16, 4096}};
    assert(folioink_msc_start(&invalid) == ESP_ERR_INVALID_ARG && serial_enabled);
    assert(folioink_msc_start(&card) == ESP_OK);
    now += ATTACH_US;
    assert(folioink_msc_poll() == TIMEOUT);
    folioink_msc_stop();
    assert(serial_enabled);

    connect_host();
    command(SCSI_CMD_TEST_UNIT_READY, 0, 0);
    status(MSC_CSW_STATUS_PASSED, CONNECTED);
    command(SCSI_CMD_READ_CAPACITY_10, 0, 0);
    const uint8_t capacity[] = {0, 0, 0, 15, 0, 0, 2, 0};
    assert(bytes[0x81] == sizeof(capacity) && !memcmp(data[0x81], capacity, sizeof(capacity)));
    assert(complete(0x81) == CONNECTED);
    status(MSC_CSW_STATUS_PASSED, CONNECTED);
    command(SCSI_CMD_WRITE_10, 0, 9);
    assert(bytes[1] == 4096);
    memset(data[1], 0x42, bytes[1]);
    assert(complete(1) == CONNECTED && bytes[1] == 512);
    memset(data[1], 0x43, bytes[1]);
    assert(complete(1) == CONNECTED);
    status(MSC_CSW_STATUS_PASSED, CONNECTED);
    assert(sd[511] == 0 && sd[512] == 0x42 && sd[9 * 512] == 0x43 && sd[10 * 512] == 0);
    command(SCSI_CMD_READ_10, 0, 9);
    assert(bytes[0x81] == 4096 && !memcmp(data[0x81], sd + 512, 4096));
    assert(complete(0x81) == CONNECTED);
    assert(bytes[0x81] == 512 && !memcmp(data[0x81], sd + 9 * 512, 512));
    assert(complete(0x81) == CONNECTED);
    status(MSC_CSW_STATUS_PASSED, CONNECTED);
    assert(folioink_msc_busy());
    now += QUIET_US;
    assert(!folioink_msc_busy());
    assert(tud_msc_write10_cb(0, UINT32_MAX, 0, sd, 512) < 0);
    assert(tud_msc_write10_cb(0, 15, 0, sd, 1024) < 0);
    assert(tud_msc_write10_cb(0, 0, 0, sd, 511) < 0);
    command(SCSI_CMD_PREVENT_ALLOW_MEDIUM_REMOVAL, 1, 0);
    status(MSC_CSW_STATUS_PASSED, CONNECTED);
    assert(folioink_msc_busy());
    command(SCSI_CMD_START_STOP_UNIT, 2, 0);
    status(MSC_CSW_STATUS_FAILED, CONNECTED);
    command(SCSI_CMD_REQUEST_SENSE, 18, 0);
    assert(bytes[0x81] == 18 && data[0x81][12] == 0x53 && data[0x81][13] == 2);
    assert(complete(0x81) == CONNECTED);
    status(MSC_CSW_STATUS_PASSED, CONNECTED);
    command(SCSI_CMD_PREVENT_ALLOW_MEDIUM_REMOVAL, 0, 0);
    status(MSC_CSW_STATUS_PASSED, CONNECTED);
    command(0x35, 0, 0);
    status(MSC_CSW_STATUS_PASSED, CONNECTED);
    command(SCSI_CMD_START_STOP_UNIT, 2, 0);
    assert(!tud_msc_test_unit_ready_cb(0));
    status(MSC_CSW_STATUS_PASSED, EJECTED);
    folioink_msc_stop();

    // Losing the status packet must neither reopen the card after a USB
    // reset nor leave the transfer boot waiting indefinitely for the host.
    connect_host();
    command(SCSI_CMD_START_STOP_UNIT, 2, 0);
    assert(bytes[0x81] == sizeof(msc_csw_t));
    now += QUIET_US - 1;
    dcd_event_bus_reset(0, TUSB_SPEED_FULL, false);
    assert(folioink_msc_poll() == CONNECTED);
    configure_host();
    assert(folioink_msc_busy() && !tud_msc_test_unit_ready_cb(0));
    uint8_t buf[512] = {0};
    assert(tud_msc_write10_cb(0, 1, 0, buf, sizeof(buf)) < 0 && sd[512] == 0x42);
    assert(tud_msc_read10_cb(0, 1, 0, buf, sizeof(buf)) < 0 && buf[0] == 0);
    now++;
    assert(folioink_msc_poll() == DISCONNECTED);
    folioink_msc_stop();

    // A retry after the reset receives a failed CSW. Its ACK must not be
    // confused with the original command's successful CSW.
    connect_host();
    command(SCSI_CMD_START_STOP_UNIT, 2, 0);
    dcd_event_bus_reset(0, TUSB_SPEED_FULL, false);
    configure_host();
    command(SCSI_CMD_START_STOP_UNIT, 2, 0);
    status(MSC_CSW_STATUS_FAILED, CONNECTED);
    now += QUIET_US;
    assert(folioink_msc_poll() == DISCONNECTED);
    folioink_msc_stop();

    // The host can also vanish without sending a reset.
    connect_host();
    command(SCSI_CMD_START_STOP_UNIT, 2, 0);
    now += QUIET_US;
    assert(folioink_msc_poll() == DISCONNECTED);
    folioink_msc_stop();

    // A new USB configuration supersedes the old removal lock. Without
    // a replacement configuration, end the abandoned session after a minute.
    connect_host();
    command(SCSI_CMD_PREVENT_ALLOW_MEDIUM_REMOVAL, 1, 0);
    status(MSC_CSW_STATUS_PASSED, CONNECTED);
    dcd_event_bus_reset(0, TUSB_SPEED_FULL, false);
    configure_host();
    assert(!folioink_msc_busy() && tud_msc_test_unit_ready_cb(0));
    command(SCSI_CMD_PREVENT_ALLOW_MEDIUM_REMOVAL, 1, 0);
    status(MSC_CSW_STATUS_PASSED, CONNECTED);
    dcd_event_bus_reset(0, TUSB_SPEED_FULL, false);
    assert(folioink_msc_poll() == CONNECTED);
    now += ATTACH_US;
    assert(folioink_msc_poll() == DISCONNECTED);
    folioink_msc_stop();

    connect_host();
    dcd_event_bus_signal(0, DCD_EVENT_SUSPEND, false);
    assert(folioink_msc_poll() == CONNECTED);
    dcd_event_bus_signal(0, DCD_EVENT_UNPLUGGED, false);
    assert(folioink_msc_poll() == DISCONNECTED);
    folioink_msc_stop();

    connect_host();
    io_fault = true;
    command(SCSI_CMD_START_STOP_UNIT, 2, 0);
    status(MSC_CSW_STATUS_FAILED, CONNECTED);
    now += QUIET_US;
    assert(folioink_msc_poll() == IO_ERROR);
    folioink_msc_stop();

    connect_host();
    command(SCSI_CMD_WRITE_10, 0, 1);
    assert(complete(1) == CONNECTED);
    status(MSC_CSW_STATUS_FAILED, CONNECTED);
    assert(!tud_msc_test_unit_ready_cb(0));
    now += QUIET_US;
    assert(folioink_msc_poll() == IO_ERROR);
    folioink_msc_stop();
    assert(serial_enabled);
    puts("Picco MSC host tests passed");
}
