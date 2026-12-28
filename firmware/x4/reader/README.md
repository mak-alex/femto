# FolioInk · X4 reader

[English](#english) · [Русский](#русский) · [Қазақша](#қазақша) · [Checks](#checks)

## English

This experimental reader runs on the original seven-button ESP32-C3 X4. See [board setup and controls](../README.md#english) for hardware compatibility and [format limits](../README.md#format-limits) for supported files.

Put the original UTF-8 TXT, FB2 (UTF-8 or Windows-1251), unencrypted EPUB, OPUB (BFPE v3) or a ZIP containing one FB2 on a FAT32 microSD. The reader opens chapters on demand. Archives, EPUB and OPUB require space for `/folioink/.x4-cache/` on a writable card. The cache is disposable. Keep `/folioink/settings.bin` and `/folioink/progress/` for preferences, progress and bookmarks. Renaming or moving a book may disconnect its progress.

Below the screen, **OK** is on the far left, followed by **Back**, **←** and **→**. Press **OK** to open a book and again for reading options. Both arrow pairs turn pages. On Home, **Back** opens Sections, where **Games** starts the built-in story even with an empty card. A short **Power** press opens Settings. In this development build, the bottom line groups the four front buttons in two pairs. Labels follow the current screen and your button settings. A blank position means that button has no action here.

## Русский

Экспериментальная читалка предназначена для первой семикнопочной X4 на ESP32-C3. В инструкции к плате описаны [сборка и управление](../README.md#русский) и [ограничения форматов](../README.md#format-limits).

Положите на microSD с FAT32 исходные TXT в UTF-8, FB2 в UTF-8 или Windows-1251, незащищённые EPUB, OPUB (BFPE v3) или ZIP с одной книгой FB2. Главы читаются по мере открытия. Для архивов, EPUB и OPUB нужна карта с доступом к записи и местом для кэша `/folioink/.x4-cache/`. Кэш можно удалить при выключенной читалке. Сохраните `/folioink/settings.bin` и `/folioink/progress/` с настройками, прогрессом и закладками. После переименования или переноса книги её позиция может потеряться.

Крайняя кнопка слева под экраном — **OK**, дальше **Назад**, **←** и **→**. Нажмите **OK**, чтобы открыть книгу, и ещё раз для меню чтения. Страницы листают обе пары стрелок. На главной нажмите **Назад** и выберите **Игры** в «Разделах». История доступна даже с пустой картой. Короткое нажатие **Питания** на главной открывает настройки. В сборке для разработки подсказки внизу экрана занимают одну строку. Две пары подписей соответствуют четырём кнопкам под экраном. В меню это может быть `Выбрать | Назад    Вверх | Вниз`. Подписи меняются вместе с экраном и раскладкой. Пустое место означает, что кнопка сейчас неактивна.

## Қазақша

Бұл тәжірибелік нұсқа ESP32-C3 чипі бар алғашқы жеті түймелі X4 үлгісіне арналған. [Құрастыру мен басқару](../README.md#қазақша) және [пішім шектеулері](../README.md#format-limits) тақша нұсқаулығында сипатталған.

FAT32 microSD картасына UTF-8 пішіміндегі TXT, UTF-8 немесе Windows-1251 пішіміндегі FB2, қорғалмаған EPUB, OPUB (BFPE v3) не ішінде бір FB2 кітабы бар ZIP файлдарын салыңыз. Тараулар қажет кезде оқылады. EPUB, OPUB және мұрағаттар үшін картаға жазуға рұқсат және `/folioink/.x4-cache/` қалтасына орын қажет. Құрылғы өшірулі кезде кэшті жоюға болады. Баптаулар, оқу орны мен бетбелгілер үшін `/folioink/settings.bin` және `/folioink/progress/` сақтаңыз. Кітапты жылжытсаңыз немесе атауын өзгертсеңіз, оқу орны жоғалуы мүмкін.

Экранның астындағы ең сол жақ түйме — **OK**, одан кейін **Артқа**, **←** және **→**. **OK** кітапты ашады. Қайта бассаңыз, оқу мәзірі ашылады. Екі жұп түйме де бет аударады. Басты бетте **Артқа** түймесін басып, «Бөлімдер» мәзірінен **Ойындар** тармағын таңдаңыз. Ойынды бос картамен де ойнауға болады. **Қуат** түймесін қысқа басу арқылы баптаулар ашылады. Әзірлеу нұсқасында экранның төменгі жағындағы бір жол төрт түйменің қызметін екі жұпқа бөліп көрсетеді. Жазулар ашық экранға және түйме баптауларына қарай өзгереді. Жазуы жоқ түйме сол сәтте әрекет етпейді.

## Checks

Run from this directory with Rust stable and the `riscv32imc-unknown-none-elf` standard library installed. For a fresh machine, run `cargo +stable fetch --locked` once for the pinned `adler2` dependency. The ZIP decoder uses the repository’s allocation-free build of `miniz_oxide`.

```sh
cargo +stable test --locked --offline
cargo +stable clippy --locked --offline --all-targets -- -D warnings
cargo +stable build --locked --offline --release --target riscv32imc-unknown-none-elf
cargo +stable run --locked --offline --example preview
```

The preview creates sample books in an isolated temporary directory and saves PBM frames under `target/preview/`. Run `python3 tools/preview.py` with ImageMagick 7 to regenerate the frames as PNGs. Only the three library previews in `screens/` are checked in.

Run `./scripts/x4-sim` from the repository root to try the reader without hardware. The [desktop and USB guide](../README.md#desktop-simulator) covers snapshots, button sequences and the separate debug build. Host timings exclude the physical display.

The board calls `folioink_x4_init`, `folioink_x4_key`, `folioink_x4_refresh_interval` and `folioink_x4_suspend` serially. The board supplies one 48,000-byte portrait frame. Each row starts at the left, most significant bit first, with a set bit representing white. The reader uses a fixed 4 KiB text window and 64 page offsets per direction. After a restart, going back reflows the preceding window. The previous page may start on a different word. Changing text size reflows from the current byte position.

### Font assets

The checked-in 1-bit glyphs come from [DejaVu Sans UI](../../../crates/folioink-reader/fonts/README.md) and [DejaVu Serif](../../../tests/fixtures/DejaVuSerif.ttf). Include the [copyright and license notices](../../../tests/fixtures/DejaVu-LICENSE.txt) when distributing the font assets or bundled firmware. To regenerate the tables locally, use `python3 tools/make_fonts.py` with Pillow 12.3.0. The font renderer covers English, Russian, Kazakh and a small selection of punctuation. Unsupported characters display as a question mark.
