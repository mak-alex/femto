// SPDX-License-Identifier: MIT
// Dedicated transfer boot. Rust owns the unmounted SD driver for the entire
// session. All TinyUSB callbacks run in folioink_msc_poll(), never in the ISR.
#include <stdbool.h>
#include <stdint.h>
#include <string.h>

#include "esp_attr.h"
#include "esp_mac.h"
#include "esp_pm.h"
#include "esp_private/usb_phy.h"
#include "esp_system.h"
#include "esp_timer.h"
#include "hal/usb_serial_jtag_ll.h"
#include "sdmmc_cmd.h"
#include "tusb.h"

enum {
    WAITING = 0,
    CONNECTED = 1,
    EJECTED = 2,
    DISCONNECTED = 3,
    TIMEOUT = 4,
    IO_ERROR = 5,
    SECTOR_BYTES = 512,
    ATTACH_US = 60000000,
    QUIET_US = 3000000,
};
_Static_assert(CFG_TUD_MSC_EP_BUFSIZE % SECTOR_BYTES == 0, "partial sectors");

// Only esp_restart() may request a transfer boot or a rescan. Clear both
// cookies on first consumption, even on power-on or a watchdog reset.
#define TRANSFER_BOOT 0x55425344U
#define TRANSFER_RESULT 0x4D534300U
static RTC_NOINIT_ATTR volatile uint32_t boot;
static RTC_NOINIT_ATTR volatile uint32_t result;

void folioink_storage_prepare(void) {
    result = 0;
    boot = TRANSFER_BOOT;
}

bool folioink_storage_take(void) {
    const uint32_t request = boot;
    boot = 0;
    return esp_reset_reason() == ESP_RST_SW && request == TRANSFER_BOOT;
}

void folioink_storage_finish(int32_t status) {
    boot = 0;
    result = status > 0 && status <= 255 ? TRANSFER_RESULT | (uint32_t)status : 0;
}

int32_t folioink_storage_result(void) {
    const uint32_t value = result;
    result = 0;
    return esp_reset_reason() == ESP_RST_SW && (value & ~255U) == TRANSFER_RESULT
        ? (int32_t)(value & 255U) : 0;
}

static struct {
    sdmmc_card_t *card;
    usb_phy_handle_t phy;
    esp_pm_lock_handle_t awake;
    int32_t status;
    int64_t attach_deadline;
    int64_t busy_until;
    bool removal_prevented;
    bool eject_pending;
    bool eject_csw;
    bool failed;
} disk;

// Same development VID/PID as TinyUSB's MSC-only device example.
static const tusb_desc_device_t device = {
    .bLength = sizeof(tusb_desc_device_t),
    .bDescriptorType = TUSB_DESC_DEVICE,
    .bcdUSB = 0x0200,
    .bMaxPacketSize0 = CFG_TUD_ENDPOINT0_SIZE,
    .idVendor = 0xcafe,
    .idProduct = 0x4002,
    .bcdDevice = 0x0100,
    .iManufacturer = 1,
    .iProduct = 2,
    .iSerialNumber = 3,
    .bNumConfigurations = 1,
};
static const uint8_t configuration[] = {
    TUD_CONFIG_DESCRIPTOR(1, 1, 0, TUD_CONFIG_DESC_LEN + TUD_MSC_DESC_LEN, 0, 500),
    TUD_MSC_DESCRIPTOR(0, 0, 0x01, 0x81, 64),
};
static char serial[13];

const uint8_t *tud_descriptor_device_cb(void) {
    return (const uint8_t *)&device;
}

const uint8_t *tud_descriptor_configuration_cb(uint8_t index) {
    return index == 0 ? configuration : NULL;
}

const uint16_t *tud_descriptor_string_cb(uint8_t index, uint16_t langid) {
    (void)langid;
    static const char *const strings[] = {NULL, "FolioInk", "Picco SD", serial};
    static uint16_t desc[16];
    size_t count;
    if (index == 0) {
        desc[1] = 0x0409;
        count = 1;
    } else {
        if (index >= sizeof(strings) / sizeof(strings[0])) return NULL;
        count = strnlen(strings[index], sizeof(desc) / sizeof(desc[0]) - 1);
        for (size_t i = 0; i < count; ++i) desc[i + 1] = strings[index][i];
    }
    desc[0] = (TUSB_DESC_STRING << 8) | (uint16_t)(2 * (count + 1));
    return desc;
}

void tud_mount_cb(void) {
    if (disk.status == WAITING) disk.status = CONNECTED;
    // A bus reset loses the old endpoints and their outstanding CSWs.
    // Clear the previous host's lock, but never undo a committed eject.
    disk.attach_deadline = 0;
    disk.removal_prevented = false;
    disk.eject_csw = false;
}

void tud_umount_cb(void) {
    if (disk.status == CONNECTED) disk.status = DISCONNECTED;
}

void tud_msc_inquiry_cb(uint8_t lun, uint8_t vendor[8], uint8_t product[16], uint8_t rev[4]) {
    (void)lun;
    memcpy(vendor, "FolioInk", 8);
    memcpy(product, "Picco microSD   ", 16);
    memcpy(rev, "1.00", 4);
}

bool tud_msc_test_unit_ready_cb(uint8_t lun) {
    if (lun != 0 || disk.status != CONNECTED || disk.eject_pending || disk.failed) {
        tud_msc_set_sense(lun, SCSI_SENSE_NOT_READY, 0x3a, 0x00);
        return false;
    }
    return true;
}

void tud_msc_capacity_cb(uint8_t lun, uint32_t *count, uint16_t *size) {
    *size = SECTOR_BYTES;
    *count = tud_msc_test_unit_ready_cb(lun) ? (uint32_t)disk.card->csd.capacity : 0;
}

static bool check_io(esp_err_t err, uint8_t asc) {
    disk.busy_until = esp_timer_get_time() + QUIET_US;
    if (err == ESP_OK) return true;
    // Reject all subsequent I/O. Allow TinyUSB to send the failed command's
    // status before leaving the transfer mode, even if the host stops polling.
    disk.failed = true;
    tud_msc_set_sense(0, SCSI_SENSE_MEDIUM_ERROR, asc, 0);
    return false;
}

static int32_t transfer(uint8_t lun, uint32_t lba, uint32_t offset, void *buf,
                        uint32_t len, bool write) {
    if (!tud_msc_test_unit_ready_cb(lun)) return TUD_MSC_RET_ERROR;
    const uint32_t capacity = disk.card->csd.capacity;
    const uint32_t sectors = len / SECTOR_BYTES;
    if (offset || !len || len % SECTOR_BYTES || len > CFG_TUD_MSC_EP_BUFSIZE ||
        lba >= capacity || sectors > capacity - lba) {
        tud_msc_set_sense(lun, SCSI_SENSE_ILLEGAL_REQUEST, 0x21, 0x00);
        return TUD_MSC_RET_ERROR;
    }
    // sdmmc_write_sectors completes synchronously. No FAT cache, delayed
    // writes or second SD client can outlive a successful USB write.
    esp_err_t err = write ? sdmmc_write_sectors(disk.card, buf, lba, sectors)
                          : sdmmc_read_sectors(disk.card, buf, lba, sectors);
    return check_io(err, write ? 0x0c : 0x11) ? (int32_t)len : TUD_MSC_RET_ERROR;
}

int32_t tud_msc_write10_cb(uint8_t lun, uint32_t lba, uint32_t offset, uint8_t *buf, uint32_t len) {
    return transfer(lun, lba, offset, buf, len, true);
}

int32_t tud_msc_read10_cb(uint8_t lun, uint32_t lba, uint32_t offset, void *buf, uint32_t len) {
    return transfer(lun, lba, offset, buf, len, false);
}

bool tud_msc_prevent_allow_medium_removal_cb(uint8_t lun, uint8_t prevent, uint8_t control) {
    (void)control;
    if (!tud_msc_test_unit_ready_cb(lun)) return false;
    disk.removal_prevented = (prevent & 1) != 0;
    return true;
}

bool tud_msc_start_stop_cb(uint8_t lun, uint8_t power, bool start, bool load_eject) {
    (void)power;
    // A failed retry after a bulk-only reset also has a CSW completion.
    disk.eject_csw = false;
    if (!tud_msc_test_unit_ready_cb(lun)) return false;
    if (start || !load_eject) return true;
    if (disk.removal_prevented) {
        tud_msc_set_sense(lun, SCSI_SENSE_ILLEGAL_REQUEST, 0x53, 0x02);
        return false;
    }
    disk.eject_pending = check_io(sdmmc_get_status(disk.card), 0x0c);
    disk.eject_csw = disk.eject_pending;
    return disk.eject_pending;
}

int32_t tud_msc_scsi_cb(uint8_t lun, const uint8_t cmd[16], void *buf, uint16_t size) {
    (void)buf;
    (void)size;
    if (!tud_msc_test_unit_ready_cb(lun)) return TUD_MSC_RET_ERROR;
    if (cmd[0] == 0x35) { // SYNCHRONIZE CACHE (10)
        return check_io(sdmmc_get_status(disk.card), 0x0c) ? 0 : TUD_MSC_RET_ERROR;
    }
    tud_msc_set_sense(lun, SCSI_SENSE_ILLEGAL_REQUEST, 0x20, 0);
    return TUD_MSC_RET_ERROR;
}

void tud_msc_scsi_complete_cb(uint8_t lun, const uint8_t cmd[16]) {
    // TinyUSB calls this only after the IN transaction carrying the CSW.
    if (lun == 0 && cmd[0] == SCSI_CMD_START_STOP_UNIT && disk.eject_csw) {
        disk.status = EJECTED;
    }
}

bool folioink_msc_busy(void) {
    return disk.eject_pending || disk.removal_prevented || esp_timer_get_time() < disk.busy_until;
}

void folioink_msc_stop(void) {
    if (!disk.card) return;
    if (tud_inited()) tud_deinit(0);
    if (disk.phy) {
        // Keep the D+ pull-up down long enough to force a fresh enumeration.
        vTaskDelay(pdMS_TO_TICKS(150));
        usb_del_phy(disk.phy);
    }
    // On S3 the RTC PHY mux can survive a software reset. Explicitly give
    // the internal PHY back to the built-in Serial/JTAG controller.
    usb_serial_jtag_ll_phy_enable_external(false);
    usb_serial_jtag_ll_phy_enable_pad(true);
    esp_pm_lock_release(disk.awake);
    esp_pm_lock_delete(disk.awake);
    memset(&disk, 0, sizeof(disk));
}

int32_t folioink_msc_start(sdmmc_card_t *card) {
    if (disk.card || tud_inited()) return ESP_ERR_INVALID_STATE;
    if (!card || !card->is_mem || card->csd.capacity <= 0 ||
        card->csd.sector_size != SECTOR_BYTES) return ESP_ERR_INVALID_ARG;
    uint8_t mac[6];
    esp_err_t err = esp_efuse_mac_get_default(mac);
    if (err != ESP_OK) return err;
    for (size_t i = 0; i < sizeof(mac); ++i) {
        static const char digits[] = "0123456789ABCDEF";
        serial[2 * i] = digits[mac[i] >> 4];
        serial[2 * i + 1] = digits[mac[i] & 15];
    }
    err = esp_pm_lock_create(ESP_PM_NO_LIGHT_SLEEP, 0, "msc", &disk.awake);
    if (err != ESP_OK) return err;
    err = esp_pm_lock_acquire(disk.awake);
    if (err != ESP_OK) {
        esp_pm_lock_delete(disk.awake);
        return err;
    }
    disk.card = card;
    usb_serial_jtag_ll_phy_enable_pad(false);
    vTaskDelay(pdMS_TO_TICKS(150));
    const usb_phy_config_t conf = {
        .controller = USB_PHY_CTRL_OTG,
        .target = USB_PHY_TARGET_INT,
        .otg_mode = USB_OTG_MODE_DEVICE,
        .otg_speed = USB_PHY_SPEED_FULL,
    };
    err = usb_new_phy(&conf, &disk.phy);
    if (err == ESP_OK && !tusb_init()) err = ESP_FAIL;
    if (err != ESP_OK) {
        folioink_msc_stop();
        return err;
    }
    disk.attach_deadline = esp_timer_get_time() + ATTACH_US;
    return ESP_OK;
}

int32_t folioink_msc_poll(void) {
    if (!disk.card) return IO_ERROR;
    tud_task_ext(10, false);
    const int64_t now = esp_timer_get_time();
    if (disk.failed && now >= disk.busy_until) return IO_ERROR;
    if (disk.status == WAITING && now >= disk.attach_deadline) return TIMEOUT;
    if (disk.status == CONNECTED) {
        // After a successful card sync, all new I/O is refused, so no
        // request can extend busy_until. A lost CSW is a disconnect, not
        // a confirmed eject. Never time out an idle configured host.
        if (disk.eject_pending && now >= disk.busy_until) return DISCONNECTED;
        if (!tud_mounted()) {
            if (!disk.attach_deadline) disk.attach_deadline = now + ATTACH_US;
            if (now >= disk.attach_deadline) return DISCONNECTED;
        }
    }
    return disk.status;
}
