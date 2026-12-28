# FolioInk · Xteink X4 · ESP32-C3

[English](#english) · [Русский](#русский) · [Қазақша](#қазақша) · [Board notes](#board-notes)

| English | Русский | Қазақша |
| :---: | :---: | :---: |
| ![Library preview](reader/screens/en-library.png) | ![Библиотека в симуляторе](reader/screens/ru-library.png) | ![Симулятордағы кітапхана](reader/screens/kk-library.png) |

## English

**Experimental development build for the original seven-button X4.** The previews come from the desktop renderer. No physical X4 has been tested. This target has no published release, installer or OTA. X4 Classic V2 and X4 Pro use different ESP32-S3 boards. X3 has a different panel and power wiring. Use none of those models or Picco with this application.

1. [Build and test](#build) from the repository root on Linux. The output is an application image for review. Keep the factory partition table. Before any hardware trial, verify the exact board, controller, boot restrictions, backup and recovery path. Stop if any of these are unknown.
2. On a spare FAT32 microSD card, place UTF-8 `.txt` or unpacked `.fb2` files directly in `/folioink/books/`. Insert the card before boot. Keep `/folioink/progress/` and `/folioink/settings.bin` for reading position, one bookmark per book and preferences.
3. On the shelf, **← / →** select a book and **Side up / down** move by seven. **OK** opens it. Either pair turns pages. **Back** returns. Tap **Power** for the menu. Hold **Power** for at least 1.5 seconds and release to request deep sleep. Press again to wake.

The shelf holds up to 64 books within 6 KiB of filename storage. Keep each file under 2 GiB and its full UTF-8 path including `/sdcard/` under 256 bytes. FB2 shows the main body's text. The screen refreshes in black and white. EPUB, archives, pictures, Wi-Fi, USB storage and touch are unavailable. Sleep is manual. Verify the orientation, all seven buttons, SD writes, sleep current and wake on actual hardware.

## Русский

**Экспериментальная сборка для первой X4 с семью кнопками.** Снимки сделаны на компьютере. На самой X4 сборку ещё не проверяли. Релиза, установщика и обновлений по воздуху для X4 пока нет. У X4 Classic V2 и X4 Pro другие платы на ESP32-S3. У X3 другое подключение экрана и питания. Этот образ нельзя использовать на них или на Picco.

1. Выполните [сборку и тесты](#build) из корня репозитория в Linux. Результат предназначен для проверки приложения. Сохраните заводскую таблицу разделов. До испытаний на устройстве проверьте ревизию платы, контроллер экрана, ограничения загрузчика, резервную копию и способ восстановления. Если что-то неизвестно, остановитесь.
2. Положите файлы `.txt` или распакованные `.fb2` в UTF-8 прямо в `/folioink/books/` на запасной карте microSD с FAT32. Вставьте карту до включения. В `/folioink/progress/` хранятся позиция чтения и одна закладка на книгу, в `/folioink/settings.bin` — настройки.
3. На полке **← / →** выбирают книгу, **боковые кнопки** перемещают на семь строк. Нажмите **OK**, чтобы открыть книгу. Обе пары кнопок листают страницы. **Назад** возвращает на предыдущий экран. Короткое нажатие **Питания** открывает меню. Для сна удерживайте кнопку питания от 1,5 секунды и отпустите. Для пробуждения нажмите ещё раз.

На полке помещается до 64 книг, на имена отведено 6 КиБ. Размер файла должен быть меньше 2 ГиБ, полный путь в UTF-8 с префиксом `/sdcard/` — короче 256 байт. В FB2 читается текст основного раздела. Экран чёрно-белый. Нет EPUB, архивов, картинок, Wi-Fi, режима USB-накопителя и сенсорного управления. Сон включается вручную. На устройстве нужно проверить ориентацию экрана, семь кнопок, запись на карту, ток во сне и пробуждение.

## Қазақша

**Жеті түймесі бар алғашқы X4 үлгісіне арналған тәжірибелік жинақ.** Экран суреттері компьютерде жасалды. Жинақ нақты X4 құрылғысында әлі сыналған жоқ. X4 үшін ресми шығарылым, орнатқыш және сымсыз жаңарту әзірге жоқ. X4 Classic V2 және X4 Pro үлгілерінде ESP32-S3 негізіндегі басқа тақшалар қолданылады. X3 экраны мен қуат тізбегі де өзгеше. Бұл файлды аталған үлгілерге немесе Picco құрылғысына орнатпаңыз.

1. Linux жүйесінде репозиторийдің түбірінен [құрастыру және тексеру командаларын](#build) орындаңыз. Нәтиже қолданбаны тексеруге арналған. Зауыттық бөлімдер кестесін сақтаңыз. Құрылғыда сынамас бұрын тақша нұсқасын, экран контроллерін, жүктеуші шектеулерін, сақтық көшірмені және қалпына келтіру жолын тексеріңіз. Біреуі белгісіз болса, тоқтаңыз.
2. UTF-8 кодтамасындағы `.txt` немесе мұрағаттан шығарылған `.fb2` файлдарын FAT32 пішіміндегі қосалқы microSD картасының `/folioink/books/` қалтасына салыңыз. Картаны құрылғыны қоспай тұрып енгізіңіз. Оқу орны мен әр кітапқа бір бетбелгі `/folioink/progress/` қалтасында, баптаулар `/folioink/settings.bin` файлында сақталады.
3. Сөреде **← / →** кітапты таңдайды, **бүйір түймелері** жеті жолға жылжытады. Кітапты **OK** арқылы ашыңыз. Екі жұп түйме де бет аударады. **Артқа** алдыңғы экранды ашады. Мәзір үшін **Қуат** түймесін қысқа басыңыз. Ұйқыға жіберу үшін қуат түймесін кемінде 1,5 секунд басып тұрып, жіберіңіз. Ояту үшін қайта басыңыз.

Сөреге 64 кітапқа дейін сыяды, файл атауларына 6 КиБ бөлінген. Файл көлемі 2 ГиБ-тан, ал `/sdcard/` префиксі бар UTF-8 жолы 256 байттан аз болуы керек. FB2 кітабының негізгі мәтіні ғана көрсетіледі. Экран ақ-қара. EPUB, мұрағаттар, суреттер, Wi-Fi, USB жинақтауышы және сенсорлық басқару әзірге қолжетімсіз. Ұйқы режимі қолмен қосылады. Құрылғыда экран бағытын, жеті түймені, картаға жазуды, ұйқыдағы токты және оянуды тексеру керек.

## Build

Linux · Bash · C compiler · Python 3 · rustup stable · Podman · ESP-IDF 5.5.2

```sh
rustup target add --toolchain stable riscv32imc-unknown-none-elf
podman pull docker.io/espressif/idf:v5.5.2
./firmware/x4/tests/run
cargo +stable test --locked --offline --manifest-path firmware/x4/reader/Cargo.toml
./scripts/build-x4
```

Only the first two commands fetch prerequisites. The build runs Cargo offline and ESP-IDF with networking disabled. Set `FOLIOINK_X4_IDF_IMAGE` for a local ESP-IDF 5.5.2 image. The script exports only `output/x4/folioink-x4.bin`. It checks the ESP32-C3 image header, application name and appended digest. The SDK's generated partition table in `target/x4-idf/` is a build-time size check. It does not describe the device. Never install it or use the SDK's default flash offsets.

## Board notes

This [X4 wiring reference](https://github.com/open-x4-epaper/sample-firmware#button-system) lists the two ADC ladders and shared SPI bus. The [pin map](https://github.com/plotfi/xteink-x4-apps) identifies GPIO13 as the battery latch. The display path follows the [SSD1677 command tables](https://files.waveshare.com/upload/2/2a/SSD1677_1.0.pdf#page=27). These are starting values for hardware testing.

| Function | GPIO | Policy |
| --- | --- | --- |
| Shared SPI2 | SCLK 8, MOSI 10, MISO 7 | Select neither device at reset. Put SD into SPI mode before display traffic. |
| FAT32 microSD | CS 12 | 10 MHz ceiling, UTF-8 long filenames, no format on mount failure. |
| SSD1677 | CS 21, D/C 4, reset 5, BUSY 6 | SPI mode 0 at 8 MHz. BUSY high, bounded waits, full refresh with panel OTP. Use USB Serial/JTAG for logs because UART0 TX shares GPIO21. |
| Front keys | ADC1 GPIO1 | Back ≈3470, OK ≈2655, left ≈1470, right ≈3. |
| Side keys | ADC1 GPIO2 | Up ≈2205, down ≈3. Both ladders use raw 12-bit conversions at 12 dB. |
| Power | 3, latch 13 | Active low key. Keep latch high. Close the book and unmount the card before deep sleep. |

The input task samples every 20 ms with 40 ms debounce. The UI waits on a bounded queue. One 24 KiB main task serializes C and Rust calls. A 48,000-byte, 1-bit, 480×800 page stays in RAM. The driver rotates 16 rows at a time through a 1,600-byte DMA buffer for the 800×480 panel. Test both text orientation and panel polarity before evaluating redraw speed. A successful link or simulator render does not establish electrical compatibility.
