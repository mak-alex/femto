# Femto + FolioWake

[Русский](#русский) · [English](#english) · [Қазақша](#қазақша) · [Скриншоты / Screenshots](screenshots/README.md#femto--foliowake) · [FolioWake](https://github.com/mak-alex/foliowake) · [Server setup](https://github.com/mak-alex/foliowake/blob/main/docs/USER_GUIDE.md#подключить-читалку-femto) · [API](https://github.com/mak-alex/foliowake/blob/main/docs/API.md#читалка-femto)

## Русский

В [FolioWake](https://github.com/mak-alex/foliowake) можно подключить папки и архивы ZIP с индексом INPX на домашнем сервере. Femto показывает каталог на Picco и в симуляторе. Для работы с ним через API включать публикацию OPDS не требуется.

| Версии | Возможности |
| --- | --- |
| Femto 0.2.0 | [Обычные каталоги OPDS](catalogs.md#on-the-reader). Пункта **Добавить FolioWake** ещё нет. |
| Femto из ветки `main` и FolioWake 0.3.7 | Поиск, фильтры, карточка книги и чтение по главам в гостевом режиме. |
| Сборки для разработки обоих проектов | Дополнительно доступны сноски поверх страницы, привязка и сохранение книг на карту. [Настройка сервера](https://github.com/mak-alex/foliowake/blob/main/docs/USER_GUIDE.md#подключить-читалку-femto). |

В сборке для разработки Femto передаёт язык меню (`ru`, `en` или `kk`) в заголовке `Accept-Language`. Сервер с поддержкой локализации может вернуть сообщения на этом языке. Текст книги не меняется.

### Найти и прочитать книгу

1. Подключите Picco и домашний сервер к одной доверенной сети. На сервере включите гостевое чтение в локальной сети и выберите доступные источники.
2. На главной откройте **Каталоги OPDS → Добавить FolioWake**. Введите адрес сервера с портом. Клавиши `http://`, `192.168.` и `:17410` ускоряют ввод. Подойдёт и адрес из браузера с окончанием `/#library`. Пароли и токены в адрес добавлять нельзя.
3. Нажмите **Готово** и откройте сохранённый источник. Найдите книгу через **Поиск книг** или выберите жанр, язык или источник. В карточке можно перейти к другим произведениям автора и серии, прочитать аннотацию или отрывок, если они доступны.
4. Нажмите **Читать онлайн**. Касание слева возвращает на страницу назад, справа открывает следующую. Можно листать свайпами и кнопками. Касание строки внизу или свайп от левого края возвращает к карточке.
5. Коснитесь подчёркнутого номера сноски. Текст откроется рядом с ним. Длинную сноску можно листать кнопками или свайпами. Коснитесь крестика, нажмите «Назад» или коснитесь страницы за пределами сноски, чтобы продолжить с той же строки. Сноски приходят вместе с главой, отдельный запрос не нужен. На старом сервере глава открывается без них.

Гостевое чтение проверено в симуляторе с FolioWake 0.3.7. По HTTP адреса запросов и текст доступны для просмотра в сети. Читалка получает по одной главе, закрывает сеанс сервера и листает страницы в памяти. При переходе к другой главе вновь нужен Wi-Fi. Гостевой режим не сохраняет книгу на карту.

### Подключить устройство и сохранить книгу

Для привязки нужна версия FolioWake с поддержкой Femto. В 0.3.7 этой возможности нет. Сервер должен предоставлять `GET /api/v1/femto` и защищённую регистрацию устройства. В командной строке FolioWake это режим `serve-mobile` с параметром `--lan-web`. Используйте локальный IPv4-адрес сервера и его порт обнаружения по HTTP. Привязка работает в домашней сети.

1. Откройте источник и нажмите **Подключить устройство**. Если Femto предлагает обновить сервер, можно продолжить чтение в гостевом режиме.
2. Сравните все 64 знака SHA-256 на экране с отпечатком **Femto CA SHA-256** в консоли самого сервера. У Android свой отпечаток. При несовпадении нажмите **Отмена**. При совпадении нажмите **Совпадает · Подключить**.
3. После регистрации появится **FolioWake · Подключено**. В последующие разы достаточно открыть источник. Появятся разделы **Авторы**, **Серии**, **Сейчас читаю** и **Избранное** этого профиля.
4. В карточке нажмите **Сохранить на карту**. Дождитесь проверки файла и нажмите **Открыть книгу**. Книга появится в библиотеке. Теперь её можно читать без Wi-Fi с обычными закладками и настройками текста.

Чтобы удалить локальный ключ, откройте **Каталоги OPDS → Управление → ваш сервер → Удалить привязку**. При смене адреса и удалении источника через это меню привязка также удаляется. Уже скачанные книги остаются в библиотеке. Чтобы отозвать права устройства на сервере, удалите профиль устройства в FolioWake. Если домашний сервер сменил сертификат центра сертификации, сначала проверьте причину смены, затем выполните привязку заново.

### Ограничения

- В этом источнике доступны EPUB, FB2 и TXT. Предел скачивания одной книги составляет 64 МиБ. Один ответ API, включая главу, может занимать до 512 КиБ.
- Онлайн-чтение показывает текстовые блоки без HTML и иллюстраций. При наличии сохранённой позиции на сервере чтение начинается с начала соответствующей главы. Обратная синхронизация позиции, закладок и заметок с FolioWake пока не реализована.
- На Picco профиль хранится во внутренней памяти NVS. Полная копия флеш-памяти содержит и учётные данные. В симуляторе приватные файлы лежат рядом с указанным файлом состояния в папке с суффиксом `.foliowake`. Сохраните прежний путь `--state` для повторного входа. Проверка на физической Picco ещё требуется.

## English

Point [FolioWake](https://github.com/mak-alex/foliowake) at folders or ZIP archives with an INPX index on your home server. Femto lets you browse them from Picco and the simulator. The integration uses the server API directly, so OPDS publication is optional.

| Versions | Available features |
| --- | --- |
| Femto 0.2.0 | [Standard OPDS catalogs](catalogs.md#on-the-reader). The **Add FolioWake** option comes in a later build. |
| Femto `main` and FolioWake 0.3.7 | Search, filters, book details and online guest reading by chapter. |
| Development builds of both projects | Also offers pop-up notes, device pairing and offline downloads. [Set up the server](https://github.com/mak-alex/foliowake/blob/main/docs/USER_GUIDE.md#подключить-читалку-femto). |

Development builds of Femto send the menu language (`en`, `ru` or `kk`) in `Accept-Language`. Compatible servers can return messages in that language. The book text stays unchanged.

### Find a book and read online

1. Connect the reader and server to the same trusted home network. Enable LAN guest reading on your server and choose which sources to share.
2. Choose **Home → OPDS catalogs → Add FolioWake** and enter the server URL including its port. The keyboard has shortcuts for `http://`, `192.168.` and `:17410`. A browser URL ending in `/#library` also works. Keep credentials out of the URL.
3. Choose **Done**, open the source and select **Search books**. You can browse by genre, language or source. A book's card links to its authors, series and genres. It can also show a description and excerpt.
4. Choose **Read online**. Use the page buttons, swipe, or tap the left third to go back and the right side to advance. Tap the footer or swipe from the left edge to return to the card.
5. Tap an underlined note number to read it beside the reference. Swipe or use the page buttons to turn pages inside longer notes. Tap the cross, press Back or tap outside the note to return to the same line. A note arrives with its chapter and opens without another request. Older servers serve the chapter without notes.

Guest reading works in the simulator with FolioWake 0.3.7. HTTP guest requests and book text travel unencrypted. The reader loads one chapter into memory and closes the remote session. Changing chapters requires Wi-Fi. The guest view leaves no book on the card.

### Pair once and read offline

Pairing requires a newer FolioWake server with Femto discovery at `GET /api/v1/femto` and secure device registration. FolioWake 0.3.7 supports guest reading only in this flow. On the server CLI, run `serve-mobile` with `--lan-web`. Use the private IPv4 address and HTTP discovery port on the local network.

1. Open the source and choose **Connect device**. If asked to update FolioWake, you can keep reading as a guest.
2. Check all 64 digits against **Femto CA SHA-256** in the server's own console. Android has a separate fingerprint. Choose **Cancel** on any mismatch. Choose **Match · Connect** only if they agree.
3. The heading changes to **FolioWake · Connected**. Opening the source again restores the device profile automatically. This profile has **Authors**, **Series**, **Reading** and **Favorites** sections.
4. Choose **Save offline** on a book's card. After verification, choose **Open book**. Your library now has a local copy with the usual reading tools, including bookmarks and typography settings.

To remove local credentials, choose **OPDS catalogs → Manage catalogs → your server → Forget device pairing**. Changing the address or deleting the source in that menu also clears its pairing. Downloaded books remain in your library. To revoke server access, remove the device profile in FolioWake. If the server's root certificate changes, investigate the reason before pairing again.

### Limits and storage

- This source supports EPUB, FB2 and TXT. Each book download is limited to 64 MiB. A single API response, including a chapter, can be up to 512 KiB.
- Online reading uses text blocks without HTML or illustrations. A server position starts you at the beginning of the saved chapter. Femto does not write positions, bookmarks or annotations back to FolioWake.
- Picco stores the paired profile in internal NVS. Treat full flash backups as sensitive. In the simulator, the paired profile lives beside the state file in a directory ending in `.foliowake` with permissions `0700` and files marked `0600`. Reuse the same `--state` path. Physical Picco verification is still pending.

### Advanced configuration

The public `catalog.urls` format accepts `foliowake<TAB>URL` with an optional `<TAB>display name`. Use actual tabs. The file never needs a token. Before downgrading to 0.2.0, move these lines aside so the earlier parser can still open the remaining catalog list.

If you already have a separate FolioWake device token and an HTTPS endpoint with a trusted certificate, choose **Settings → USB and network → Catalog**, enable **FolioWake API**, enter **Address** and **HTTPS token**, then restart. This optional profile occupies the **My catalog** slot. Use the pairing flow above for a server with a private Femto certificate.

The simulator only reads a manual profile from an explicit `--catalog-directory`. Put `foliowake<TAB>https://books.example.org/` in `catalog.url` and a JSON object with a single `token` string in a private `catalog-auth.json`. Supply the dedicated device token locally. Keep these files out of shared directories.

### Chapter API

Femto requests `GET /api/v1/reader/{session}/chapters/{index}?view=text-notes` with the same session permissions as the normal chapter view. The response contains `id`, `title`, text `blocks` and optional `notes`. It omits HTML. Each note's `start` and exclusive `end` are UTF-8 byte offsets into the concatenation of trimmed, nonempty `blocks[].text` values joined by one newline. The note body is plain `text`.

The [server API](https://github.com/mak-alex/foliowake/blob/main/docs/API.md#читалка-femto) limits a chapter to 4,096 blocks and 4 MiB of markup. Femto accepts up to 128 notes per response, 8 KiB per note and 32 KiB in total. If adding notes would exceed the 512 KiB response budget, the server sends the text blocks alone. If the text still exceeds the limit, it returns HTTP 413.

## Қазақша

[FolioWake үй серверіне](https://github.com/mak-alex/foliowake/blob/main/README.kk.md) кітап қалталарын және INPX индексі бар ZIP мұрағаттарын қосыңыз. Femto каталогты тікелей FolioWake API арқылы ашады. Серверде OPDS жариялау міндетті емес. [Экрандармен берілген нұсқаулық](https://github.com/mak-alex/femto/wiki/KK-FolioWake) · [Галерея](screenshots/README.md#femto--foliowake)

| Нұсқа | Мүмкіндіктер |
| --- | --- |
| Femto 0.2.0 | Кәдімгі OPDS каталогтары бар. **FolioWake қосу** тармағы әзірге жоқ. |
| Femto жүйесінің `main` тармағы мен FolioWake 0.3.7 | Іздеу, сүзгілер, кітап сипаттамасы және қонақ ретінде тарау бойынша оқу. |
| Екі жобаның да әзірлеу нұсқасы | Беттегі түсіндірмелер, құрылғыны сервермен байланыстыру және кітапты жад картасына сақтау. |

Femto әзірлеу нұсқасы `Accept-Language` тақырыбында мәзір тілін (`kk`, `ru` немесе `en`) жібереді. Осы тілді қолдайтын сервер хабарларды сол тілде қайтара алады. Кітап мәтіні өзгермейді.

### Қонақ ретінде оқу

1. Picco мен серверді бір сенімді жергілікті желіге қосыңыз. Серверде жергілікті желіден қонақ ретінде оқуға рұқсат беріп, қолжетімді жинақтарды таңдаңыз.
2. Басты беттен **OPDS каталогтары → FolioWake қосу** тармағын ашыңыз. Сервер мекенжайын портымен бірге енгізіңіз. Браузердегі `/#library` жұрнағы бар мекенжай да жарайды. Мекенжайға құпиясөз немесе токен қоспаңыз.
3. **Дайын** түймесін басып, сақталған дереккөзді ашыңыз. Кітапты іздеу арқылы немесе жанр, тіл, дереккөз бойынша таңдаңыз. Кітап бетінен онлайн оқуды бастаңыз.
4. Асты сызылған нөмірді бассаңыз, түсіндірме ашылады. Оқуды сол жолдан жалғастыру үшін түсіндірменің сыртындағы бетті басыңыз. Ескі сервер тарауды түсіндірмелерсіз береді.

Қонақ режимінде кітап жад картасына сақталмайды. Құрылғы бір тарауды жадқа жүктейді. Келесі тарау үшін Wi-Fi қайта қажет. HTTP қолданғанда сұрау мекенжайы мен мәтінді желідегі басқа адамдар көре алады.

### Құрылғыны байланыстыру және кітапты сақтау

Серверде Femto құрылғысын тіркеуге қолдау болуы керек. FolioWake 0.3.7 нұсқасында ол жоқ. Жаңа серверді командалық жолдан іске қосқанда `serve-mobile` режимін `--lan-web` параметрімен қолданыңыз. Picco құрылғысына сервердің жергілікті IPv4 мекенжайын және HTTP арқылы анықтау портын енгізіңіз.

1. Дереккөзді ашып, **Құрылғыны байланыстыру** түймесін басыңыз.
2. Экрандағы SHA-256 мәнінің барлық 64 таңбасын сервер консоліндегі **Femto CA SHA-256** мәнімен салыстырыңыз. Android үшін бөлек мән көрсетіледі. Сәйкес болмаса, **Бас тарту** түймесін басыңыз. Толық сәйкес болғанда ғана **Сәйкес · Қосу** тармағын таңдаңыз.
3. **FolioWake · Қосылды** деген жазу шығады. Енді осы профильдің авторларын, серияларын, оқып жатқан кітаптары мен таңдаулыларын қарай аласыз.
4. Кітап бетінде **Офлайн сақтау** түймесін басыңыз. Тексеруден кейін **Кітапты ашу** тармағын таңдаңыз. Кітап жергілікті кітапханаға қосылады.

Жергілікті тіркеу деректерін өшіру үшін **OPDS каталогтары → Каталогтарды басқару → өз серверіңіз → Құрылғы байланысын үзу** тармағын таңдаңыз. Жүктелген кітаптар сақталады. Серверден рұқсатты қайтарып алу үшін FolioWake ішіндегі құрылғы профилін өшіріңіз.

### Шектеулер

- EPUB, FB2 және TXT файлдарын жүктеуге болады. Бір кітаптың шегі 64 МиБ, бір API жауабының шегі 512 КиБ.
- Онлайн оқу кезінде тек мәтін беріледі. HTML мен суреттер жүктелмейді. Оқу сақталған тараудың басынан жалғасады. Femto оқу орнын, бетбелгілер мен жазбаларды серверге кері жібермейді.
- Picco профильді ішкі NVS жадында сақтайды. Толық сақтық көшірмесін жарияламаңыз. Симуляторда сол `--state` жолын қайта қолданыңыз. Нақты Picco құрылғысында осы мүмкіндіктерді әлі тексеру керек.
