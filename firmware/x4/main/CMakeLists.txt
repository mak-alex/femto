idf_component_register(
    SRCS "main.c" "input.c" "panel.c" "books.c" "logic.c" "power.c"
    INCLUDE_DIRS "."
    PRIV_REQUIRES esp_driver_gpio esp_driver_spi esp_driver_sdspi esp_adc
                  fatfs sdmmc esp_timer esp_hw_support esp_driver_usb_serial_jtag
    # The reader archive calls back into books.c after libmain is scanned.
    WHOLE_ARCHIVE
)

# Only the explicitly selected debug build includes the USB command parser.
if(FOLIOINK_X4_DEBUG STREQUAL "1")
    target_sources(${COMPONENT_LIB} PRIVATE debug.c)
    target_compile_definitions(${COMPONENT_LIB} PRIVATE FOLIOINK_X4_DEBUG=1)
endif()

set(READER "${CMAKE_CURRENT_SOURCE_DIR}/../reader/target/riscv32imc-unknown-none-elf/release/libfolioink_x4.a")
target_link_libraries(${COMPONENT_LIB} PRIVATE "${READER}")
