# TinyUSB for Picco

This directory contains the unmodified ESP32-S3 device, MSC, FreeRTOS and
Synopsys DWC2 sources from [TinyUSB 0.19.0](https://github.com/hathach/tinyusb/tree/0.19.0).
See [LICENSE](LICENSE) for the MIT license.

The archive from https://codeload.github.com/hathach/tinyusb/tar.gz/refs/tags/0.19.0
has SHA-256 `d66b3df59d3d7cd511cda890cc633940e896e2ddf9e1cca6731aa341d3a07bd2`.
The IDF component under `firmware/picco/components/femto_msc` builds this subset offline.
The host test `firmware/picco/tests/msc/run` uses the same TinyUSB device and MSC
sources with `osal_none.h` in place of the FreeRTOS adapter.
