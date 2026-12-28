# FolioInk · USB

[English](#english) · [Русский](#русский) · [Қазақша](#қазақша)

## English

**[Open the USB installer](https://mak-alex.github.io/folioink/install/)** on a computer using HTTPS and a browser with [Web Serial](https://developer.mozilla.org/en-US/docs/Web/API/Web_Serial_API), such as desktop Chrome. No terminal or driver supplied by FolioInk is required.

| Reader | What the installer can write |
| --- | --- |
| BOOX Picco, ESP32-S3, 16 MiB | [FolioInk 0.3.2](https://github.com/mak-alex/folioink/releases/tag/v0.3.2) in the stock application slot. The installer preserves the factory recovery image. For an existing FolioInk installation, see [Wi-Fi updates](install.md#update-over-wi-fi). |
| Original seven-button Xteink X4, ESP32-C3, SSD1677, 16 MiB | [X4 Preview 2](https://github.com/mak-alex/folioink/releases/tag/x4-preview-2), an experimental application for the layout observed on one X4 running CrossInk. It has a separate release channel. X3, X4 Pro and X4 Classic are unsupported. |

**Check the X4 display before connecting.** Only SSD1677 is supported. On a working CrossPoint installation with the [Display Controller field](https://github.com/crosspoint-reader/crosspoint-reader/blob/develop/src/activities/settings/AboutActivity.cpp#L148-L174), open Settings and look under About. If your firmware does not show the controller, check with the manufacturer. The installer checks the ESP32-C3 revision at connection and again before writing. It blocks unknown, unreadable or incompatible revisions for safety. Neither the ESP32-C3 revision nor the partition table identifies the display. **Stop if you see UC8179 or UC8279, or cannot confirm SSD1677.**

### Install and check

1. Installation replaces the running application. Stock restoration is unverified. Charge the reader, back up the microSD separately and close other programs using the serial port.
2. Select the exact model on the page. Connect the powered reader with a USB-C data cable. Select its port in the browser. If the chip, security checks, image or layout do not match, stop. Do not try another model.
3. Start the backup. The installer reads all 16 MiB twice, compares both copies and validates the existing images. Save the file on your computer, wait for the download to finish and check its size. Keep it private. It belongs to this reader and may contain credentials. The installer processes the backup locally.
4. Confirm that you saved the backup and check the model again. Start installation. Keep the cable connected and the page open until the complete flash readback succeeds. Wait for the reader to restart. If verification fails, keep the backup and record the error.

To update an X4, open the [X4 installer](https://mak-alex.github.io/folioink/install/#x4) and confirm it shows **Preview 2**. X4 has no Wi-Fi updates. The X4 profile requires two valid applications, the exact partition table and two valid, committed boot records with different sequence numbers. The installer replaces only the selected application. It preserves the other slot, bootloader, partition table, OTA selection and data. A different X4 layout can fail these checks even on the same model.

### Using X4 Preview

The default front buttons from left to right are **OK**, **Back**, **←**, **→**. In menus, use the arrows or the side buttons to move one row. Press **OK** to select.

On an empty shelf, **Refresh library** is selected. Press **OK** to scan again. The next rows are **Settings** and **Language**. To play, press **Back** on Home and choose **Sections → Games**.

**Switch from English to Русский.** From **Refresh library**, press the lower side button twice to reach **Language**, then **OK** once. Press **OK** again for Қазақша. From any row on Home, press **Back** to open **Sections**, then choose **Settings → Language**. Press **OK** to cycle through languages.

**Power in Preview 2.** Tap the button above the side rocker to sleep. Leave the microSD inserted. Tap again to return to the same page, menu or game. To shut down, hold for at least 1.5 seconds while awake and release. X4 saves progress to a writable card and unmounts it. With USB power it enters deep sleep. To start again, hold until the screen begins refreshing and release. Home opens.

**Books on microSD.** Use a card reader to copy books to the root of a FAT32 card or a regular folder such as `/folioink/books/`. Insert it before powering on. Open UTF-8 TXT, unencrypted EPUB with UTF-8 XHTML, Picco OPUB (BFPE v3) and FB2 in UTF-8 or declared Windows-1251. A ZIP, FB2.ZIP or FBZ archive must contain exactly one FB2 file.

X4 reads the main text. EPUB follows the book’s reading order. EPUB and OPUB load one chapter at a time. Leave free space on a writable card for `/folioink/.x4-cache/`, which holds data for the parts you read in EPUB, OPUB and archived FB2. The original files stay intact. XTC, inline images, publisher page layouts, Wi-Fi, FolioWake, USB storage and touch are unsupported.

The shelf shows up to 64 books by filename. The scan covers up to 8 folder levels and 4,096 entries, with 6 KiB for stored paths. Hidden and system folders are skipped. **Partial list** means the scan hit a limit or could not read part of the card. Large or complex books may exceed the limits of this preview. EPUB supports up to 768 text entries and 17 KiB of combined paths and IDs.

- **Back** on Home opens **Sections**. Choose **Games** and press **OK**. In book lists and games, the front arrows move one row and side buttons move one page. Returning from a short last page restores the previous row.
- Under **Settings**, **Home** cycles through **Now reading** (up to three recent books), **Shelf** (current book first) and **Classic** (sorted list). Set compact or detailed titles, language, type size and the first section.
- **Settings → Display** controls full refreshes. The first frame is clean. After that the default is every 10 changed frames. Choose 5, 10, 15, every frame or **Auto**. Auto tracks how often each area changes. Longer intervals reduce flashing but may leave faint traces. For a clean page, select **OK → Refresh now** in the book. **Indicator** shows battery voltage or the language on Home and in the library, or hides the indicator.
- **Display → Speed** defaults to **Normal**. **Fast** speeds up repeated menu moves. Single page turns take about the same time in both modes.
- **Buttons** swaps row and page controls, reverses either physical pair and swaps **OK** with **Back**. To restore the default controls, choose **Reset buttons** and press **OK**.
- In a book, use either pair to turn pages. **OK** opens the book menu with a bookmark. **Back** returns to the list.

**Covers.** Enable **Settings → Cover** for **Now reading** or **Shelf**. Place `Author — Title.pbm` beside `Author — Title.txt` or `Author — Title.fb2`. The name before the dash supplies the author. Use a 64 × 96 binary PBM with the exact nine-byte header `P4\n64 96\n` (LF line endings, no comments) and 768 bytes of pixels, eight bytes per row, most significant bit first, 1 for black. The file is 777 bytes. If it is missing or unsupported, the reader draws an ornament.

**Games → Viy. The Third Toll** opens an original short story inspired by Gogol. Search the village, question the miller and fight two enemies before ringing the bell. A strike hits on 3 or higher, a lunge on 5 or higher. Chalk blocks a hit. A choice at the mill changes the possible endings. Find all five. Back from a side location returns to the previous row. Back in a fight pauses the story. Choose **Continue** to resume.

A writable card stores settings in `/folioink/settings.bin` and book progress in `/folioink/progress/`. Two alternating files, `x4-viy-1.a` and `x4-viy-1.b`, keep game progress there. X4 Preview runs its built-in story only. Leave Picco `.fquest` files and saves in place.

The web installer provides the public preview. USB key control and screen capture are available only in a separate developer build.

## Русский

**[Откройте установщик по USB](https://mak-alex.github.io/folioink/ru/install/)** на компьютере в браузере с поддержкой [Web Serial](https://developer.mozilla.org/en-US/docs/Web/API/Web_Serial_API), например в Chrome. Используйте HTTPS. Терминал не понадобится.

| Читалка | Что установится |
| --- | --- |
| BOOX Picco, ESP32-S3, 16 МиБ | [FolioInk 0.3.2](https://github.com/mak-alex/folioink/releases/tag/v0.3.2) в штатный раздел приложения. Заводской раздел восстановления сохранится. Уже установленную FolioInk можно [обновить по Wi-Fi](install.md#update-over-wi-fi). |
| Первая Xteink X4 с семью кнопками, ESP32-C3, SSD1677, 16 МиБ | [X4 Preview 2](https://github.com/mak-alex/folioink/releases/tag/x4-preview-2), отдельная экспериментальная сборка. Поддерживается разметка, проверенная на одной X4 с CrossInk. Для X3, X4 Pro и X4 Classic этот образ не подходит. |

**До подключения проверьте экран X4.** Поддерживается только SSD1677. Если у вас уже работает CrossPoint, найдите в настройках раздел About и посмотрите поле [Display Controller](https://github.com/crosspoint-reader/crosspoint-reader/blob/develop/src/activities/settings/AboutActivity.cpp#L148-L174). Если прошивка не указывает контроллер, уточните его у производителя. Установщик проверяет ревизию ESP32-C3 при подключении и перед записью. Для безопасности он блокирует установку, если ревизия неизвестна, несовместима или её не удалось прочитать. По ревизии ESP32-C3 и таблице разделов определить экран нельзя. **При UC8179, UC8279 или неизвестном контроллере не устанавливайте X4 Preview.**

### Установка и проверка

1. Установка заменит текущее приложение. Возврат на заводскую прошивку не проверен. Зарядите читалку, отдельно скопируйте содержимое microSD и закройте другие программы, использующие порт.
2. На странице выберите свою модель. Подключите включённую читалку кабелем USB-C для передачи данных. Нажмите **Выбрать USB-порт** и укажите порт читалки. При ошибке проверки чипа, защиты, образа или разметки остановитесь. Не выбирайте другую модель.
3. Нажмите **Создать копию**. Установщик дважды прочитает все 16 МиБ, сверит копии и проверит образы в памяти. Сохраните файл на компьютере, дождитесь окончания загрузки и проверьте размер. Установщик обрабатывает копию локально. Не публикуйте её. Она подходит только для этой читалки и может содержать данные входа.
4. Подтвердите сохранение и ещё раз сверьте модель. Нажмите **Установить FolioInk**. Не закрывайте страницу и не отсоединяйте кабель до конца повторного чтения и проверки всей памяти. Дождитесь перезапуска. Если проверка не прошла, сохраните резервную копию и запишите текст ошибки.

Чтобы обновить X4, откройте [установщик для X4](https://mak-alex.github.io/folioink/ru/install/#x4) и проверьте, что указана **Preview 2**. Обновлений по Wi-Fi на X4 нет. Для X4 нужны два исправных приложения, точная таблица разделов и две подтверждённые записи загрузки с разными порядковыми номерами. Установщик заменит только активное приложение. Второй слот, загрузчик, таблица разделов, выбор загрузки OTA и данные останутся на месте. На другой X4 разметка может отличаться.

### Как пользоваться X4 Preview

По умолчанию кнопки под экраном слева направо — **ОК**, **Назад**, **←**, **→**. В меню стрелки и боковые кнопки перемещают выделение на одну строку. **ОК** выбирает пункт.

На пустой полке выделен пункт **Обновить библиотеку**. Нажмите **ОК**, чтобы повторить поиск. Ниже находятся **Настройки** и **Язык**. Для игры нажмите **Назад** на главной и выберите **Разделы → Игры**.

**Как включить русский язык.** От пункта **Refresh library** дважды нажмите нижнюю боковую кнопку. На строке **Language** нажмите **ОК** один раз. Появится «Русский». С любой строки главной нажмите **Back**, чтобы открыть **Sections**, затем выберите **Settings → Language**. Кнопка **ОК** меняет язык.

**Питание в Preview 2.** Для сна коротко нажмите кнопку над боковой качелькой. Оставьте microSD в читалке. Ещё одно нажатие вернёт вас на ту же страницу, в меню или игру. Для выключения на активном экране удерживайте кнопку не менее 1,5 секунды и отпустите. X4 сохранит прогресс, если на карту можно писать, и отключит её. При питании по USB читалка перейдёт в глубокий сон. Для включения удерживайте кнопку до начала обновления экрана и отпустите. Откроется главная.

**Книги на microSD.** Через картридер скопируйте книги в корень карты FAT32 или обычную папку, например `/folioink/books/`. Вставьте карту до включения читалки. X4 открывает TXT в UTF-8, EPUB без защиты с текстом XHTML в UTF-8, Picco OPUB (BFPE v3) и FB2 в UTF-8 или с указанной кодировкой Windows-1251. В архиве ZIP, FB2.ZIP или FBZ должен быть ровно один файл FB2.

X4 показывает основной текст. В EPUB разделы идут в заданном книгой порядке. EPUB и OPUB читаются по главам. Для EPUB, OPUB и архивов FB2 нужна карта с доступом на запись и свободным местом. По мере чтения X4 сохраняет данные в `/folioink/.x4-cache/`. Исходные файлы остаются без изменений. XTC, иллюстрации в тексте, издательская вёрстка, Wi-Fi, FolioWake, режим USB-накопителя и сенсорное управление не поддерживаются.

На полке помещается до 64 книг, названия берутся из имён файлов. Поиск охватывает до 8 уровней папок и 4096 записей, для путей выделено 6 КиБ. Скрытые и системные папки пропускаются. **Неполный список** означает, что достигнут лимит поиска или часть карты не удалось прочитать. Большие и сложные книги могут превысить ограничения сборки. В EPUB допускается до 768 текстовых разделов и суммарно до 17 КиБ на пути и идентификаторы.

- На главном экране **Назад** открывает **Разделы**. Выберите **Игры** и нажмите **ОК**. В списке книг и в игре передние стрелки перемещают выделение на строку, а боковые кнопки листают страницы. При возврате с неполной страницы восстанавливается выбранная строка.
- В меню **Настройки → Главная** доступны **Сейчас читаю** (до трёх недавних книг), **Полка** (текущая книга сверху) и **Классика** (список по алфавиту). Выберите краткие или подробные названия, язык, размер текста и первый пункт разделов.
- В **Настройки → Экран** выберите частоту полной очистки. После первого кадра экран по умолчанию очищается раз в 10 изменений изображения. Можно выбрать 5, 10, 15, каждый кадр или **Авто**. В автоматическом режиме учитываются изменения каждого участка экрана. Чем больше интервал, тем реже вспышки, но могут остаться следы текста. В книге нажмите **ОК → Очистить экран**, чтобы сразу обновить страницу. **Индикатор** на главной и в библиотеке показывает напряжение батареи или язык. Его можно скрыть.
- В разделе **Экран → Скорость** по умолчанию выбрана **Обычная**. Вариант **Быстрая** ускоряет переходы по меню при серии нажатий. Время одного перелистывания почти не меняется.
- В **Кнопках** можно поменять местами шаг и перелистывание, развернуть направление каждой пары и обменять **ОК** и **Назад**. Для возврата к исходной раскладке выберите **Сбросить кнопки** и нажмите **ОК**.
- В книге обе пары кнопок листают страницы. **ОК** открывает меню книги с закладкой. **Назад** возвращает к списку.

**Обложки.** Включите **Настройки → Обложка** для «Сейчас читаю» или «Полки». Положите `Автор — Название.pbm` рядом с `Автор — Название.txt` или `Автор — Название.fb2`. Имя автора берётся из части до тире. Формат обложки — двоичный PBM 64 × 96. Сначала идут ровно девять байт `P4\n64 96\n` (переносы LF, без комментариев), затем 768 байт пикселей по восемь на строку, старший бит слева, 1 означает чёрный. Итого 777 байт. Если обложка отсутствует или формат не подходит, появится орнамент.

**Игры → Вий. Третий звон** открывает короткую самостоятельную историю по мотивам Гоголя. Осмотрите деревню, поговорите с мельничихой и пробейтесь к колоколу через двух врагов. Для удара нужно выбросить от 3, для выпада от 5. Мел защитит от одного удара. От решения на мельнице зависят доступные финалы. Всего их пять. **Назад** возвращает из боковой локации на прежнюю строку, а во время боя ставит игру на паузу. Выберите **Продолжить**, чтобы вернуться.

Для сохранения нужна доступная для записи карта. Настройки лежат в `/folioink/settings.bin`, позиции чтения — в `/folioink/progress/`. Там же по очереди обновляются два файла игры, `x4-viy-1.a` и `x4-viy-1.b`. X4 Preview запускает только встроенную историю. Модули `.fquest` и сохранения Picco можно оставить на месте.

Сайт устанавливает публичную сборку Preview. Управление кнопками и снимки экрана по USB доступны только в отдельной отладочной сборке.

## Қазақша

Компьютердегі [Web Serial](https://developer.mozilla.org/en-US/docs/Web/API/Web_Serial_API) қолдайтын браузерден, мысалы Chrome арқылы **[USB орнатқышын ашыңыз](https://mak-alex.github.io/folioink/kk/install/)**. HTTPS қолданыңыз. Терминал қажет емес.

| Құрылғы | Орнатылатын нұсқа |
| --- | --- |
| BOOX Picco, ESP32-S3, 16 МиБ | [FolioInk 0.3.2](https://github.com/mak-alex/folioink/releases/tag/v0.3.2) қолданбаның бастапқы бөліміне жазылады. Зауыттық қалпына келтіру бөлімі сақталады. FolioInk орнатылған болса, [Wi-Fi арқылы жаңартуға](install.md#update-over-wi-fi) болады. |
| Жеті түймесі бар алғашқы Xteink X4, ESP32-C3, SSD1677, 16 МиБ | [X4 Preview 2](https://github.com/mak-alex/folioink/releases/tag/x4-preview-2) — бөлек тәжірибелік жинақ. CrossInk орнатылған бір X4 құрылғысында тексерілген бөлімдер кестесіне арналған. X3, X4 Pro және X4 Classic үшін жарамайды. |

**Қоспас бұрын X4 экран контроллерін тексеріңіз.** Тек SSD1677 қолдау табады. Егер CrossPoint қазір жұмыс істеп тұрса, баптаулардағы About бөлімінен [Display Controller](https://github.com/crosspoint-reader/crosspoint-reader/blob/develop/src/activities/settings/AboutActivity.cpp#L148-L174) жолын қараңыз. Контроллер көрсетілмесе, өндірушіден нақтылаңыз. Орнатқыш ESP32-C3 нұсқасын құрылғыны қосқанда және жазу алдында тексереді. Нұсқа белгісіз, үйлесімсіз немесе оны оқу мүмкін болмаса, қауіпсіздік үшін орнатуға тыйым салады. ESP32-C3 нұсқасы мен бөлімдер кестесі арқылы экранды анықтау мүмкін емес. **Контроллер UC8179, UC8279 болса немесе түрін білмесеңіз, X4 Preview орнатпаңыз.**

### Орнату және тексеру

1. Орнату кезінде қолданыстағы қолданба ауысады. Зауыттық нұсқаға қайтару тексерілмеген. Құрылғыны қуаттаңыз, microSD ішіндегісін бөлек көшіріңіз. Портты пайдаланатын басқа бағдарламаларды жабыңыз.
2. Беттен құрылғыңыздың үлгісін таңдаңыз. Қосулы құрылғыны дерек тасымалдайтын USB-C кабелімен жалғаңыз. Браузерден құрылғының портын таңдаңыз. Чип, қорғаныс, файл не бөлімдер тексеруден өтпесе, тоқтаңыз. Өзге үлгіні таңдамаңыз.
3. Сақтық көшірмені жасаңыз. Орнатқыш барлық 16 МиБ жадты екі рет оқиды, көшірмелерін салыстырады және бағдарламаларды тексереді. Файлды компьютерге сақтап, жүктеу аяқталған соң көлемін тексеріңіз. Көшірме компьютерде өңделеді. Ол тек осы құрылғыға арналған және кіру деректерін қамтуы мүмкін. Оны жарияламаңыз.
4. Көшірмені сақтағаныңызды растап, үлгіні қайта тексеріңіз. Орнатуды бастаңыз. Жад толық оқылып, тексеріліп болғанша бетті жаппаңыз, кабельді ажыратпаңыз. Құрылғының қайта қосылуын күтіңіз. Тексеру сәтсіз болса, көшірмені сақтап, қате мәтінін жазып алыңыз.

X4 құрылғысын жаңарту үшін [X4 орнатқышын](https://mak-alex.github.io/folioink/kk/install/#x4) ашып, **Preview 2** көрсетілгенін тексеріңіз. X4 құрылғысында Wi-Fi арқылы жаңарту жоқ. X4 үшін екі жарамды қолданба, дәл сәйкес бөлімдер кестесі және реттік нөмірлері әртүрлі екі расталған жүктеу жазбасы қажет. Орнатқыш тек белсенді қолданбаны ауыстырады. Екінші бөлім, жүктеуші, бөлімдер кестесі, OTA таңдауы мен деректер сақталады. Басқа X4 құрылғысында бөлімдер кестесі өзгеше болуы мүмкін.

### X4 Preview басқаруы

Экран астындағы түймелер әдепкіде солдан оңға қарай **OK**, **Артқа**, **←**, **→** ретімен орналасқан. Мәзірде көрсеткілер де, бүйір түймелері де бір жолға жылжытады. Таңдау үшін **OK** түймесін басыңыз.

Бос сөреде **Кітапхананы жаңарту** тармағы таңдалады. Қайта іздеу үшін **OK** түймесін басыңыз. Одан кейін **Баптаулар** және **Тіл** жолдары бар. Ойнау үшін басты бетте **Артқа** түймесін басып, **Бөлімдер → Ойындар** тармағын таңдаңыз.

**Тілді ауыстыру.** Бос кітапханада **Refresh library** тармағынан бүйірдегі төменгі түймені екі рет басып, **Language** жолына өтіңіз. «Қазақша» үшін **OK** түймесін екі рет, «Русский» үшін бір рет басыңыз. Басты беттің кез келген жолында **Back** түймесін басып, **Sections** мәзірінен **Settings → Language** тармағын таңдаңыз. **OK** арқылы тілді ауыстырыңыз.

**Preview 2 нұсқасындағы қуат түймесі.** Ұйқы режиміне өту үшін бүйірдегі қос түйменің үстіндегі түймені қысқа басыңыз. microSD картасын шығармаңыз. Қайта бассаңыз, сол бетке, мәзірге немесе ойынға ораласыз. Құрылғыны өшіру үшін ояу кезде түймені кемінде 1,5 секунд басып тұрып, жіберіңіз. X4 жазуға болатын картаға деректерді сақтап, картаны ажыратады. USB арқылы қуат келіп тұрса, құрылғы терең ұйқыға өтеді. Қайта қосу үшін экран жаңара бастағанша түймені басып тұрып, жіберіңіз. Басты бет ашылады.

**microSD картасындағы кітаптар.** Картридер арқылы кітаптарды FAT32 картасының түбіріне не кәдімгі қалтаға, мысалы `/folioink/books/` қалтасына көшіріңіз. Картаны құрылғыны қоспай тұрып салыңыз. X4 UTF-8 кодтамасындағы TXT, мәтіні UTF-8 XHTML түрінде сақталған қорғалмаған EPUB, Picco OPUB (BFPE v3) және UTF-8 не Windows-1251 кодтамасы көрсетілген FB2 файлдарын ашады. ZIP, FB2.ZIP немесе FBZ мұрағатында бір ғана FB2 файлы болуы керек.

X4 кітаптың негізгі мәтінін көрсетеді. EPUB бөлімдері кітапта белгіленген ретпен ашылады. EPUB пен OPUB тарау бойынша оқылады. EPUB, OPUB және FB2 мұрағаттары үшін картада бос орын және жазуға рұқсат қажет. Оқу барысында X4 деректерді `/folioink/.x4-cache/` қалтасына сақтайды. Түпнұсқалар өзгермейді. XTC, мәтін ішіндегі суреттер, баспа бетінің пішімі, Wi-Fi, FolioWake, USB жинақтауышы және сенсорлық басқару қолдау таппайды.

Сөреге 64 кітапқа дейін сыяды. Кітап атауы файл атынан алынады. Іздеу тереңдігі 8 деңгеймен, жазба саны 4096-мен шектелген. Файл жолдарына 6 КиБ бөлінген. Жасырын және жүйелік қалталар ескерілмейді. **Толық емес тізім** шықса, іздеу шегіне жетті немесе картаның бір бөлігі оқылмады. Үлкен не күрделі кітаптар ашылмауы мүмкін. EPUB үшін ең көбі 768 мәтіндік бөлім, жолдар мен идентификаторларға барлығы 17 КиБ берілген.

- Басты бетте **Артқа** түймесі **Бөлімдер** мәзірін ашады. **Ойындар** тармағын таңдап, **OK** түймесін басыңыз. Кітап тізімі мен ойында алдыңғы көрсеткілер бір жолға жылжытады, бүйір түймелері бет ауыстырады. Қысқа беттен оралғанда алдыңғы жол таңдалады.
- **Баптаулар → Басты бет** тармағында **Оқып жатырмын** (соңғы үш кітапқа дейін), **Сөре** (ашық кітап бірінші тұрады) және **Классика** (реттелген тізім) бар. Қысқа не толық атауды, тілді, мәтін өлшемін және бірінші бөлімді таңдаңыз.
- **Баптаулар → Экран** бөлімінде толық тазарту жиілігін таңдаңыз. Алғашқы кадрдан кейін экран әдепкіде кескін 10 рет өзгергенде тазарады. 5, 10, 15 кадр сайын немесе әр кадрда тазартуға болады. **Авто** режимі әр аймақтың өзгерісін ескереді. Аралық ұзарса, экран сирек жыпылықтайды, бірақ мәтін іздері қалуы мүмкін. Кітапта бетті бірден жаңарту үшін **OK → Экранды тазарту** тармағын таңдаңыз. **Индикатор** басты бет пен кітапханада батарея кернеуін не тілді көрсетеді. Оны жасыруға болады.
- **Экран → Жылдамдық** бөлімінде әдепкіде **Қалыпты** режимі таңдалады. **Жылдам** режимінде түймелерді қатарынан басқанда мәзірдегі таңдау тезірек ауысады. Бір бетті аудару уақыты екі режимде де шамалас.
- **Түймелер** мәзірінде жол мен бет басқаруын ауыстыруға, әр жұптың бағытын өзгертуге, **OK** және **Артқа** түймелерін алмастыруға болады. Бастапқы басқаруды қайтару үшін **Түймелерді қалпына келтіру** тармағын таңдап, **OK** түймесін басыңыз.
- Кітапта екі жұп та бет аударады. **OK** түймесі бетбелгісі бар кітап мәзірін ашады. **Артқа** түймесі тізімге қайтарады.

**Мұқаба.** «Оқып жатырмын» немесе «Сөре» үшін **Баптаулар → Мұқаба** параметрін қосыңыз. `Автор — Атау.pbm` файлын `Автор — Атау.txt` не `Автор — Атау.fb2` файлының жанына салыңыз. Сызықшаға дейінгі мәтін автор аты болады. 64 × 96 өлшемді екілік PBM қолданыңыз. Алдымен `P4\n64 96\n` деген дәл тоғыз байттық тақырып (LF жол ауысымы, түсініктемесіз), содан кейін әр жолға сегіз байттан 768 байт пиксель жазылады. Үлкен бит сол жақта, 1 қара түсті білдіреді. Барлығы 777 байт. Жарамды файл болмаса, өрнек шығады.

**Ойындар → Вий. Үшінші қоңырау** — Гоголь шығармасының желісімен жазылған жеке хикая. Ауылды аралап, диірменшімен сөйлесіңіз. Екі жауды жеңіп, қоңырауға жетіңіз. Соққы үшін текшеде кемінде 3, қатты соққы үшін 5 түсуі керек. Бор бір соққыдан қорғайды. Диірмендегі шешіміңіз бес түрлі аяқталудың қайсысы қолжетімді болатынына әсер етеді. **Артқа** басқа жерден бұрынғы жолға қайтарады, шайқаста ойынды кідіртеді. Оралу үшін **Жалғастыру** тармағын таңдаңыз.

Жазуға болатын картада баптаулар `/folioink/settings.bin` файлына, оқу орны `/folioink/progress/` қалтасына сақталады. Сол жерде ойынның `x4-viy-1.a` және `x4-viy-1.b` файлдары кезекпен жаңартылады. X4 Preview тек кіріктірілген ойынды іске қосады. Picco құрылғысының `.fquest` модульдері мен сақтауларын орнында қалдырыңыз.

Сайт жалпыға қолжетімді Preview жинағын орнатады. USB арқылы түймелерді басқару мен экран суретін алу тек әзірлеушілерге арналған бөлек жинақта бар.
