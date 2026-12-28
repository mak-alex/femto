# Offline USB loader / Локальный загрузчик

The Page build copies the reviewed `site/install/vendor` bundle unchanged.
No npm install or CDN is required to publish or run the installer. To refresh
this dependency, review the exact versions and integrity hashes in this directory,
run `scripts/web-loader/build` with Node 24 and npm, and review both output files.
The script uses a temporary `npm ci --ignore-scripts` and includes the licenses.
With both releases staged, run `FOLIOINK_TEST_SITE_RELEASE=1 node --test site/install/*.test.mjs`.
The synthetic serial peer exercises the real bundle without a connected reader.

Сайт использует проверенные файлы из `site/install/vendor`. Для публикации и
работы в браузере не нужны npm и CDN. При обновлении зависимостей проверьте
точные версии и контрольные суммы в этой папке. Запустите `scripts/web-loader/build`
с Node 24 и npm, проверьте оба полученных файла. Скрипт запускает
`npm ci --ignore-scripts` во временной папке и включает лицензии. После подготовки
обоих образов запустите `FOLIOINK_TEST_SITE_RELEASE=1 node --test site/install/*.test.mjs`.
Эмулятор порта проверяет реальные команды без подключения к читалке.

## References / Ссылки

- [Espressif esptool-js 0.7.1](https://github.com/espressif/esptool-js/tree/v0.7.1)
- [Serial protocol and READ_FLASH transfer checksum](https://docs.espressif.com/projects/esptool/en/latest/esp32s3/advanced-topics/serial-protocol.html)
- [ESP32-S3 RTC watchdog and eFuses](https://github.com/espressif/esptool/blob/v5.7.0/esptool/targets/esp32s3.py)
- [ESP32-C3 RTC watchdog and eFuses](https://github.com/espressif/esptool/blob/v5.7.0/esptool/targets/esp32c3.py)
