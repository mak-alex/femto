# FolioInk · X4 reader

[English](#english) · [Русский](#русский) · [Қазақша](#қазақша) · [Checks](#checks)

## English

This experimental reader runs on the original seven-button ESP32-C3 X4. See [board setup and controls](../README.md#english) for hardware compatibility and [format limits](../README.md#format-limits) for supported files.

Put the original UTF-8 TXT, FB2 (UTF-8 or Windows-1251), unencrypted EPUB, OPUB (BFPE v3) or a ZIP containing one FB2 on a FAT32 microSD. The reader opens chapters on demand. Archives, EPUB and OPUB require space for `/folioink/.x4-cache/` on a writable card. The cache is disposable. Keep `/folioink/settings.bin` and `/folioink/progress/` for preferences, progress and bookmarks. Renaming or moving a book may disconnect its progress.

Below the screen, **OK** is on the far left, followed by **Back**, **←** and **→**. Press **OK** to open a book and again for reading options. Both arrow pairs turn pages. On Home, **Back** opens Sections, where **Games** starts the built-in story even with an empty card. Choose **Settings** from the same menu. The bottom line groups the four front buttons in two pairs. Labels follow the current screen and your button settings. A blank position means that button has no action here.

**X4 Preview 2 · [USB installation](../../../docs/usb-install.md#english).** Tap the button above the side rocker to sleep, then tap again to resume on the same screen. To shut down, hold the button for at least 1.5 seconds while awake and release. Use a writable card to keep your progress.

To adapt full refreshes to the parts of the screen that change, choose **Settings → Display → Full refresh → Auto**. Two queued direction presses can move the focus twice in one update. The fourth setting, **Speed**, starts at **Normal**. **Fast** speeds up repeated arrow presses in menus. Single page turns take about the same time in both modes. Use **Refresh now** if traces remain.

## Русский

Экспериментальная читалка предназначена для первой семикнопочной X4 на ESP32-C3. В инструкции к плате описаны [сборка и управление](../README.md#русский) и [ограничения форматов](../README.md#format-limits).

Положите на microSD с FAT32 исходные TXT в UTF-8, FB2 в UTF-8 или Windows-1251, незащищённые EPUB, OPUB (BFPE v3) или ZIP с одной книгой FB2. Главы читаются по мере открытия. Для архивов, EPUB и OPUB нужна карта с доступом к записи и местом для кэша `/folioink/.x4-cache/`. Кэш можно удалить при выключенной читалке. Сохраните `/folioink/settings.bin` и `/folioink/progress/` с настройками, прогрессом и закладками. После переименования или переноса книги её позиция может потеряться.

Крайняя кнопка слева под экраном — **OK**, дальше **Назад**, **←** и **→**. Нажмите **OK**, чтобы открыть книгу, и ещё раз для меню чтения. Страницы листают обе пары стрелок. На главной нажмите **Назад** и выберите **Игры** в «Разделах». История доступна даже с пустой картой. В «Разделах» также доступны **Настройки**. Подсказки внизу экрана занимают одну строку. Две пары подписей соответствуют четырём кнопкам под экраном. В меню это может быть `Выбрать | Назад    Вверх | Вниз`. Подписи меняются вместе с экраном и раскладкой. Пустое место означает, что кнопка сейчас неактивна.

**X4 Preview 2 · [Установка по USB](../../../docs/usb-install.md#русский).** Короткое нажатие кнопки над боковой качелькой переводит читалку в сон. Ещё одно нажатие возвращает на тот же экран. Для выключения удерживайте кнопку на активном экране не менее 1,5 секунды и отпустите. Для сохранения прогресса нужна карта с возможностью записи.

В режиме **Настройки → Экран → Очистка → Авто** частота очистки зависит от изменений отдельных участков экрана. Два нажатия стрелок в очереди могут переместить выделение на две строки за одно обновление. В четвёртой строке **Скорость** можно выбрать быстрый режим для серии нажатий стрелок в меню. Время одного перелистывания почти не меняется. Если остались следы текста, выберите **Очистить экран**.

## Қазақша

Бұл тәжірибелік нұсқа ESP32-C3 чипі бар алғашқы жеті түймелі X4 үлгісіне арналған. [Құрастыру мен басқару](../README.md#қазақша) және [пішім шектеулері](../README.md#format-limits) тақша нұсқаулығында сипатталған.

FAT32 microSD картасына UTF-8 пішіміндегі TXT, UTF-8 немесе Windows-1251 пішіміндегі FB2, қорғалмаған EPUB, OPUB (BFPE v3) не ішінде бір FB2 кітабы бар ZIP файлдарын салыңыз. Тараулар қажет кезде оқылады. EPUB, OPUB және мұрағаттар үшін картаға жазуға рұқсат және `/folioink/.x4-cache/` қалтасына орын қажет. Құрылғы өшірулі кезде кэшті жоюға болады. Баптаулар, оқу орны мен бетбелгілер үшін `/folioink/settings.bin` және `/folioink/progress/` сақтаңыз. Кітапты жылжытсаңыз немесе атауын өзгертсеңіз, оқу орны жоғалуы мүмкін.

Экранның астындағы ең сол жақ түйме — **OK**, одан кейін **Артқа**, **←** және **→**. **OK** кітапты ашады. Қайта бассаңыз, оқу мәзірі ашылады. Екі жұп түйме де бет аударады. Басты бетте **Артқа** түймесін басып, «Бөлімдер» мәзірінен **Ойындар** тармағын таңдаңыз. Ойынды бос картамен де ойнауға болады. Сол мәзірде **Баптаулар** тармағы да бар. Экранның төменгі жағындағы бір жол төрт түйменің қызметін екі жұпқа бөліп көрсетеді. Жазулар ашық экранға және түйме баптауларына қарай өзгереді. Жазуы жоқ түйме сол сәтте әрекет етпейді.

**X4 Preview 2 · [USB арқылы орнату](../../../docs/usb-install.md#қазақша).** Бүйірдегі қос түйменің үстіндегі түймені қысқа бассаңыз, құрылғы ұйқы режиміне өтеді. Қайта бассаңыз, сол экранға ораласыз. Құрылғыны өшіру үшін ол ояу кезде түймені кемінде 1,5 секунд басып тұрып, жіберіңіз. Деректерді сақтау үшін жазуға болатын карта қажет.

**Баптаулар → Экран → Тазарту → Авто** режимінде экранды тазарту жиілігі оның жекелеген аймақтарындағы өзгерістерге байланысты. Бағыт түймесі екі рет басылып, екі пәрмен де кезекке түссе, таңдау бір жаңартуда екі жолға ауыса алады. Төртінші жолдағы **Жылдамдық** параметрін **Жылдам** режиміне ауыстырсаңыз, бағыт түймелерін қатарынан басқанда мәзірдегі таңдау тезірек ауысады. Бір бетті аудару уақыты екі режимде де шамалас. Мәтін іздері қалса, **Экранды тазарту** пәрменін таңдаңыз.

## Checks

Run from this directory with Rust stable and the `riscv32imc-unknown-none-elf` standard library installed. For a fresh machine, run `cargo +stable fetch --locked` once for the pinned `adler2` dependency. The ZIP decoder uses the repository’s allocation-free build of `miniz_oxide`.

```sh
cargo +stable test --locked --offline
cargo +stable clippy --locked --offline --all-targets -- -D warnings
cargo +stable build --locked --offline --release --target riscv32imc-unknown-none-elf
cargo +stable run --locked --offline --example preview
```

The preview creates sample books in an isolated temporary directory and saves PBM frames under `target/preview/`. Run `python3 tools/preview.py` with ImageMagick 7 to regenerate the frames as PNGs. The Home and library previews in all three languages are checked in. To update them, run `cp target/preview/{en,ru,kk}-{home,library}.png screens/` in Bash after generating the PNGs.

Run `./scripts/x4-sim` from the repository root to try the reader without hardware. The [desktop and USB guide](../README.md#desktop-simulator) covers snapshots, button sequences and the separate debug build. Host timings exclude the physical display.

The board calls the reader serially. In Preview 2, after `folioink_x4_can_coalesce` returns true the board can pass two queued direction keys to `folioink_x4_move_pair`. Single USB key commands go through `folioink_x4_key`. Key 7 is a virtual Settings shortcut from Home. The simulator handles short presses (8) and shutdown (10) locally. Neither of these events is available over USB. The `folioink_x4_refresh_interval` result is a fixed frame count, 0 for a one-shot clear or 255 for Auto. The existing settings file stores the index, with Auto added in slot 4. The last reserved byte in FIX2 (offset 47) stores the independent speed flag. Existing cards default to Normal (zero). The board queries `folioink_x4_fast_mode` and separately checks `folioink_x4_can_burst` for screens where cursor movement avoids card access. The board supplies one 48,000-byte portrait frame. Each row starts at the left, most significant bit first, with a set bit representing white. The reader uses a fixed 4 KiB text window and 64 page offsets per direction. After a restart, going back reflows the preceding window. The previous page may start on a different word. Changing text size reflows from the current byte position.

Preview 2 reads ZIP directory entries in sector-aligned 4 KiB windows and reuses the EPUB offset array to look up manifest IDs and chapter paths. The card adapter obtains file sizes from metadata, avoiding a seek to the end of a large file when checking a cache entry.

### Font assets

The checked-in 1-bit glyphs come from [DejaVu Sans UI](../../../crates/folioink-reader/fonts/README.md) and [DejaVu Serif](../../../tests/fixtures/DejaVuSerif.ttf). Include the [copyright and license notices](../../../tests/fixtures/DejaVu-LICENSE.txt) when distributing the font assets or bundled firmware. To regenerate the tables locally, use `python3 tools/make_fonts.py` with Pillow 12.3.0 and FreeType 2.14.3. The font renderer covers English, Russian, Kazakh and a small selection of punctuation. Unsupported characters display as a question mark.

Preview 2 uses FreeType’s TrueType interpreter 35 at generation time to align strokes to the pixel grid. Each size has a coverage cutoff for monochrome output. Trimming blank borders leaves every character advance unchanged from Preview 1. The six tables and shared code points occupy 70,896 bytes in flash, down from 83,414. The X4 draws packed rows from flash into its existing frame without a glyph cache. The graphics tests compare every bit alignment with a per-pixel reference in both colours.
