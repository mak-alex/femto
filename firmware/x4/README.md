# FolioInk · Xteink X4 · ESP32-C3

[English](#english) · [Русский](#русский) · [Қазақша](#қазақша) · [Board notes](#board-notes)

| English | Русский | Қазақша |
| :---: | :---: | :---: |
| ![Home preview](reader/screens/en-home.png) | ![Главная в симуляторе](reader/screens/ru-home.png) | ![Симулятордағы басты бет](reader/screens/kk-home.png) |
| ![Library preview](reader/screens/en-library.png) | ![Библиотека в симуляторе](reader/screens/ru-library.png) | ![Симулятордағы кітапхана](reader/screens/kk-library.png) |

## English

**Experimental firmware for the original seven-button X4 with ESP32-C3.** The pictures above are simulator frames. X4 Classic V2, X4 Pro, X3 and BOOX Picco require different firmware. There is no OTA on X4. Keep a verified full backup before any trial. The USB installer profile is limited to a known 16 MiB layout with two confirmed app slots. Keep the existing partition table and stop if validation fails. See [build and test](#build) for local development.

1. Place UTF-8 `.txt` and unpacked `.fb2` files directly in `/folioink/books/` on a FAT32 microSD card. Insert it before boot. Use `Author — Title.txt` to display author and title separately. Otherwise the card shows the filename and format.
2. **← / →** select a row. **Side up / down** change pages of seven books and remember the row across a short last page. **OK** opens a book. Both pairs turn pages in a book. **OK** or a tap on **Power** opens the reading menu for text size, language and one bookmark per book.
3. On Home, **Back** opens Sections. **Back** again returns to the same row. By default **Back → OK** opens *Viy. The Third Toll*, even on an empty card. This X4 story has five endings. It saves automatically on a writable card. Without a card it runs only in memory.
4. Tap **Power** on Home to open Settings. Use **OK** to cycle between *Now reading*, *Shelf* and *Classic*, switch title wrapping and change the first section. Enable **Cover** for the lead book in the first two themes. Put a [64 × 96 PBM](#pbm) beside the book, e.g. `Lake.fb2` and `Lake.pbm`. Missing or invalid covers use an ornament.
5. Under **Buttons**, swap the roles of the front and side keys, reverse either physical pair and swap **OK** with **Back**. To restore the default layout, choose **Reset buttons** or tap **Power** within Buttons. Hold **Power** for at least 1.5 seconds and release for sleep. Press again to wake.

Preferences and recent books use `/folioink/settings.bin`. Reading progress, bookmarks and game saves use `/folioink/progress/`. The progress bar uses text position. A calibrated reading shows battery voltage, otherwise the header shows the language.

Up to 64 books, 6 KiB total filename storage, files below 2 GiB and UTF-8 paths shorter than 256 bytes including `/sdcard/`. FB2 support covers main body text. EPUB, archives, embedded pictures, Wi-Fi, USB mass storage and touch are unavailable.

## Русский

**Экспериментальная прошивка для первой X4 на ESP32-C3 с семью кнопками.** Снимки выше сделаны в симуляторе. Для X4 Classic V2, X4 Pro, X3 и BOOX Picco нужны другие прошивки. Обновлений по воздуху на X4 нет. До установки сохраните проверенную полную копию памяти. Профиль USB-установщика рассчитан на известную разметку 16 МиБ с двумя подтверждёнными разделами приложения. Сохраните таблицу разделов. При ошибке проверки остановитесь. Для разработки см. [сборку и тесты](#build).

1. Положите `.txt` и распакованные `.fb2` в UTF-8 прямо в `/folioink/books/` на карте microSD с FAT32. Вставьте её до включения. В имени `Автор — Название.txt` автор и название отделяются длинным тире с пробелами. В остальных случаях карточка показывает имя файла и формат.
2. **← / →** выбирают строку. **Боковые кнопки** переключают страницы по семь книг. При возврате с неполной страницы восстанавливается строка. **OK** открывает книгу. Обе пары кнопок листают страницы. **OK** или короткое нажатие **Питания** открывает меню чтения с размером текста, языком и одной закладкой на книгу.
3. На главной **Назад** открывает «Разделы». Ещё одно нажатие возвращает на ту же строку. По умолчанию **Назад → OK** открывает «Вий. Третий звон» даже с пустой картой. У истории для X4 пять концовок. Игра сохраняется автоматически при доступной записи на карту. Без карты она остаётся только в памяти.
4. Коротко нажмите **Питание** на главной. В настройках кнопка **OK** меняет тему («Сейчас читаю», «Полка», «Классика»), длину названий с автопереносом и первый пункт разделов. «Обложка» действует на главную карточку в первых двух темах. Положите рядом с книгой [PBM размером 64 × 96](#pbm), например `Озеро.fb2` и `Озеро.pbm`. Если подходящей картинки нет, появится орнамент.
5. В разделе «Кнопки» можно поменять местами стрелки и боковые клавиши, изменить направление каждой пары, переставить **OK** и **Назад**. Для возврата к исходной раскладке выберите «Сбросить кнопки» или коротко нажмите **Питание** внутри этого раздела. Для сна удерживайте кнопку питания от 1,5 секунды и отпустите. Для пробуждения нажмите ещё раз.

Настройки и недавние книги хранятся в `/folioink/settings.bin`, позиции чтения, закладки и сохранения игры — в `/folioink/progress/`. Процент чтения рассчитывается по позиции в тексте. При доступной калибровке в шапке видно напряжение батареи, иначе отображается язык.

Поддерживается до 64 книг, на имена отведено 6 КиБ. Размер файла меньше 2 ГиБ, полный путь в UTF-8 с префиксом `/sdcard/` короче 256 байт. В FB2 читается основной текст. Нет EPUB, архивов, встроенных иллюстраций, Wi-Fi, режима USB-накопителя и сенсорного управления.

## Қазақша

**ESP32-C3 негізіндегі жеті түймесі бар алғашқы X4 үлгісіне арналған тәжірибелік жинақ.** Жоғарыдағы суреттер симуляторда жасалды. X4 Classic V2, X4 Pro, X3 және BOOX Picco үлгілеріне басқа микробағдарлама керек. X4 сымсыз жаңартылмайды. Орнатпас бұрын жадтың тексерілген толық көшірмесін сақтаңыз. USB орнатқышы қолданбаның екі расталған бөлімі бар белгілі 16 МиБ құрылымына арналған. Бөлімдер кестесін өзгертпеңіз. Тексеру қатесі шықса, тоқтаңыз. Әзірлеушілер үшін [құрастыру және тексеру](#build) бөлімін қараңыз.

1. UTF-8 кодтамасындағы `.txt` немесе мұрағаттан шығарылған `.fb2` файлдарын FAT32 пішіміндегі microSD картасының `/folioink/books/` қалтасына салыңыз. Картаны құрылғыны қоспай тұрып енгізіңіз. Авторды бөлек көрсету үшін файлды `Автор — Атауы.txt` деп атаңыз. Басқа жағдайда файл атауы мен пішімі көрсетіледі.
2. **← / →** бір жолға жылжытады. **Бүйір түймелері** жеті кітаптан тұратын беттерді ауыстырады. Соңғы қысқа беттен оралғанда бастапқы жол сақталады. Кітапты **OK** арқылы ашыңыз. Екі жұп түйме де бет аударады. **OK** немесе **Қуат** түймесін қысқа басу арқылы мәтін өлшемін, тілді және әр кітапқа бір бетбелгіні таңдауға болады.
3. Басты бетте **Артқа** түймесі «Бөлімдер» мәзірін ашады. Қайта басқанда бұрынғы жолға ораласыз. Әдепкіде **Артқа → OK** арқылы бос картамен де «Вий. Үшінші қоңырау» ойынын ашуға болады. Оқиғаның бес түрлі соңы бар. Картаға жазу мүмкін болса, ойын автоматты түрде сақталады. Картасыз ойын тек жедел жадта қалады.
4. Басты бетте **Қуат** түймесін қысқа басыңыз. «Баптаулар» ішінде **OK** арқылы «Оқып жатырмын», «Сөре», «Классика» көріністерін, атау ұзындығын және алғашқы бөлімді таңдаңыз. «Мұқаба» алғашқы екі көріністің негізгі кітабына қолданылады. [64 × 96 PBM](#pbm) файлын кітаптың жанына салыңыз. Мысалы, `Көл.fb2` және `Көл.pbm`. Сурет жарамсыз болса немесе табылмаса, өрнек шығады.
5. «Түймелер» бөлімінде алдыңғы және бүйір түймелердің қызметін ауыстыруға, әр жұптың бағытын өзгертуге және **OK** мен **Артқа** түймелерін алмастыруға болады. Қалпына келтіру үшін осы бөлімде **Қуат** түймесін қысқа басыңыз. Ұйқыға жіберу үшін қуат түймесін кемінде 1,5 секунд басып тұрып, жіберіңіз. Ояту үшін қайта басыңыз.

Баптаулар мен соңғы кітаптар `/folioink/settings.bin` файлында сақталады. Оқу орны, бетбелгілер және ойын күйі `/folioink/progress/` қалтасында сақталады. Оқу пайызы мәтіндегі орынға қарай есептеледі. Калибрлеу қолжетімді болса, батарея кернеуі, әйтпесе тіл көрсетіледі.

Сөреге 64 кітапқа дейін сыяды, файл атауларына 6 КиБ бөлінген. Файл көлемі 2 ГиБ-тан, ал `/sdcard/` префиксі бар UTF-8 жолы 256 байттан аз болуы керек. FB2 кітабының негізгі мәтіні ғана көрсетіледі. EPUB, мұрағаттар, кіріктірілген суреттер, Wi-Fi, USB жинақтауышы және сенсорлық басқару әзірге қолжетімсіз.

## Build

Linux · Bash · C compiler · Python 3 · rustup stable · Podman · ESP-IDF 5.5.2

```sh
rustup target add --toolchain stable riscv32imc-unknown-none-elf
podman pull docker.io/espressif/idf:v5.5.2
./firmware/x4/tests/run
cargo +stable test --locked --offline --manifest-path firmware/x4/reader/Cargo.toml
cargo +stable run --locked --offline --manifest-path firmware/x4/reader/Cargo.toml --example preview
./scripts/build-x4
```

Only the first two commands fetch prerequisites. The build runs Cargo offline and ESP-IDF with networking disabled. Set `FOLIOINK_X4_IDF_IMAGE` for a local ESP-IDF 5.5.2 image. The script exports only `output/x4/folioink-x4.bin`. It checks the ESP32-C3 image header, application name and appended digest. The SDK's generated partition table in `target/x4-idf/` is a build-time size check. It does not describe the device. Never install it or use the SDK's default flash offsets.

The preview example runs the same reader and keys on a temporary card with fictional titles and authors. It exports PBM frames to `firmware/x4/reader/target/preview/` in all three languages.

### PBM

| Language | Format |
| --- | --- |
| EN | Binary PBM, header `P4\n64 96\n` with LF, followed by 768 bytes. Black is 1, most significant bit first. Exactly 777 bytes, no comments or trailing data. The current cover stays in RAM until the book changes or the library is refreshed. |
| RU | Двоичный PBM, заголовок `P4\n64 96\n` с переносами LF, затем 768 байт. Чёрный пиксель равен 1, старший бит идёт первым. Всего 777 байт без комментариев и дополнительных данных. Картинка остаётся в памяти до смены книги или обновления библиотеки. |
| KK | Екілік PBM файлының тақырыбы `P4\n64 96\n` (LF), одан кейін 768 байт. Қара пиксель 1-ге тең, алдымен үлкен бит жазылады. Файлда дәл 777 байт болуы керек. Түсініктемелер мен қосымша деректерге орын жоқ. Кітап ауысқанда немесе кітапхана жаңарғанда мұқаба қайта жүктеледі. |

ImageMagick · `Lake.fb2` + `Lake.pbm`

```sh
magick cover.jpg -auto-orient -resize '64x96^' -gravity center -extent 64x96 -strip -monochrome Lake.pbm
```

## Board notes

This [X4 wiring reference](https://github.com/open-x4-epaper/sample-firmware#button-system) lists the two ADC ladders and shared SPI bus. The [pin map](https://github.com/plotfi/xteink-x4-apps) identifies GPIO13 as the battery latch. The display path follows the [SSD1677 command tables](https://files.waveshare.com/upload/2/2a/SSD1677_1.0.pdf#page=27). These are starting values for hardware testing.

| Function | GPIO | Policy |
| --- | --- | --- |
| Shared SPI2 | SCLK 8, MOSI 10, MISO 7 | Select neither device at reset. Put SD into SPI mode before display traffic. |
| FAT32 microSD | CS 12 | 10 MHz ceiling, UTF-8 long filenames, no format on mount failure. |
| SSD1677 | CS 21, D/C 4, reset 5, BUSY 6 | SPI mode 0 at 8 MHz. BUSY high, bounded waits, full refresh with panel OTP. Use USB Serial/JTAG for logs because UART0 TX shares GPIO21. |
| Front keys | ADC1 GPIO1 | Back ≈3470, OK ≈2655, left ≈1470, right ≈3. |
| Side keys | ADC1 GPIO2 | Up ≈2205, down ≈3. Both ladders use raw 12-bit conversions at 12 dB. |
| Battery | ADC1 GPIO0 | 2:1 divider, average of eight samples with ESP-IDF curve calibration. Reject missing calibration or values outside 2.8–4.4 V. The icon scales linearly over 3.3–4.2 V. |
| Power | 3, latch 13 | Active low key. Keep latch high. Close the book and unmount the card before deep sleep. |

The input task samples every 20 ms with 40 ms debounce. The UI waits on a bounded queue. One 24 KiB main task serializes C and Rust calls. A 48,000-byte, 1-bit, 480×800 page stays in RAM. The driver rotates 16 rows at a time through a 1,600-byte DMA buffer for the 800×480 panel. Test both text orientation and panel polarity before evaluating redraw speed. A successful link or simulator render does not establish electrical compatibility.


USB Serial/JTAG logs report application start, SD mount status, completion of the first frame and numeric key events (1–7, or 8 for sleep). They omit card contents and book titles. The physical keys are logged before remapping.
