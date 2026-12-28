set(tinyusb "${CMAKE_CURRENT_LIST_DIR}/../../../../vendor/tinyusb/src")
idf_component_register(
    SRCS
        "folioink_msc.c"
        "${tinyusb}/tusb.c"
        "${tinyusb}/common/tusb_fifo.c"
        "${tinyusb}/device/usbd.c"
        "${tinyusb}/device/usbd_control.c"
        "${tinyusb}/class/msc/msc_device.c"
        "${tinyusb}/portable/synopsys/dwc2/dwc2_common.c"
        "${tinyusb}/portable/synopsys/dwc2/dcd_dwc2.c"
    PRIV_INCLUDE_DIRS "." "${tinyusb}"
    PRIV_REQUIRES esp_pm esp_timer sdmmc usb
)
