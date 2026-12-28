# Changelog

This log tracks user-facing changes in [FolioInk](README.md).
The starting point is [eikopf/femto at `0abd775`](https://github.com/eikopf/femto/commit/0abd775b998f77c45ace6011b973cb72dee8e83a).
Earlier work and test reports are in the [upstream history](docs/status.md#upstream-history).

## [0.3.2](https://github.com/mak-alex/folioink/releases/tag/v0.3.2) · BOOX Picco

- **English.** Choose [Settings → Home](docs/home.md#english). **Now reading** shows two recent books below the current one. **Shelf** shows up to six other books. **Classic** remains the default. You can hide the cover, adjust title length and assign the first two shortcuts.
- **Русский.** Выберите вид главного экрана в разделе [Настройки → Главная](docs/home.md#русский). В режиме **Сейчас читаю** под текущей книгой видны ещё две недавние, на **Полке** помещается до шести других книг. По умолчанию остаётся **Классика**. Можно скрыть обложку, изменить длину названия и назначить действия первым двум кнопкам.
- **Қазақша.** [Баптаулар → Басты бет](docs/home.md#қазақша) бөлімінен көріністі таңдаңыз. **Қазір оқып жатырмын** көрінісінде ашық кітаптың астында соңғы екі кітап көрсетіледі. **Сөреге** тағы алты кітапқа дейін сыяды. Әдепкі көрініс — **Классика**. Мұқабаны жасырып, атау ұзындығын және алғашқы екі түйменің қызметін баптауға болады.

## Documentation · Credits and license

- The [MIT license](LICENSE) now credits FolioInk contributors for their changes alongside the original Femto contributors. The license terms are unchanged.
- В [лицензии MIT](LICENSE) рядом с авторами исходного кода Femto указаны авторы изменений в FolioInk. Условия лицензии остались прежними.
- [MIT лицензиясында](LICENSE) Femto жобасының бастапқы кодын жазғандармен бірге FolioInk жобасына өзгеріс енгізген авторлар да көрсетілді. Лицензия шарттары өзгерген жоқ.

## Documentation · Repository home

- The [English README](README.md) has a new header with shortcuts to USB installation, the simulator and FolioWake, followed by a visual comparison of Picco and X4.
- В шапке [русской страницы проекта](README.ru.md) появились ссылки на установку по USB, симулятор и FolioWake, а ниже можно сравнить экраны Picco и X4.
- [Жобаның қазақша бетінің](README.kk.md) жоғарғы бөлігіне USB арқылы орнату, симулятор және FolioWake сілтемелері қосылды. Төменде Picco мен X4 экрандарын салыстыруға болады.

## [X4 Preview 2](https://github.com/mak-alex/folioink/releases/tag/x4-preview-2) · Xteink X4 · ESP32-C3 · SSD1677

Experimental · [Install over USB](https://mak-alex.github.io/folioink/install/#x4) · [Установить по USB](https://mak-alex.github.io/folioink/ru/install/#x4) · [USB арқылы орнату](https://mak-alex.github.io/folioink/kk/install/#x4)

- **English.** Tap **Power** to sleep or wake on the same screen. While awake, hold for at least 1.5 seconds and release to save progress on a writable microSD and shut down. On Home, press **Back** and choose **Settings** in **Sections**. The simulator adds sleep, wake and shutdown. The USB debugger keeps key 7 as a virtual settings shortcut.
- **Русский.** Короткое нажатие **Питания** переводит X4 в сон, повторное возвращает на тот же экран. Для выключения удерживайте кнопку на активном экране не менее 1,5 секунды и отпустите. Читалка сохранит прогресс, если на microSD можно писать. Путь с главной — **Назад → Разделы → Настройки**. Сон, пробуждение и выключение можно проверить в симуляторе. В отладчике USB код 7 открывает настройки с главной.
- **Қазақша.** **Қуат** түймесін қысқа бассаңыз, X4 ұйқы режиміне өтеді. Қайта бассаңыз, сол экранға ораласыз. Құрылғы ояу кезде түймені кемінде 1,5 секунд басып тұрып, жіберіңіз. X4 деректерді microSD картасына жазу мүмкін болса сақтайды да, өшеді. Басты беттен **Артқа → Бөлімдер → Баптаулар** жолымен өтіңіз. Симуляторда ұйқы режимін, оятуды және өшіруді сынауға болады. USB арқылы жөндеу кезінде 7 коды басты беттен баптауларды ашады.

- **English.** In **Settings → Display → Speed**, choose **Normal** (default) or **Fast**. Fast mode speeds up consecutive menu moves. Single page turns take about the same time in both modes. Speed and refresh interval are saved independently. Use **Refresh now** to clear faint traces.
- **Русский.** В разделе **Настройки → Экран → Скорость** можно выбрать обычный режим (по умолчанию) или быстрый. При серии нажатий стрелок быстрый режим ускоряет переходы по меню. Время отдельного перелистывания почти не меняется. Скорость и интервал очистки сохраняются отдельно. Следы текста убирает команда **Очистить экран**.
- **Қазақша.** **Баптаулар → Экран → Жылдамдық** бөлімінде **Қалыпты** (әдепкі) немесе **Жылдам** режимін таңдаңыз. Жылдам режимде бағыт түймелерін қатарынан басқанда мәзірдегі таңдау тезірек ауысады. Бір бетті аудару уақыты екі режимде де шамалас. Жылдамдық пен тазарту аралығы бөлек сақталады. Мәтін іздері қалса, **Экранды тазарту** пәрменін таңдаңыз.

- **English.** Smaller display transfers and a single redraw for two queued menu moves speed up navigation. **Settings → Display → Full refresh → Auto** tracks changes in each area. The default stays at 10 changed frames. The reader draws hinted fonts in packed rows, reads ZIP directories in blocks and indexes EPUB chapters by name. USB diagnostics report transfer, refresh and power-down times separately.
- **Русский.** При навигации читалка передаёт на экран меньше данных и может показать сразу результат двух нажатий в меню. В режиме **Настройки → Экран → Очистка → Авто** учитываются изменения каждого участка. По умолчанию очистка остаётся раз в 10 изменений кадра. Для шрифтов настроен хинтинг, буквы рисуются по восемь пикселей за раз. Читалка читает каталог ZIP блоками и находит главы EPUB по индексу имён. В диагностике по USB видно отдельно время передачи, обновления экрана и отключения питания панели.
- **Қазақша.** Құрылғы экранға азырақ дерек жібереді және мәзірдегі кезекке түскен екі қадамның нәтижесін бірден көрсете алады. **Баптаулар → Экран → Тазарту → Авто** режимі әр аймақтың өзгерісін ескереді. Әдепкіде экран әр 10 өзгерістен кейін тазарады. Әріптер пиксель торына тураланып, бірден сегіз пиксельден салынады. Құрылғы ZIP каталогын блоктармен оқып, EPUB тарауларын атаулар индексі арқылы табады. USB диагностикасы дерек жіберу, экранды жаңарту және панель қуатын өшіру уақытын бөлек көрсетеді.

## Web installer and X4 Preview 1

- [Install over USB](docs/usb-install.md#english) from a desktop browser. Picco stays on stable 0.3.1. The experimental build for the seven-button X4 with an SSD1677 display controller adds three Home layouts, 64 × 96 PBM covers, remappable keys and *Viy. The Third Toll*, a built-in story with five endings. X4 scans the microSD root and folders, skips identical frames and defaults to a full refresh every 10 changed frames.
- [Установка по USB](docs/usb-install.md#русский) из браузера на компьютере. Для Picco остаётся стабильная версия 0.3.1. В экспериментальной сборке для семикнопочной X4 с контроллером экрана SSD1677 появились три темы главного экрана, обложки PBM 64 × 96, настройка кнопок и отдельная история «Вий. Третий звон» с пятью концовками. X4 ищет книги в корне microSD и папках, пропускает одинаковые кадры и по умолчанию очищает экран раз в 10 изменений изображения.
- [USB арқылы орнатқыш](docs/usb-install.md#қазақша) компьютердегі браузерде жұмыс істейді. Picco үшін 0.3.1 тұрақты нұсқасы сақталады. Жеті түймесі және SSD1677 экран контроллері бар X4 үлгісіне арналған тәжірибелік жинақта басты беттің үш нұсқасы, 64 × 96 PBM мұқабалары, түйме баптаулары және бес түрлі соңы бар «Вий. Үшінші қоңырау» ойыны бар. X4 кітаптарды microSD түбірі мен қалталарынан іздейді, бірдей кадрларды өткізіп жібереді және әдепкіде кескін 10 рет өзгергенде экранды тазартады.

- X4 now reads EPUB and Picco OPUB (BFPE v3) by chapter, FB2 in UTF-8 or Windows-1251 and single-FB2 archives (FBZ, FB2.ZIP or ZIP). The empty shelf starts on **Refresh library**. Open the story from **Sections → Games**. Only the separate development image accepts USB key and frame requests.
- X4 читает по главам EPUB и Picco OPUB (BFPE v3), открывает FB2 в UTF-8 и Windows-1251, а также FBZ, FB2.ZIP и ZIP с одним FB2. На пустой полке выделено **Обновить библиотеку**. История запускается через **Разделы → Игры**. Управление кнопками и снимки экрана по USB доступны только в отдельной отладочной сборке.
- X4 EPUB пен Picco OPUB (BFPE v3) кітаптарын тарау бойынша оқиды, UTF-8 және Windows-1251 кодтамасындағы FB2 файлдарын, бір FB2 бар FBZ, FB2.ZIP және ZIP мұрағаттарын ашады. Бос сөреде **Кітапхананы жаңарту** таңдалады. Ойын **Бөлімдер → Ойындар** арқылы ашылады. USB арқылы түймелерді басқару мен экран суретін алу тек әзірлеушілерге арналған бөлек жинақта бар.

## Documentation · FolioWake 0.3.10

- [Connect a Synology library](docs/foliowake.md#my-catalog) with an OPDS password or read as a guest through the FolioWake API. Both paths work with FolioInk 0.3.0 and 0.3.1.
- [Подключите библиотеку Synology](docs/foliowake.md#мой-каталог) с паролем OPDS или читайте как гость через API FolioWake. Оба способа доступны в FolioInk 0.3.0 и 0.3.1.
- [Synology кітапханасын](docs/foliowake.md#менің-каталогым) OPDS құпиясөзімен қосыңыз немесе FolioWake API арқылы қонақ ретінде оқыңыз. Екі әдіс те FolioInk 0.3.0 және 0.3.1 нұсқаларында қолжетімді.

## [0.3.1](https://github.com/mak-alex/folioink/releases/tag/v0.3.1) · 2026-12-28

- Home now separates the FolioInk title from refresh, sleep and search. Compact 24 px icons sit inside generous touch areas, even with a full battery reading.
- На главном экране уменьшены значки и добавлен отступ между названием FolioInk и обновлением библиотеки. Области касания остаются крупными.
- Басты экрандағы белгішелер кішірейіп, FolioInk атауы мен кітапхананы жаңарту түймесінің арасы ашылды. Түймелердің басылатын аумағы кең.

## [0.3.0](https://github.com/mak-alex/folioink/releases/tag/v0.3.0) · 2026-12-28

**FolioInk 0.3.0 + [FolioWake 0.3.9](https://github.com/mak-alex/foliowake/releases/tag/v0.3.9)** · [See the reader](https://mak-alex.github.io/folioink/#foliowake) · [Set up the server](https://mak-alex.github.io/foliowake/#picco) · [Connect them](docs/foliowake.md#english)

- Choose **OPDS catalogs → Add FolioWake** on trusted home Wi-Fi. Search your folders and ZIP + INPX collection, filter by genre or language, and read text online one chapter at a time as a guest. Guest traffic over HTTP is unencrypted.
- Check the server’s **FolioInk CA SHA-256** fingerprint and pair over HTTPS to browse authors, series and favorites and save EPUB, FB2 and TXT books for offline reading. Picco does not send positions, bookmarks or notes back to FolioWake.
- Tap a [footnote](docs/navigation.md#quick-footnotes) in FB2, FB2.ZIP, EPUB, OPUB or a FolioWake chapter. Page through the note without leaving the reading page.
- Select **Қазақша** in [Settings → Language](docs/navigation.md#language). Enter Kazakh letters with the KK keyboard and search by Kazakh genre names. Catalogs, network settings and the hotspot upload page follow the reader language.
- Browse [OPDS and FolioWake](docs/catalogs.md#on-the-reader) in the menu language. FolioInk sends `Accept-Language` and prefers matching OPDS 2 titles, author names and navigation labels.
- Play *Viy. The Black Book* in Kazakh, Russian or English. [Change languages](docs/game-languages.md) without losing a roll or saved progress. Both [workshops](docs/world-builder.md) can edit two translations of the same original with separate review queues.
- Explore the [website](https://mak-alex.github.io/folioink/) with localized screens, a mobile Picco preview and social cards. Follow the illustrated Wiki in [English](https://github.com/mak-alex/folioink/wiki/EN-Home), [Russian](https://github.com/mak-alex/folioink/wiki/Home) or [Kazakh](https://github.com/mak-alex/folioink/wiki/KK-Home).

### Updating Picco

- **FolioInk** is the new name on Picco, in the simulator, in World Builder and on the website. The USB device, `FolioInk-XXXX` hotspot, default network names, command-line tools, Rust packages, environment variables and [server API](docs/foliowake.md#chapter-api) follow the same name.
- For 0.2.0 and earlier, [install the temporary 0.2.99 image from the card](docs/install.md#updating) before downloading 0.3.0. FolioInk now checks [mak-alex/folioink](https://github.com/mak-alex/folioink/releases/latest) for [Wi-Fi updates](docs/install.md#update-over-wi-fi). This migration and OTA channel still need physical verification.
- [Back up the card and move your files](docs/install.md#move-your-data) into `/folioink/`. FolioInk uses fresh device settings, service profiles, state journals and caches. Reconfigure Wi-Fi and pair devices again.
- OTA updates the firmware only. For Kazakh, replace the bilingual campaign with [viy-black-book.fquest](https://github.com/mak-alex/folioink/releases/download/v0.3.0/viy-black-book.fquest) under the same filename in `/folioink/games/`. Keep `/folioink/.saves/`.

## [0.2.0](https://github.com/mak-alex/folioink/releases/tag/v0.2.0) · 2026-12-28

First release of the mak-alex fork for the BOOX Picco. The firmware uses four gray levels, Russian on a fresh profile and no Bluetooth. The [release assets](https://github.com/mak-alex/folioink/releases/tag/v0.2.0) include the firmware image, its manifest and a separate bilingual *Viy. The Black Book* adventure.

### Reading and the library

- Open FB2, single-book FB2.ZIP and FBZ archives, and Picco OPUB files in BFPE v3 format. Plain text now supports Windows-1251 and UTF-16 with a byte-order mark. See [formats and limits](docs/development.md#book-formats-and-limits).
- Start reading large [FictionBook](docs/navigation.md#fictionbook) files from complete sections near the beginning while a worker builds the rest of the index. Picco can reuse the last expanded archive on the SD card.
- Browse [authors, series and genres](docs/navigation.md#authors-series-and-genres). Combine series and genre filters, search in Cyrillic and sort by title, author or recent reads. A selected series opens in volume order, including fractional and Roman numbers.
- Edit genres, restore missing OPUB genres from a sidecar file, and [export a snapshot to INPX](docs/navigation.md#inpx-export). Routine scans reuse the metadata cache.
- Resume from the [Home screen](docs/navigation.md#home-screen) with a cover, chapter, reading progress and library counters. Open text, light, contents and bookmarks directly from the reading page.
- Swipe up from the bottom edge for Home or right from the left edge for Back. Vertical swipes adjust warmth on the left and brightness on the right. Tap the upper right corner to toggle a bookmark.
- Follow text one line at a time in [Focus reading](docs/navigation.md#focus-reading), or name bookmarks using the Cyrillic and Latin keyboard.

### Languages and adventures

- Switch between English and Russian in **Settings → Language**. The reader remembers the choice. [Russian hyphenation](docs/typography.md#text-style) follows the book language independently.
- Load turn-based adventures from `games/*.fquest`. The Rust engine supports skill checks, conversations, trade, initiative, companions, factions and events that react to player actions. Inspecting the map or inventory costs no game time.
- Try [Viy · The Black Book](docs/adventures.md) with three roles, a mystery that changes between runs and 20 endings. The module includes English translations for 863 Russian phrases. Change the [language of one game](docs/game-languages.md) and resume the same turn.
- Create or edit FQST 3 campaigns in the on-reader [World Builder](docs/world-builder.md). Compare source and translation, locate missing phrases, review changed lines, playtest a draft and publish a separate copy.
- Edit from a browser through the reader's temporary Wi-Fi hotspot. Save a JSON draft even if the connection drops. The desktop editor also imports artwork, exports ZIP projects and runs automated playthroughs.

### Catalogs, transfers and device behavior

- Manage multiple [OPDS 1.x and 2.0 sources](docs/catalogs.md#on-the-reader) on the reader. Direct downloads now include FB2, FB2.ZIP and TXT alongside EPUB when offered by the catalog.
- Mount the [entire SD card over USB](docs/picco-firmware.md#usb-storage) or [send books over local Wi-Fi](docs/picco-firmware.md#send-books-over-local-wi-fi) from a browser. Eject the USB drive before returning card ownership to the reader.
- Choose a network from the scan results and enter credentials with the on-screen keyboard. The book receiver and World Builder use separate hotspot sessions.
- Clear wake sources left by idle light sleep before arming the power button for deep sleep. This addresses unintended timer wakes after putting the reader to sleep.

### Compatibility and upgrades

- The online updater now checks [mak-alex/femto releases](https://github.com/mak-alex/folioink/releases/latest). Earlier builds check `eikopf/femto` and require [one manual update](docs/install.md#updating) to switch channels. Start from the [backup procedure](docs/install.md) if the reader still runs stock BOOX software.
- Picco currently lists up to 512 books and 128 game modules. Allow space for one expanded FB2 archive. Its cache contains readable book text.
- Keep `femto/.saves/` with the games when moving cards. The engine still plays earlier FQST formats. The editors work with version 3. Changes to translations alone keep existing saves compatible. Changes to the original world can invalidate a save.
- The [verification summary](docs/status.md#folioink-status) distinguishes host checks from tests still needed on Picco.
