# FolioInk · X4 reader

[English](#english) · [Русский](#русский) · [Қазақша](#қазақша) · [Checks](#checks)

## English

This experimental reader targets the **original ESP32-C3 X4**. [Board setup and controls](../README.md#english) cover the full firmware build. The host preview uses the same Rust layout and button events. It does not exercise an actual panel.

Open a book with **OK**. Press **OK** again for text size, language, a bookmark or a jump to the beginning. **Back** closes the menu or returns to the selected book on the shelf. From the shelf, **Back** opens settings and refresh. A short **Power** press toggles the menu. The focus outline keeps text black on white.

The reader saves the current position and one bookmark per book. Setting a bookmark elsewhere moves the existing one. A book is identified by its filename, file size and first 1,024 bytes. Renaming a file can disconnect its progress. Keep the book files, `progress/` and `settings.bin` together under `/folioink/`.

## Русский

Экспериментальная читалка предназначена для **первой X4 на ESP32-C3**. [Сборка и управление](../README.md#русский) описаны в инструкции к плате. На компьютере рисунок страницы и обработка нажатий совпадают с кодом читалки. На физическом экране X4 проверок пока не было.

Нажмите **ОК**, чтобы открыть книгу. Повторное нажатие откроет меню с выбором размера текста и языка, закладкой и переходом к началу книги. **Назад** закрывает меню или возвращает на полку к выбранной книге. На полке **Назад** открывает настройки и обновление списка. Короткое нажатие кнопки питания открывает и закрывает меню. Выбранную строку отмечает рамка, текст остаётся чёрным на белом фоне.

На каждую книгу сохраняются позиция чтения и одна закладка. Новая закладка заменяет предыдущую. Книга определяется по имени файла, его размеру и первым 1 024 байтам. После переименования прогресс может перестать отображаться. Храните книги, `progress/` и `settings.bin` вместе в `/folioink/`.

## Қазақша

Бұл тәжірибелік нұсқа **ESP32-C3 чипі бар алғашқы X4 үлгісіне** арналған. [Құрастыру мен басқару](../README.md#қазақша) тақша нұсқаулығында сипатталған. Компьютердегі алдын ала көрініс бет пен түймелерді өңдейтін Rust кодын қолданады. Нақты X4 экранында әлі сыналған жоқ.

Кітапты ашу үшін **ОК** түймесін басыңыз. Тағы бір рет бассаңыз, мәзір ашылады. Мәтін өлшемін және тілді өзгертуге, бетбелгі қосуға немесе кітаптың басына өтуге болады. **Артқа** түймесі мәзірді жабады немесе сөредегі таңдалған кітапқа қайтарады. Сөреде ол баптаулар мен тізімді жаңарту мәзірін ашады. Қуат түймесін қысқа басу мәзірді ашады немесе жабады. Таңдалған жол жиектемемен белгіленеді, ақ фонда қара мәтін сақталады.

Әр кітаптың оқу орны мен бір бетбелгісі сақталады. Жаңа бетбелгі бұрынғысын ауыстырады. Кітап файл атауы, көлемі және алғашқы 1 024 байты арқылы анықталады. Атауын өзгертсеңіз, оқу орны табылмауы мүмкін. Кітаптарды, `progress/` қалтасын және `settings.bin` файлын `/folioink/` ішінде бірге сақтаңыз.

## Checks

Run from this directory with Rust stable and the `riscv32imc-unknown-none-elf` standard library installed. The Rust build has no external crate dependencies.

```sh
cargo +stable test --locked --offline
cargo +stable clippy --locked --offline --all-targets -- -D warnings
cargo +stable build --locked --offline --release --target riscv32imc-unknown-none-elf
cargo +stable run --locked --offline --example preview
```

The preview creates sample books in an isolated temporary directory and saves PBM frames under `target/preview/`. Run `python3 tools/preview.py` with ImageMagick 7 to regenerate the frames as PNGs. Only the three library previews in `screens/` are checked in.

The board calls `folioink_x4_init`, `folioink_x4_key` and `folioink_x4_suspend` serially. The board supplies one 48,000-byte portrait frame. Each row starts at the left, most significant bit first, with a set bit representing white. The reader uses a fixed 4 KiB text window and 64 page offsets per direction. After a restart, going back reflows the preceding window. The previous page may start on a different word. Changing text size reflows from the current byte position.

### Font assets

The checked-in 1-bit glyphs come from [DejaVu Sans UI](../../../crates/folioink-reader/fonts/README.md) and [DejaVu Serif](../../../tests/fixtures/DejaVuSerif.ttf). Include the [copyright and license notices](../../../tests/fixtures/DejaVu-LICENSE.txt) when distributing the font assets or bundled firmware. To regenerate the tables locally, use `python3 tools/make_fonts.py` with Pillow 12.3.0. The font renderer covers English, Russian, Kazakh and a small selection of punctuation. Unsupported characters display as a question mark.
