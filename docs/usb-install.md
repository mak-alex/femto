# FolioInk · USB

[English](#english) · [Русский](#русский) · [Қазақша](#қазақша)

## English

**[Open the USB installer](https://mak-alex.github.io/folioink/install/)** on a computer using HTTPS and a browser with [Web Serial](https://developer.mozilla.org/en-US/docs/Web/API/Web_Serial_API), such as desktop Chrome. No terminal or driver supplied by FolioInk is required.

| Reader | What the installer can write |
| --- | --- |
| BOOX Picco, ESP32-S3, 16 MiB | [FolioInk 0.3.1](https://github.com/mak-alex/folioink/releases/tag/v0.3.1) in the stock application slot. The installer preserves the factory recovery image. For an existing FolioInk installation, see [Wi-Fi updates](install.md#update-over-wi-fi). |
| Original seven-button Xteink X4, ESP32-C3, SSD1677, 16 MiB | [X4 Preview](https://github.com/mak-alex/folioink/releases/tag/x4-preview-1), an experimental application for the layout observed on one X4 running CrossInk. It has a separate release channel. X3, X4 Pro and X4 Classic are unsupported. |

**Check the X4 display before connecting.** Only SSD1677 is supported. On a working CrossPoint installation with the [Display Controller field](https://github.com/crosspoint-reader/crosspoint-reader/blob/develop/src/activities/settings/AboutActivity.cpp#L148-L174), open Settings and look under About. If your firmware does not show the controller, check with the manufacturer. The installer checks the chip and flash layout. Neither the ESP32-C3 revision nor the partition table identifies the display. **Stop if you see UC8179 or UC8279, or cannot confirm SSD1677.**

### Install and check

1. Installation replaces the running application. Stock restoration is unverified. Charge the reader, back up the microSD separately and close other programs using the serial port.
2. Select the exact model on the page. Connect the powered reader with a USB-C data cable. Select its port in the browser. If the chip, security checks, image or layout do not match, stop. Do not try another model.
3. Start the backup. The installer reads all 16 MiB twice, compares both copies and validates the existing images. Save the file on your computer, wait for the download to finish and check its size. Keep it private. It belongs to this reader and may contain credentials. The installer processes the backup locally.
4. Confirm that you saved the backup and check the model again. Start installation. Keep the cable connected and the page open until the complete flash readback succeeds. Wait for the reader to restart. If verification fails, keep the backup and record the error.

The X4 profile requires two valid applications, the exact partition table and two valid, committed boot records with different sequence numbers. The installer replaces only the selected application. It preserves the other slot, bootloader, partition table, OTA selection and data. A different X4 layout can fail these checks even on the same model.

### Using X4 Preview

Put up to 64 UTF-8 TXT or unpacked UTF-8 FB2 files directly in `/folioink/books/` on a FAT32 microSD. Insert the card before boot. FB2 displays the main text. EPUB, archives, illustrations, touch, Wi-Fi, FolioWake and USB mass storage are unavailable. Use a card reader to copy files.

- **Back** on Home opens **Sections**. Initially **Games** is first. **OK** opens it. The front arrows move one row at a time. The side buttons move by page in the library and in games. At a short last page the reader remembers the previous row.
- Tap **Power** on Home for **Settings**. **Home** cycles through **Now reading** (up to three recent books), **Shelf** (current book first) and **Classic** (sorted list). Set compact or detailed titles, language, type size and the first section.
- **Buttons** swaps row and page controls, reverses either physical pair and swaps **OK** with **Back**. Tap **Power** inside **Buttons** to reset the controls. Hold **Power** for at least 1.5 seconds and release to sleep. Press it again to wake.
- In a book, use either pair to turn pages. **OK** opens the book menu with a bookmark. **Back** returns to the list.

**Covers.** Enable **Settings → Cover** for **Now reading** or **Shelf**. Place `Author — Title.pbm` beside `Author — Title.txt` or `Author — Title.fb2`. The name before the dash supplies the author. Use a 64 × 96 binary PBM with the exact nine-byte header `P4\n64 96\n` (LF line endings, no comments) and 768 bytes of pixels, eight bytes per row, most significant bit first, 1 for black. The file is 777 bytes. If it is missing or unsupported, the reader draws an ornament.

**Games → Viy. The Third Toll** opens an original short story inspired by Gogol. Search the village, question the miller and fight two enemies before ringing the bell. A strike hits on 3 or higher, a lunge on 5 or higher. Chalk blocks a hit. A choice at the mill changes the possible endings. Find all five. Back from a side location returns to the previous row. Back in a fight pauses the story. Choose **Continue** to resume.

A writable card stores settings in `/folioink/settings.bin` and book progress in `/folioink/progress/`. Two alternating files, `x4-viy-1.a` and `x4-viy-1.b`, keep game progress there. X4 Preview runs its built-in story only. Leave Picco `.fquest` files and saves in place.

## Русский

**[Откройте установщик по USB](https://mak-alex.github.io/folioink/ru/install/)** на компьютере в браузере с поддержкой [Web Serial](https://developer.mozilla.org/en-US/docs/Web/API/Web_Serial_API), например в Chrome. Используйте HTTPS. Терминал не понадобится.

| Читалка | Что установится |
| --- | --- |
| BOOX Picco, ESP32-S3, 16 МиБ | [FolioInk 0.3.1](https://github.com/mak-alex/folioink/releases/tag/v0.3.1) в штатный раздел приложения. Заводской раздел восстановления сохранится. Уже установленную FolioInk можно [обновить по Wi-Fi](install.md#update-over-wi-fi). |
| Первая Xteink X4 с семью кнопками, ESP32-C3, SSD1677, 16 МиБ | [X4 Preview](https://github.com/mak-alex/folioink/releases/tag/x4-preview-1), отдельная экспериментальная сборка. Поддерживается разметка, проверенная на одной X4 с CrossInk. Для X3, X4 Pro и X4 Classic этот образ не подходит. |

**До подключения проверьте экран X4.** Поддерживается только SSD1677. Если у вас уже работает CrossPoint, найдите в настройках раздел About и посмотрите поле [Display Controller](https://github.com/crosspoint-reader/crosspoint-reader/blob/develop/src/activities/settings/AboutActivity.cpp#L148-L174). Если прошивка не указывает контроллер, уточните его у производителя. Установщик проверяет чип и разметку памяти. По ревизии ESP32-C3 и таблице разделов определить экран нельзя. **При UC8179, UC8279 или неизвестном контроллере не устанавливайте X4 Preview.**

### Установка и проверка

1. Установка заменит текущее приложение. Возврат на заводскую прошивку не проверен. Зарядите читалку, отдельно скопируйте содержимое microSD и закройте другие программы, использующие порт.
2. На странице выберите свою модель. Подключите включённую читалку кабелем USB-C для передачи данных. Нажмите **Выбрать USB-порт** и укажите порт читалки. При ошибке проверки чипа, защиты, образа или разметки остановитесь. Не выбирайте другую модель.
3. Нажмите **Создать копию**. Установщик дважды прочитает все 16 МиБ, сверит копии и проверит образы в памяти. Сохраните файл на компьютере, дождитесь окончания загрузки и проверьте размер. Установщик обрабатывает копию локально. Не публикуйте её. Она подходит только для этой читалки и может содержать данные входа.
4. Подтвердите сохранение и ещё раз сверьте модель. Нажмите **Установить FolioInk**. Не закрывайте страницу и не отсоединяйте кабель до конца повторного чтения и проверки всей памяти. Дождитесь перезапуска. Если проверка не прошла, сохраните резервную копию и запишите текст ошибки.

Для X4 нужны два исправных приложения, точная таблица разделов и две подтверждённые записи загрузки с разными порядковыми номерами. Установщик заменит только активное приложение. Второй слот, загрузчик, таблица разделов, выбор загрузки OTA и данные останутся на месте. На другой X4 разметка может отличаться.

### Как пользоваться X4 Preview

На microSD с FAT32 положите до 64 файлов TXT или FB2 без архива в кодировке UTF-8 прямо в `/folioink/books/`. Вставьте карту до включения. В FB2 показывается основной текст. В этой версии нет EPUB, архивов, иллюстраций, сенсорного ввода, Wi-Fi, FolioWake и режима USB-накопителя. Переносите файлы через картридер.

- На главном экране нажмите **Назад**, чтобы открыть **Разделы**. По умолчанию первыми идут **Игры**. Нажмите **ОК**. Передние стрелки перемещают выделение на одну строку. Боковые кнопки листают страницы библиотеки и действий в игре. При возврате с неполной страницы восстанавливается выбранная строка.
- Коротко нажмите **Питание** на главном экране, чтобы открыть **Настройки**. В пункте **Главная** доступны **Сейчас читаю** (до трёх недавних книг), **Полка** (текущая книга сверху) и **Классика** (список по алфавиту). Выберите краткие или подробные названия, язык, размер текста и первый пункт разделов.
- В **Кнопках** можно поменять местами шаг и перелистывание, развернуть направление каждой пары и обменять **ОК** и **Назад**. Короткое нажатие **Питания** в этом меню вернёт исходное управление. Для сна удерживайте **Питание** не менее 1,5 секунды и отпустите. Для пробуждения нажмите снова.
- В книге обе пары кнопок листают страницы. **ОК** открывает меню книги с закладкой. **Назад** возвращает к списку.

**Обложки.** Включите **Настройки → Обложка** для «Сейчас читаю» или «Полки». Положите `Автор — Название.pbm` рядом с `Автор — Название.txt` или `Автор — Название.fb2`. Имя автора берётся из части до тире. Формат обложки — двоичный PBM 64 × 96. Сначала идут ровно девять байт `P4\n64 96\n` (переносы LF, без комментариев), затем 768 байт пикселей по восемь на строку, старший бит слева, 1 означает чёрный. Итого 777 байт. Если обложка отсутствует или формат не подходит, появится орнамент.

**Игры → Вий. Третий звон** открывает короткую самостоятельную историю по мотивам Гоголя. Осмотрите деревню, поговорите с мельничихой и пробейтесь к колоколу через двух врагов. Для удара нужно выбросить от 3, для выпада от 5. Мел защитит от одного удара. От решения на мельнице зависят доступные финалы. Всего их пять. **Назад** возвращает из боковой локации на прежнюю строку, а во время боя ставит игру на паузу. Выберите **Продолжить**, чтобы вернуться.

Для сохранения нужна доступная для записи карта. Настройки лежат в `/folioink/settings.bin`, позиции чтения — в `/folioink/progress/`. Там же по очереди обновляются два файла игры, `x4-viy-1.a` и `x4-viy-1.b`. X4 Preview запускает только встроенную историю. Модули `.fquest` и сохранения Picco можно оставить на месте.

## Қазақша

Компьютердегі [Web Serial](https://developer.mozilla.org/en-US/docs/Web/API/Web_Serial_API) қолдайтын браузерден, мысалы Chrome арқылы **[USB орнатқышын ашыңыз](https://mak-alex.github.io/folioink/kk/install/)**. HTTPS қолданыңыз. Терминал қажет емес.

| Құрылғы | Орнатылатын нұсқа |
| --- | --- |
| BOOX Picco, ESP32-S3, 16 МиБ | [FolioInk 0.3.1](https://github.com/mak-alex/folioink/releases/tag/v0.3.1) қолданбаның бастапқы бөліміне жазылады. Зауыттық қалпына келтіру бөлімі сақталады. FolioInk орнатылған болса, [Wi-Fi арқылы жаңартуға](install.md#update-over-wi-fi) болады. |
| Жеті түймесі бар алғашқы Xteink X4, ESP32-C3, SSD1677, 16 МиБ | [X4 Preview](https://github.com/mak-alex/folioink/releases/tag/x4-preview-1) — бөлек тәжірибелік жинақ. CrossInk орнатылған бір X4 құрылғысында тексерілген бөлімдер кестесіне арналған. X3, X4 Pro және X4 Classic үшін жарамайды. |

**Қоспас бұрын X4 экран контроллерін тексеріңіз.** Тек SSD1677 қолдау табады. Егер CrossPoint қазір жұмыс істеп тұрса, баптаулардағы About бөлімінен [Display Controller](https://github.com/crosspoint-reader/crosspoint-reader/blob/develop/src/activities/settings/AboutActivity.cpp#L148-L174) жолын қараңыз. Контроллер көрсетілмесе, өндірушіден нақтылаңыз. Орнатқыш чип пен жад бөлімдерін тексереді. ESP32-C3 нұсқасы мен бөлімдер кестесі арқылы экранды анықтау мүмкін емес. **Контроллер UC8179, UC8279 болса немесе түрін білмесеңіз, X4 Preview орнатпаңыз.**

### Орнату және тексеру

1. Орнату кезінде қолданыстағы қолданба ауысады. Зауыттық нұсқаға қайтару тексерілмеген. Құрылғыны қуаттаңыз, microSD ішіндегісін бөлек көшіріңіз. Портты пайдаланатын басқа бағдарламаларды жабыңыз.
2. Беттен құрылғыңыздың үлгісін таңдаңыз. Қосулы құрылғыны дерек тасымалдайтын USB-C кабелімен жалғаңыз. Браузерден құрылғының портын таңдаңыз. Чип, қорғаныс, файл не бөлімдер тексеруден өтпесе, тоқтаңыз. Өзге үлгіні таңдамаңыз.
3. Сақтық көшірмені жасаңыз. Орнатқыш барлық 16 МиБ жадты екі рет оқиды, көшірмелерін салыстырады және бағдарламаларды тексереді. Файлды компьютерге сақтап, жүктеу аяқталған соң көлемін тексеріңіз. Көшірме компьютерде өңделеді. Ол тек осы құрылғыға арналған және кіру деректерін қамтуы мүмкін. Оны жарияламаңыз.
4. Көшірмені сақтағаныңызды растап, үлгіні қайта тексеріңіз. Орнатуды бастаңыз. Жад толық оқылып, тексеріліп болғанша бетті жаппаңыз, кабельді ажыратпаңыз. Құрылғының қайта қосылуын күтіңіз. Тексеру сәтсіз болса, көшірмені сақтап, қате мәтінін жазып алыңыз.

X4 үшін екі жарамды қолданба, дәл сәйкес бөлімдер кестесі және реттік нөмірлері әртүрлі екі расталған жүктеу жазбасы қажет. Орнатқыш тек белсенді қолданбаны ауыстырады. Екінші бөлім, жүктеуші, бөлімдер кестесі, OTA таңдауы мен деректер сақталады. Басқа X4 құрылғысында бөлімдер кестесі өзгеше болуы мүмкін.

### X4 Preview басқаруы

FAT32 пішіміндегі microSD картасының `/folioink/books/` қалтасына UTF-8 кодтамасындағы TXT немесе мұрағатталмаған FB2 файлдарын салыңыз. Шегі 64 кітап. Картаны құрылғыны қоспай тұрып салыңыз. FB2 кітабының негізгі мәтіні көрсетіледі. Бұл нұсқада EPUB, мұрағаттар, суреттер, сенсорлық басқару, Wi-Fi, FolioWake және USB жинақтауышы жоқ. Файлдарды картридермен көшіріңіз.

- Басты бетте **Артқа** түймесі **Бөлімдер** мәзірін ашады. Әдепкіде **Ойындар** бірінші тұрады. **OK** түймесін басыңыз. Алдыңғы көрсеткілер бір жолға жылжытады. Бүйір түймелері кітапхана мен ойын әрекеттерінің беттерін ауыстырады. Қысқа беттен оралғанда алдыңғы жол таңдалады.
- Басты бетте **Қуат** түймесін қысқа басып, **Баптаулар** мәзірін ашыңыз. **Басты бет** тармағында **Оқып жатырмын** (соңғы үш кітапқа дейін), **Сөре** (ашық кітап бірінші тұрады) және **Классика** (реттелген тізім) бар. Қысқа не толық атауды, тілді, мәтін өлшемін және бірінші бөлімді таңдаңыз.
- **Түймелер** мәзірінде жол мен бет басқаруын ауыстыруға, әр жұптың бағытын өзгертуге, **OK** және **Артқа** түймелерін алмастыруға болады. Сол мәзірде **Қуат** түймесін қысқа бассаңыз, бастапқы басқару қалпына келеді. Ұйқы үшін **Қуат** түймесін кемінде 1,5 секунд ұстап, жіберіңіз. Ояту үшін қайта басыңыз.
- Кітапта екі жұп та бет аударады. **OK** түймесі бетбелгісі бар кітап мәзірін ашады. **Артқа** түймесі тізімге қайтарады.

**Мұқаба.** «Оқып жатырмын» немесе «Сөре» үшін **Баптаулар → Мұқаба** параметрін қосыңыз. `Автор — Атау.pbm` файлын `Автор — Атау.txt` не `Автор — Атау.fb2` файлының жанына салыңыз. Сызықшаға дейінгі мәтін автор аты болады. 64 × 96 өлшемді екілік PBM қолданыңыз. Алдымен `P4\n64 96\n` деген дәл тоғыз байттық тақырып (LF жол ауысымы, түсініктемесіз), содан кейін әр жолға сегіз байттан 768 байт пиксель жазылады. Үлкен бит сол жақта, 1 қара түсті білдіреді. Барлығы 777 байт. Жарамды файл болмаса, өрнек шығады.

**Ойындар → Вий. Үшінші қоңырау** — Гоголь шығармасының желісімен жазылған жеке хикая. Ауылды аралап, диірменшімен сөйлесіңіз. Екі жауды жеңіп, қоңырауға жетіңіз. Соққы үшін текшеде кемінде 3, қатты соққы үшін 5 түсуі керек. Бор бір соққыдан қорғайды. Диірмендегі шешіміңіз бес түрлі аяқталудың қайсысы қолжетімді болатынына әсер етеді. **Артқа** басқа жерден бұрынғы жолға қайтарады, шайқаста ойынды кідіртеді. Оралу үшін **Жалғастыру** тармағын таңдаңыз.

Жазуға болатын картада баптаулар `/folioink/settings.bin` файлына, оқу орны `/folioink/progress/` қалтасына сақталады. Сол жерде ойынның `x4-viy-1.a` және `x4-viy-1.b` файлдары кезекпен жаңартылады. X4 Preview тек кіріктірілген ойынды іске қосады. Picco құрылғысының `.fquest` модульдері мен сақтауларын орнында қалдырыңыз.
