cmake_minimum_required(VERSION 3.16)

# Standalone ESP-IDF application for the original X4 only.
set(COMPONENTS main)
# ESP-IDF reads version.txt for public previews. Keep USB diagnostics distinct.
if(FOLIOINK_X4_DEBUG STREQUAL "1")
    set(PROJECT_VER "x4-dev")
endif()
include($ENV{IDF_PATH}/tools/cmake/project.cmake)
project(folioink-x4)
if(NOT IDF_TARGET STREQUAL "esp32c3")
    message(FATAL_ERROR "Original X4 requires IDF_TARGET=esp32c3")
endif()
