idf_component_register(
    SRCS "main.c" "input.c" "panel.c" "books.c" "logic.c"
    INCLUDE_DIRS "."
    PRIV_REQUIRES esp_driver_gpio esp_driver_spi esp_driver_sdspi esp_adc
                  fatfs sdmmc esp_timer esp_hw_support
    # The reader archive calls back into books.c after libmain is scanned.
    WHOLE_ARCHIVE
)

set(READER "${CMAKE_CURRENT_SOURCE_DIR}/../reader/target/riscv32imc-unknown-none-elf/release/libfolioink_x4.a")
target_link_libraries(${COMPONENT_LIB} PRIVATE "${READER}")
