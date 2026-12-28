# FolioInk X4 · импорт книг / Book import / Кітаптарды көшіру

[Русский](#ru) · [English](#en) · [Қазақша](#kk) · [Лимиты / Limits / Шектеулер](#limits)

## RU

В экспериментальной ветке [FolioInk X4](../firmware/x4/README.md) книги можно подготовить на компьютере. Нужны Linux или macOS, Python 3.10+ и собственные файлы без защиты. Импортёр работает без сети. Запускайте из корня репозитория.

1. Выберите существующий каталог. Для первой проверки удобно создать пустую папку. Для записи прямо на microSD укажите точку монтирования карты в кардридере. Убедитесь, что выбрали нужную карту.
2. Передайте один или несколько файлов. Для TXT в Windows-1251 добавьте `--txt-encoding cp1251`. Остальные TXT должны быть в UTF-8.
3. Проверьте результат в `folioink/books/`. Если готовили книги в отдельной папке, скопируйте новые пары файлов в такой же каталог на карте, сохранив существующие файлы. Безопасно извлеките карту, вставьте её в выключенную X4 и включите читалку.

```sh
mkdir -p "$HOME/X4"
./scripts/x4-import --card "$HOME/X4" "Река.epub" "Лес.fb2.zip" "Озеро.fb2" "Мира — Ветер.txt"
```

Скрипт создаёт `Автор — Название.txt` в UTF-8. Из EPUB берётся текст XHTML-глав в порядке `spine`. Из FB2 и FB2.ZIP берётся первое тело книги. В архиве должна быть ровно одна книга FB2. Разметка, иллюстрации и оглавление как навигация не переносятся. Для TXT автор и название берутся из имени файла, разделённого ` — ` или ` - `. Без автора останется название.

Если в этом Python установлена [Pillow](https://pillow.readthedocs.io/en/stable/installation/basic-installation.html), из явно указанной обложки PNG или JPEG получится одноимённый файл `.pbm`. На X4 включите обложку в настройках и выберите «Сейчас читаю» или «Полка». Без картинки или Pillow остаётся текст, читалка покажет орнамент.

Большие сборники FB2 и FB2.ZIP читаются порциями по 64 КиБ. Размер FB2 после распаковки и готового TXT ограничен 32 МиБ для каждого файла. При совпадении имени книги или обложки импортёр пропускает эту книгу и продолжает работу. Исходники остаются на месте. Код возврата `1` означает, что часть файлов или все файлы не удалось импортировать. Подробности выводятся в терминал.

## EN

The experimental [FolioInk X4](../firmware/x4/README.md) branch includes an offline converter for your own unencrypted books. Run it from the repository root on Linux or macOS with Python 3.10+. Pass an existing staging directory or the mount point of a microSD in a card reader.

```sh
mkdir -p "$HOME/X4"
./scripts/x4-import --card "$HOME/X4" "River.epub" "Forest.fb2.zip" "Lake.fb2" "Mira — Wind.txt"
```

Find UTF-8 `Author — Title.txt` files in `folioink/books/`. The importer reads XHTML chapters in EPUB spine order or the first body of a single FB2. Formatting, inline illustrations and interactive navigation are omitted. Name plain text files `Author — Title.txt` or `Author - Title.txt`. TXT defaults to UTF-8. Pass `--txt-encoding cp1251` for a batch of Windows-1251 text files.

Optional [Pillow](https://pillow.readthedocs.io/en/stable/installation/basic-installation.html) converts a declared JPEG or PNG cover to a matching `.pbm`. Enable covers in **Now reading** or **Shelf**. The reader uses an ornament if no cover is available.

The converter reads FB2 and FB2.ZIP anthologies in 64 KiB chunks. Both the uncompressed FB2 and the resulting TXT must fit within 32 MiB each. Inputs are unchanged. A conflicting book or cover skips that title. The batch continues and returns status `1` on any failure. If staging locally, copy new pairs into the same folder on the card, keeping existing files. Eject the card safely, insert it with the X4 off, then power on.

## KK

[FolioInk X4](../firmware/x4/README.md) тәжірибелік тармағында өзіңіздің шифрланбаған кітаптарыңызды желісіз дайындауға болады. Linux немесе macOS жүйесінде Python 3.10+ қажет. Репозиторийдің түбірінен іске қосыңыз. `--card` параметріне дайын қалтаны немесе кардридерге салынған microSD картасының түбірін беріңіз.

```sh
mkdir -p "$HOME/X4"
./scripts/x4-import --card "$HOME/X4" "Өзен.epub" "Орман.fb2.zip" "Көл.fb2" "Мира — Жел.txt"
```

`folioink/books/` қалтасына UTF-8 пішіміндегі `Автор — Атауы.txt` жазылады. EPUB тараулары `spine` ретімен, FB2 кітабының бірінші мәтін бөлімі оқылады. FB2.ZIP мұрағатында бір ғана FB2 болуы керек. Мәтін ішіндегі суреттер мен пішімдеу көшірілмейді. TXT үшін автор мен атауды ` — ` немесе ` - ` арқылы бөліңіз. Windows-1251 мәтініне `--txt-encoding cp1251` қосыңыз.

[Pillow](https://pillow.readthedocs.io/en/stable/installation/basic-installation.html) орнатылса, кітапта көрсетілген JPEG не PNG мұқабасынан аттас `.pbm` файлы жасалады. «Оқып жатырмын» немесе «Сөре» көрінісінде мұқабаны қосыңыз. Мұқаба болмаса, өрнек шығады.

FB2 және FB2.ZIP жинақтары 64 КиБ бөліктермен оқылады. Мұрағаттан шығарылған FB2 және дайын TXT файлдарының әрқайсысы 32 МиБ-тан аспауы керек. Түпнұсқалар өзгермейді. Аттас кітап немесе мұқаба бар болса, бағдарлама сол кітапты өткізіп, келесісіне көшеді. Қате болса, қайтару коды `1`. Бөлек қалтада дайындасаңыз, жаңа файлдарды картадағы сәйкес қалтаға көшіріңіз. Картаны қауіпсіз шығарып, өшірулі X4 құрылғысына салыңыз, содан кейін құрылғыны қосыңыз.

## Limits

| RU / EN / KK | Max |
| --- | --- |
| Книг за раз / Books per run / Бір ретте | 64 |
| Имена в `folioink/books/` / Shelf filenames / Сөре атаулары | 64 × 96 UTF-8 bytes, 6 KiB total |
| Исходник / Input / Бастапқы файл | 32 MiB |
| FB2 XML, UTF-8 TXT output | 32 MiB |
| EPUB XHTML | 4 MiB / chapter |
| ZIP (store, deflate) | 2 048 entries, 128 MiB expanded, 32 MiB read |
| XML | 64 levels, 150 000 elements, no DTD |
| JPEG, PNG | 6 MiB, 8 MP, 8 192 px / side |
| PBM P4 | 64 × 96 px, 777 bytes |

```sh
python3 firmware/x4/tests/test_import.py
```
