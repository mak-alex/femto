# FolioInk · Xteink X4 · ESP32-C3

[English](#english) · [Русский](#русский) · [Қазақша](#қазақша) · [Board notes](#board-notes)

| English | Русский | Қазақша |
| :---: | :---: | :---: |
| ![Home preview](reader/screens/en-home.png) | ![Главная в симуляторе](reader/screens/ru-home.png) | ![Симулятордағы басты бет](reader/screens/kk-home.png) |
| ![Library preview](reader/screens/en-library.png) | ![Библиотека в симуляторе](reader/screens/ru-library.png) | ![Симулятордағы кітапхана](reader/screens/kk-library.png) |

## English

**Experimental firmware for the original seven-button X4 with ESP32-C3 and SSD1677.** The pictures above are simulator frames. X4 units with a UC8179 panel, X4 Classic V2, X4 Pro, X3 and BOOX Picco require different firmware. There is no OTA on X4. Keep a verified full backup before any trial. The USB installer profile is limited to a known 16 MiB layout with two confirmed app slots. Keep the existing partition table and stop if validation fails. See [build and test](#build) for local development.

1. Insert a FAT32 microSD card before boot. This development build finds UTF-8 `.txt` and unpacked `.fb2` in the card root, `/books/` and nested folders. Files can stay in their original locations. Choose **Settings → Refresh library** to scan again. Books directly in `/folioink/books/` have priority if the shelf fills up. Use `Author — Title.txt` to display author and title separately. Otherwise the card shows the filename and format.
2. By default, the four buttons below the screen are **OK**, **Back**, **←** and **→** from left to right. **← / →** select a row. In a list of books, **side up / down** change pages of seven books and remember the row across a short last page. **OK** opens a book. Both pairs turn pages in a book. **OK** or a tap on **Power** opens the reading menu for text size, language and one bookmark per book.
3. On Home, **Back** opens Sections. **Back** again returns to the same row. By default **Back → OK** opens *Viy. The Third Toll*, even on an empty card. This X4 story has five endings. It saves automatically on a writable card. Without a card it runs only in memory.
4. Tap **Power** on Home to open Settings. Use **OK** to cycle between *Now reading*, *Shelf* and *Classic*, switch title wrapping and change the first section. Enable **Cover** for the lead book in the first two themes. Put a [64 × 96 PBM](#pbm) beside the book, e.g. `Lake.fb2` and `Lake.pbm`. Missing or invalid covers use an ornament.
5. Under **Buttons**, swap the roles of the front and side keys, reverse either physical pair and swap **OK** with **Back**. To restore the default layout, choose **Reset buttons** or tap **Power** within Buttons. Hold **Power** for at least 1.5 seconds and release for sleep. Press again to wake.
6. **Settings → Display → Full refresh** changes how often the panel clears faint traces. The first frame refreshes fully. The default is every 10 changed frames, including menu changes. Press **OK** to cycle through 10, 15, every time and 5. An unchanged frame skips the display update. **Refresh now** forces a full refresh. In a book, press **OK** or briefly press **Power**, then choose **Refresh now** to return to a clean page.
7. **Display → Indicator** shows voltage by default, falling back to the language if calibration is unavailable. Choose **Language** or **Hidden** to change the header on Home and in the library.

**No readable books yet?** The frame highlights **Play Viy**. Press **OK** to play, even without a card. Use the front arrows or side keys to move one row to **Settings**, **Refresh library** or **Language**. Press **OK** to activate a row or cycle through languages. **Back** opens Sections from Home or returns to the previous screen. In menus the four columns at the bottom match the physical keys. Each caption describes a single press and follows your button settings.

**EPUB or FB2.ZIP on the card?** Insert the microSD into a regular card reader. On Linux or macOS, follow the [offline import guide](../../docs/x4-import.md#en) and select the mounted card with `--card`. The importer saves a UTF-8 TXT copy in `/folioink/books/` and leaves the original intact. Use unencrypted books and a separate archive for each FB2. Formatting and inline images are omitted. Safely eject the card, insert it with the X4 off and turn the reader on.

Preferences and recent books use `/folioink/settings.bin`. Reading progress, bookmarks and game saves use `/folioink/progress/`. The progress bar uses text position.

The scan skips dotfiles and common system folders. It checks up to 4,096 entries and 8 folder levels, with a 4 KiB queue for pending folders. The shelf holds up to 64 books and 6 KiB of relative paths. Use files below 2 GiB and UTF-8 paths shorter than 256 bytes including `/sdcard/`. FB2 support covers main body text. EPUB, XTC, archives, embedded pictures, Wi-Fi, USB mass storage and touch are unavailable.

## Русский

**Экспериментальная прошивка для первой X4 на ESP32-C3 с экраном SSD1677 и семью кнопками.** Снимки выше сделаны в симуляторе. Для X4 с экраном UC8179, X4 Classic V2, X4 Pro, X3 и BOOX Picco нужны другие прошивки. Обновлений по воздуху на X4 нет. До установки сохраните проверенную полную копию памяти. Профиль USB-установщика рассчитан на известную разметку 16 МиБ с двумя подтверждёнными разделами приложения. Сохраните таблицу разделов. При ошибке проверки остановитесь. Для разработки см. [сборку и тесты](#build).

1. Перед включением вставьте карту microSD с FAT32. Эта сборка для разработки находит `.txt` и распакованные `.fb2` в UTF-8 в корне карты, в `/books/` и во вложенных папках. Книги можно оставить на прежних местах. Для повторного поиска выберите **Настройки → Обновить библиотеку**. Если полка заполнится, приоритет получат книги, лежащие прямо в `/folioink/books/`. В имени `Автор — Название.txt` автор и название отделяются длинным тире с пробелами. В остальных случаях карточка показывает имя файла и формат.
2. По умолчанию кнопки под экраном слева направо — **OK**, **Назад**, **←** и **→**. Стрелки выбирают строку. В списке книг **боковые кнопки** переключают страницы по семь книг. При возврате с неполной страницы восстанавливается строка. **OK** открывает книгу. Обе пары кнопок листают страницы. **OK** или короткое нажатие **Питания** открывает меню чтения с размером текста, языком и одной закладкой на книгу.
3. На главной **Назад** открывает «Разделы». Ещё одно нажатие возвращает на ту же строку. По умолчанию **Назад → OK** открывает «Вий. Третий звон» даже с пустой картой. У истории для X4 пять концовок. Игра сохраняется автоматически при доступной записи на карту. Без карты она остаётся только в памяти.
4. Коротко нажмите **Питание** на главной. В настройках кнопка **OK** меняет тему («Сейчас читаю», «Полка», «Классика»), длину названий с автопереносом и первый пункт разделов. «Обложка» действует на главную карточку в первых двух темах. Положите рядом с книгой [PBM размером 64 × 96](#pbm), например `Озеро.fb2` и `Озеро.pbm`. Если подходящей картинки нет, появится орнамент.
5. В разделе «Кнопки» можно поменять местами стрелки и боковые клавиши, изменить направление каждой пары, переставить **OK** и **Назад**. Для возврата к исходной раскладке выберите «Сбросить кнопки» или коротко нажмите **Питание** внутри этого раздела. Для сна удерживайте кнопку питания от 1,5 секунды и отпустите. Для пробуждения нажмите ещё раз.
6. В разделе **Настройки → Экран → Очистка** выберите, как часто убирать следы прошлого изображения. Первый кадр обновляется полностью, затем по умолчанию каждый десятый изменившийся кадр, включая меню. Кнопка **OK** переключает варианты по кругу — 10, 15, каждый раз, 5. Если изображение прежнее, экран не обновляется. Команда **Очистить экран** принудительно обновляет весь кадр. В книге нажмите **OK** или коротко **Питание**, затем выберите **Очистить экран**. Меню закроется на той же странице.
7. Пункт **Экран → Индикатор** по умолчанию показывает напряжение батареи. Если калибровки нет, виден язык. Можно выбрать **Язык** или **Скрыт** для шапки главной и библиотеки.

**Книг для чтения пока нет?** Рамка выделяет пункт **Играть в «Вия»**. Нажмите **OK**, чтобы начать даже без карты. Стрелками или боковыми кнопками перемещайте рамку по одному пункту. Ниже доступны **Настройки**, **Обновить библиотеку** и **Язык**. Нажмите **OK**, чтобы выполнить действие или сменить язык. **Назад** открывает разделы с главного экрана, а во вложенном меню возвращает на предыдущий экран. Четыре колонки внизу меню соответствуют кнопкам под экраном. Каждая подпись обозначает одно нажатие и меняется при переназначении.

**На карте EPUB или FB2.ZIP?** Вставьте microSD в обычный картридер. На компьютере с Linux или macOS запустите [импортёр книг](../../docs/x4-import.md#ru) и укажите в `--card` путь к подключённой карте. Импортёр работает без сети и записывает в `/folioink/books/` копию книги в формате TXT с кодировкой UTF-8. Исходный файл остаётся на месте. Подходят книги без защиты, для каждой FB2 нужен отдельный архив. Вёрстка и иллюстрации внутри текста не переносятся. Безопасно извлеките карту, вставьте её в выключенную X4 и включите читалку.

Настройки и недавние книги хранятся в `/folioink/settings.bin`, позиции чтения, закладки и сохранения игры — в `/folioink/progress/`. Процент чтения рассчитывается по позиции в тексте.

Поиск пропускает имена с точкой в начале и типовые системные папки. Ограничения поиска — 4096 записей, 8 уровней вложенности и 4 КиБ на очередь папок. На полке помещается до 64 книг и 6 КиБ относительных путей. Размер файла меньше 2 ГиБ, полный путь в UTF-8 с префиксом `/sdcard/` короче 256 байт. В FB2 читается основной текст. Нет EPUB, XTC, архивов, встроенных иллюстраций, Wi-Fi, режима USB-накопителя и сенсорного управления.

## Қазақша

**ESP32-C3 және SSD1677 негізіндегі жеті түймесі бар алғашқы X4 үлгісіне арналған тәжірибелік жинақ.** Жоғарыдағы суреттер симуляторда жасалды. UC8179 экраны бар X4, X4 Classic V2, X4 Pro, X3 және BOOX Picco үлгілеріне басқа микробағдарлама керек. X4 сымсыз жаңартылмайды. Орнатпас бұрын жадтың тексерілген толық көшірмесін сақтаңыз. USB орнатқышы қолданбаның екі расталған бөлімі бар белгілі 16 МиБ құрылымына арналған. Бөлімдер кестесін өзгертпеңіз. Тексеру қатесі шықса, тоқтаңыз. Әзірлеушілер үшін [құрастыру және тексеру](#build) бөлімін қараңыз.

1. Құрылғыны қоспай тұрып FAT32 пішіміндегі microSD картасын салыңыз. Әзірлеу нұсқасы UTF-8 кодтамасындағы `.txt` және мұрағаттан шығарылған `.fb2` кітаптарын картаның түбінен, `/books/` қалтасынан және ішкі қалталардан іздейді. Кітаптарды көшірудің қажеті жоқ. Қайта іздеу үшін **Баптаулар → Кітапхананы жаңарту** тармағын таңдаңыз. Сөре толса, `/folioink/books/` қалтасындағы кітаптарға басымдық беріледі. Авторды бөлек көрсету үшін файлды `Автор — Атауы.txt` деп атаңыз. Басқа жағдайда файл атауы мен пішімі көрсетіледі.
2. Әдепкіде экран астындағы түймелер солдан оңға қарай **OK**, **Артқа**, **←** және **→** болып орналасқан. Көрсеткілер бір жолға жылжытады. Кітаптар тізімінде **бүйір түймелері** жеті кітаптан тұратын беттерді ауыстырады. Соңғы қысқа беттен оралғанда бастапқы жол сақталады. Кітапты ашу үшін **OK** түймесін басыңыз. Екі жұп түйме де бет аударады. **OK** немесе **Қуат** түймесін қысқа басу арқылы мәтін өлшемін, тілді және әр кітапқа бір бетбелгіні таңдауға болады.
3. Басты бетте **Артқа** түймесі «Бөлімдер» мәзірін ашады. Қайта басқанда бұрынғы жолға ораласыз. Әдепкіде **Артқа → OK** арқылы бос картамен де «Вий. Үшінші қоңырау» ойынын ашуға болады. Оқиғаның бес түрлі соңы бар. Картаға жазу мүмкін болса, ойын автоматты түрде сақталады. Картасыз ойын тек жедел жадта қалады.
4. Басты бетте **Қуат** түймесін қысқа басыңыз. «Баптаулар» ішінде **OK** арқылы «Оқып жатырмын», «Сөре», «Классика» көріністерін, атау ұзындығын және алғашқы бөлімді таңдаңыз. «Мұқаба» алғашқы екі көріністің негізгі кітабына қолданылады. [64 × 96 PBM](#pbm) файлын кітаптың жанына салыңыз. Мысалы, `Көл.fb2` және `Көл.pbm`. Сурет жарамсыз болса немесе табылмаса, өрнек шығады.
5. «Түймелер» бөлімінде алдыңғы және бүйір түймелердің қызметін ауыстыруға, әр жұптың бағытын өзгертуге және **OK** мен **Артқа** түймелерін алмастыруға болады. Қалпына келтіру үшін осы бөлімде **Қуат** түймесін қысқа басыңыз. Ұйқыға жіберу үшін қуат түймесін кемінде 1,5 секунд басып тұрып, жіберіңіз. Ояту үшін қайта басыңыз.
6. **Баптаулар → Экран → Тазарту** бөлімінен алдыңғы кескіннің іздерін қаншалықты жиі тазарту керегін таңдаңыз. Алғашқы кадр толық жаңарады. Әдепкіде өзгерген әр оныншы кадрда экран тазарады. Мәзірдегі өзгерістер де саналады. **OK** арқылы 10, 15, әр жолы және 5 нұсқалары кезекпен ауысады. Кескін өзгермесе, экран жаңармайды. **Экранды тазарту** пәрмені бүкіл экранды жаңартады. Кітапта **OK** немесе **Қуат** түймесін қысқа басып, **Экранды тазарту** пәрменін таңдаңыз. Мәзір жабылып, сол бет ашылады.
7. **Экран → Индикатор** әдепкіде батарея кернеуін көрсетеді. Калибрлеу қолжетімсіз болса, тіл көрсетіледі. Басты бет пен кітапхананың жоғарғы жолағы үшін **Тіл** немесе **Жасырын** нұсқасын да таңдауға болады.

**Оқитын кітап табылмады ма?** Жақтау **«Вий» ойынын ойнау** тармағын белгілейді. Картасыз да ойнау үшін **OK** түймесін басыңыз. Алдыңғы көрсеткілермен немесе бүйір түймелерімен **Баптаулар**, **Кітапхананы жаңарту** және **Тіл** тармақтарына бір жолдан жылжыңыз. Әрекетті орындау немесе тілді ауыстыру үшін **OK** түймесін басыңыз. **Артқа** басты бетте бөлімдерді ашады, ал ішкі мәзірде алдыңғы экранға қайтарады. Мәзірдің төменгі жағындағы төрт баған экран астындағы түймелерге сәйкес келеді. Жазу түймені бір рет басқандағы әрекетті көрсетеді және түйме қызметін ауыстырғанда өзгереді.

**Картада EPUB немесе FB2.ZIP бар ма?** microSD картасын кәдімгі картридерге салыңыз. Linux немесе macOS компьютерінде [кітап импорттау құралын](../../docs/x4-import.md#kk) іске қосып, `--card` параметріне қосылған картаның жолын беріңіз. Құрал желісіз жұмыс істейді, UTF-8 кодтамасындағы TXT көшірмесін `/folioink/books/` қалтасына сақтайды. Түпнұсқа өзгермейді. Қорғалмаған кітаптарды қолданыңыз. Әр FB2 жеке мұрағатта болуы керек. Бет пішімі мен мәтін ішіндегі суреттер көшірілмейді. Картаны қауіпсіз шығарып, өшірулі X4 құрылғысына салыңыз да, оны қосыңыз.

Баптаулар мен соңғы кітаптар `/folioink/settings.bin` файлында сақталады. Оқу орны, бетбелгілер және ойын күйі `/folioink/progress/` қалтасында сақталады. Оқу пайызы мәтіндегі орынға қарай есептеледі.

Іздеу атауы нүктеден басталатын файлдар мен қалталарды және кең тараған жүйелік қалталарды өткізіп жібереді. Іздеу шегі — 4096 жазба, 8 деңгей және қалталар кезегіне 4 КиБ. Сөреге 64 кітапқа дейін сыяды, салыстырмалы жолдарға 6 КиБ бөлінген. Файл көлемі 2 ГиБ-тан, ал `/sdcard/` префиксі бар UTF-8 жолы 256 байттан аз болуы керек. FB2 кітабының негізгі мәтіні ғана көрсетіледі. EPUB, XTC, мұрағаттар, кіріктірілген суреттер, Wi-Fi, USB жинақтауышы және сенсорлық басқару әзірге қолжетімсіз.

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
| SSD1677 | CS 21, D/C 4, reset 5, BUSY 6 | SPI mode 0 at 8 MHz. BUSY high, bounded waits, differential B/W updates between full clears. Use USB Serial/JTAG for logs because UART0 TX shares GPIO21. |
| Front keys | ADC1 GPIO1 | Measured left to right on the tested X4. OK ≈3594, Back ≈2749, left ≈1529, right ≈6. |
| Side keys | ADC1 GPIO2 | Up ≈2205, down ≈3. Both ladders use raw 12-bit conversions at 12 dB. |
| Battery | ADC1 GPIO0 | 2:1 divider, average of eight samples with ESP-IDF curve calibration. Reject missing calibration or values outside 2.8–4.4 V. The icon scales linearly over 3.3–4.2 V. |
| Power | 3, latch 13 | Active low key. Keep latch high. Close the book and unmount the card before deep sleep. |

The 24 KiB main task serializes Rust and C calls. Two 48,000-byte buffers hold the current 1-bit portrait page and the last successfully displayed frame. The driver rotates 16 rows at a time through a 1,600-byte DMA buffer for the 800×480 panel. Identical frames skip panel traffic unless a manual clear was requested. The SSD1677 compares the previous and new planes during a fast update. A full update resets the refresh counter. After a failed transfer the driver attempts a full redraw. Simulator output alone cannot verify panel polarity or refresh quality.

Buttons are enabled after the first display attempt and require a clean release before input. The task samples every 20 ms and debounces for 40 ms. USB Serial/JTAG logs one front and side ADC pair per stable press. Physical codes 1–7 correspond to left, right, up, down, OK, Back and Power before remapping. Code 9 marks an unrecognized press and never reaches the UI. Releasing Power after a long press sends code 8 for sleep.

After the first successful frame and on each manual library scan, the serial log shows only extension counts (TXT, FB2, EPUB, FB2.ZIP including FBZ, other ZIP, XTC including XTCH and XTH), other files, hidden or reserved entries and skipped items or incomplete scans (`cut`). No card paths or book titles are logged. If the scan is limited, the counts describe only the entries examined. A ZIP extension by itself cannot confirm that an archive contains a book.
