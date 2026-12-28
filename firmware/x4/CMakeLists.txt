cmake_minimum_required(VERSION 3.16)

# Standalone ESP-IDF application for the original X4 only.
set(COMPONENTS main)
set(PROJECT_VER "x4-dev")
include($ENV{IDF_PATH}/tools/cmake/project.cmake)
project(folioink-x4)
if(NOT IDF_TARGET STREQUAL "esp32c3")
    message(FATAL_ERROR "Original X4 requires IDF_TARGET=esp32c3")
endif()
