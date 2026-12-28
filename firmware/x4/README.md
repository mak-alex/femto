# FolioInk · Xteink X4 · ESP32-C3

[English](#english) · [Русский](#русский) · [Қазақша](#қазақша) · [Board notes](#board-notes)

| English | Русский | Қазақша |
| :---: | :---: | :---: |
| ![Home preview](reader/screens/en-home.png) | ![Главная в симуляторе](reader/screens/ru-home.png) | ![Симулятордағы басты бет](reader/screens/kk-home.png) |
| ![Library preview](reader/screens/en-library.png) | ![Библиотека в симуляторе](reader/screens/ru-library.png) | ![Симулятордағы кітапхана](reader/screens/kk-library.png) |

## English

**Experimental firmware for the original seven-button X4 with ESP32-C3 and SSD1677.** The pictures above are simulator frames. X4 units with a UC8179 panel, X4 Classic V2, X4 Pro, X3 and BOOX Picco require different firmware. There is no OTA on X4. Keep a verified full backup before any trial. The USB installer profile is limited to a known 16 MiB layout with two confirmed app slots. Keep the existing partition table and stop if validation fails. See [build and test](#build) for local development. The physical X4 test used `esptool` and verified a full flash readback. Browser writes were tested only in an emulator. Restoring the original firmware remains untested.

**[X4 Preview 2](https://github.com/mak-alex/folioink/releases/tag/x4-preview-2) · [USB installation](../../docs/usb-install.md#english).** The simulator images above show the new hinted fonts. Two direction presses already queued in a list or menu can move the selection twice in one refresh. Each page turn still gets its own frame. In **Settings → Display → Full refresh**, press **OK** after **Every 5 frames** to select **Auto**. The display clears on the tenth change in any 32 × 32 pixel area, or on the next change after 15 fast updates, whichever comes first. Your saved interval stays in effect until you change it.

**Speed** is the fourth item under **Settings → Display**. **Fast** speeds up consecutive menu moves. Single page turns take about the same time at both speeds. **Normal** is the default. Press **OK** to switch to **Fast**. Faint traces may remain. Use **Refresh now** to clear them or press **OK** on **Speed** to go back to **Normal**. The card saves speed separately from the refresh interval and Auto. For cleaner text, choose **Every 5 frames**. [Good Display](https://www.good-display.com/product/957.html) recommends a full refresh after five consecutive partial or fast updates on the GDEQ0426T82.

**Power.** Use the button above the side rocker. Sleep, wake and shutdown were confirmed on one physical X4.

- **Sleep and resume.** Tap once to sleep. A moon appears at the bottom of the current screen. Leave the microSD inserted. Tap again to return to the same page, menu or game.
- **Shut down.** While awake, hold for at least 1.5 seconds and release. The reader saves progress to a writable microSD and unmounts the card. If saving fails, a warning stays on the screen. If USB keeps supplying power, the X4 enters deep sleep.
- **Start again.** Hold until the screen starts refreshing, then release. The X4 starts on Home. Open your book to resume at the saved page.

**Settings.** On Home, press **Back** to open **Sections** and choose **Settings**.

1. Insert the microSD before power-on. Choose **Settings → Refresh library** to scan again. Books in `/folioink/books/` have priority if the shelf fills up. Name files `Author — Title.txt` to display the author separately.
2. By default, the four buttons below the screen are **OK**, **Back**, **←** and **→** from left to right. **← / →** select a row. In a list of books, **side up / down** change pages of seven books and remember the row across a short last page. **OK** opens a book. Both pairs turn pages in a book. Press **OK** again for the reading menu for text size, language and one bookmark per book. The bottom row shows two pairs of actions in physical button order. Inactive buttons have no label.
3. On Home, **Back** opens Sections. **Back** again returns to the same row. By default **Back → OK** opens *Viy. The Third Toll*, even on an empty card. This X4 story has five endings. It saves automatically on a writable card. Without a card it runs only in memory.
4. On Home, press **Back** and choose **Settings** in **Sections**. Use **OK** to cycle between *Now reading*, *Shelf* and *Classic*, switch title wrapping and change the first section. Enable **Cover** for the lead book in the first two themes. Put a [64 × 96 PBM](#pbm) beside the book, e.g. `Lake.fb2` and `Lake.pbm`. Missing or invalid covers use an ornament.
5. Under **Buttons**, swap the roles of the front and side keys, reverse either physical pair and swap **OK** with **Back**. To restore the default layout, select **Reset buttons** and press **OK**.
6. **Settings → Display → Full refresh** changes how often the panel clears faint traces. The first frame refreshes fully. The default is every 10 changed frames, including menu changes. **OK** cycles through 10, 15, every time, 5 and Auto. An unchanged frame skips the display update. **Refresh now** forces a full refresh. In a book, press **OK**, then choose **Refresh now** to return to a clean page.
7. **Display → Indicator** shows voltage by default, falling back to the language if calibration is unavailable. Choose **Language** or **Hidden** to change the header on Home and in the library.

**Empty shelf.** Use the arrows or side buttons to select **Refresh library**, **Settings** or **Language**, then press **OK**. To play, press **Back** on Home, choose **Games** in **Sections** and press **OK**. The game is available without books or a card.

**Reading on the X4.** This experimental build opens UTF-8 TXT, FB2 (UTF-8 or declared Windows-1251), unencrypted EPUB and OPUB (BFPE v3) directly on a FAT32 microSD. A ZIP, FB2.ZIP or FBZ must contain exactly one FB2. Copy the original files to the card root or a regular folder. Select **Refresh library** and open a book with **OK**.

EPUB, OPUB and archives need free space on a writable card. The X4 reads the selected chapter or FB2 in chunks and caches them in `/folioink/.x4-cache/`. The originals stay intact. You can remove that folder with the X4 off. Reading rebuilds it as needed. Progress is approximate. The reader displays text without embedded images or interactive links.

On one physical X4, the library listed six EPUB files. Testing included opening a large omnibus, turning a page and returning to the exact previous frame. The debug build accepted USB key commands and returned 480 × 800 frames with matching CRC-32.

Preferences and recent books use `/folioink/settings.bin`. Reading progress, bookmarks and game saves use `/folioink/progress/`. The progress bar uses text position.

The scan skips dotfiles and common system folders. It checks up to 4,096 entries and 8 folder levels, with a 4 KiB queue for pending folders. The shelf holds up to 64 books and 6 KiB of relative paths. Use files below 2 GiB and UTF-8 paths shorter than 256 bytes including `/sdcard/`. FB2 support covers main body text. XTC, Wi-Fi, USB mass storage and touch are unavailable.

## Русский

**Экспериментальная прошивка для первой X4 на ESP32-C3 с экраном SSD1677 и семью кнопками.** Снимки выше сделаны в симуляторе. Для X4 с экраном UC8179, X4 Classic V2, X4 Pro, X3 и BOOX Picco нужны другие прошивки. Обновлений по воздуху на X4 нет. До установки сохраните проверенную полную копию памяти. Профиль USB-установщика рассчитан на известную разметку 16 МиБ с двумя подтверждёнными разделами приложения. Сохраните таблицу разделов. При ошибке проверки остановитесь. Для разработки см. [сборку и тесты](#build). На физической X4 прошивку записали через `esptool` и проверили полным чтением флеш-памяти. Запись из браузера проверяли только в эмуляторе. Возврат к исходной прошивке не проверяли.

**[X4 Preview 2](https://github.com/mak-alex/folioink/releases/tag/x4-preview-2) · [Установка по USB](../../docs/usb-install.md#русский).** На снимках симулятора выше видны шрифты с новым хинтингом. Если в очереди уже есть два нажатия стрелок, список или меню может показать оба шага за одно обновление. При чтении каждая страница отображается отдельно. В разделе **Настройки → Экран → Очистка** нажмите **OK** после пункта **Каждые 5 кадров**, чтобы выбрать **Авто**. Экран очистится при десятом изменении любого участка 32 × 32 пикселя или при первом изменении после 15 быстрых обновлений, смотря что наступит раньше. Прежняя настройка сохраняется, пока вы её не измените.

**Скорость** — четвёртый пункт в разделе **Настройки → Экран**. Быстрый режим ускоряет серию нажатий в меню. Время отдельного перелистывания почти не меняется. По умолчанию выбрана **Обычная**. Нажмите **OK**, чтобы выбрать **Быстрая**. Могут остаться следы предыдущего текста. Их убирает команда **Очистить экран**. Повторное нажатие **OK** на строке **Скорость** вернёт обычный режим. Скорость сохраняется на карте отдельно от интервала и режима «Авто». Для более чистого изображения выберите **Каждые 5 кадров**. Для панели GDEQ0426T82 [Good Display](https://www.good-display.com/product/957.html) рекомендует полную очистку после пяти быстрых или частичных обновлений подряд.

**Питание.** Кнопка находится над боковой качелькой. Сон, пробуждение и выключение проверены на одной физической X4.

- **Сон и пробуждение.** Коротко нажмите кнопку для сна. Внизу экрана появится полумесяц. Оставьте microSD в читалке. Ещё одно нажатие вернёт вас на ту же страницу, в меню или игру.
- **Выключение.** На активном экране удерживайте кнопку не менее 1,5 секунды и отпустите. Читалка сохранит прогресс, если на microSD можно писать, и отключит карту. При ошибке сохранения на экране останется предупреждение. Если питание по USB сохраняется, X4 перейдёт в глубокий сон.
- **Включение.** Удерживайте кнопку до начала обновления экрана и отпустите. Появится главная. Откройте книгу, чтобы вернуться к сохранённой странице.

**Настройки.** На главной нажмите **Назад** и в меню **Разделы** выберите **Настройки**.

1. Вставьте microSD до включения. Для повторного поиска выберите **Настройки → Обновить библиотеку**. При заполнении полки приоритет получают книги из `/folioink/books/`. Чтобы показать автора отдельно, назовите файл `Автор — Название.txt`.
2. По умолчанию кнопки под экраном слева направо — **OK**, **Назад**, **←** и **→**. Стрелки выбирают строку. В списке книг **боковые кнопки** переключают страницы по семь книг. При возврате с неполной страницы восстанавливается строка. **OK** открывает книгу. Обе пары кнопок листают страницы. Повторное нажатие **OK** открывает меню чтения с размером текста, языком и одной закладкой на книгу. Внизу экрана две пары подсказок в одной строке повторяют расположение кнопок. У неактивных кнопок нет подписи.
3. На главной **Назад** открывает «Разделы». Ещё одно нажатие возвращает на ту же строку. По умолчанию **Назад → OK** открывает «Вий. Третий звон» даже с пустой картой. У истории для X4 пять концовок. Игра сохраняется автоматически при доступной записи на карту. Без карты она остаётся только в памяти.
4. На главной нажмите **Назад** и в «Разделах» выберите **Настройки**. В настройках кнопка **OK** меняет тему («Сейчас читаю», «Полка», «Классика»), длину названий с автопереносом и первый пункт разделов. «Обложка» действует на главную карточку в первых двух темах. Положите рядом с книгой [PBM размером 64 × 96](#pbm), например `Озеро.fb2` и `Озеро.pbm`. Если подходящей картинки нет, появится орнамент.
5. В разделе «Кнопки» можно поменять местами стрелки и боковые клавиши, изменить направление каждой пары, переставить **OK** и **Назад**. Для возврата к исходной раскладке выберите «Сбросить кнопки» и нажмите **OK**.
6. В разделе **Настройки → Экран → Очистка** выберите, как часто убирать следы прошлого изображения. Первый кадр обновляется полностью, затем по умолчанию каждый десятый изменившийся кадр, включая меню. Кнопка **OK** переключает варианты по кругу — 10, 15, каждый раз, 5, Авто. Если изображение прежнее, экран не обновляется. Команда **Очистить экран** принудительно обновляет весь кадр. В книге нажмите **OK**, затем выберите **Очистить экран**. Меню закроется на той же странице.
7. Пункт **Экран → Индикатор** по умолчанию показывает напряжение батареи. Если калибровки нет, виден язык. Можно выбрать **Язык** или **Скрыт** для шапки главной и библиотеки.

**Пустая полка.** Стрелками или боковыми кнопками выберите **Обновить библиотеку**, **Настройки** или **Язык** и нажмите **OK**. Для запуска игры на главной нажмите **Назад**, в «Разделах» выберите **Игры** и нажмите **OK**. Играть можно даже без книг и карты.

**Чтение на X4.** Эта экспериментальная сборка открывает прямо с microSD FAT32 файлы TXT в UTF-8, FB2 в UTF-8 или с объявленной кодировкой Windows-1251, незащищённые EPUB и OPUB (BFPE v3). В ZIP, FB2.ZIP или FBZ должна быть ровно одна книга FB2. Положите исходные файлы в корень карты или обычную папку. Выберите **Обновить библиотеку** и откройте книгу кнопкой **OK**.

Для EPUB, OPUB и архивов нужна карта со свободным местом и доступом к записи. X4 читает выбранную главу или FB2 порциями и сохраняет кэш в `/folioink/.x4-cache/`. Исходники остаются без изменений. При выключенной читалке эту папку можно удалить. При чтении кэш заполнится заново. Процент прочитанного приблизительный. Читалка показывает текст без встроенных картинок и интерактивных ссылок.

На одной физической X4 библиотека показала шесть EPUB. Проверили открытие большого сборника, перелистывание и возврат к предыдущей странице с точным совпадением кадра. Отладочная сборка приняла команды кнопок по USB и передала кадры 480 × 800 с верной CRC-32.

Настройки и недавние книги хранятся в `/folioink/settings.bin`, позиции чтения, закладки и сохранения игры — в `/folioink/progress/`. Процент чтения рассчитывается по позиции в тексте.

Поиск пропускает имена с точкой в начале и типовые системные папки. Ограничения поиска — 4096 записей, 8 уровней вложенности и 4 КиБ на очередь папок. На полке помещается до 64 книг и 6 КиБ относительных путей. Размер файла меньше 2 ГиБ, полный путь в UTF-8 с префиксом `/sdcard/` короче 256 байт. В FB2 читается основной текст. Нет XTC, Wi-Fi, режима USB-накопителя и сенсорного управления.

## Қазақша

**ESP32-C3 және SSD1677 негізіндегі жеті түймесі бар алғашқы X4 үлгісіне арналған тәжірибелік жинақ.** Жоғарыдағы суреттер симуляторда жасалды. UC8179 экраны бар X4, X4 Classic V2, X4 Pro, X3 және BOOX Picco үлгілеріне басқа микробағдарлама керек. X4 сымсыз жаңартылмайды. Орнатпас бұрын жадтың тексерілген толық көшірмесін сақтаңыз. USB орнатқышы қолданбаның екі расталған бөлімі бар белгілі 16 МиБ құрылымына арналған. Бөлімдер кестесін өзгертпеңіз. Тексеру қатесі шықса, тоқтаңыз. Әзірлеушілер үшін [құрастыру және тексеру](#build) бөлімін қараңыз. Нақты X4 құрылғысына микробағдарламаны `esptool` арқылы жазып, флеш-жадты толық қайта оқып тексердік. Браузерден жазу тек эмуляторда тексерілді. Бастапқы микробағдарламаны қалпына келтіру тексерілмеді.

**[X4 Preview 2](https://github.com/mak-alex/folioink/releases/tag/x4-preview-2) · [USB арқылы орнату](../../docs/usb-install.md#қазақша).** Жоғарыдағы симулятор суреттерінде пиксель торына тураланған қаріптер көрсетілген. Тізімде немесе мәзірде бағыт түймесін екі рет басып, екі пәрмен де кезекке түссе, құрылғы екі қадамның нәтижесін бір жаңартуда көрсете алады. Кітапта әр бет бөлек көрсетіледі. **Баптаулар → Экран → Тазарту** бөлімінде **Әр 5 кадр** мәнінен кейін **OK** түймесін басып, **Авто** режимін таңдаңыз. Кез келген 32 × 32 пиксельдік аймақ оныншы рет өзгергенде немесе 15 жылдам жаңартудан кейінгі алғашқы өзгерісте экран тазарады. Осы шарттардың қайсысы бұрын орындалса, сол кезде тазарту іске қосылады. Сақталған баптау оны өзгерткенше күшінде қалады.

**Жылдамдық** — **Баптаулар → Экран** бөлімінің төртінші тармағы. Жылдам режимде бағыт түймелерін қатарынан басқанда мәзірдегі таңдау тезірек ауысады. Бір бетті аудару уақыты екі режимде де шамалас. Әдепкіде **Қалыпты** режимі таңдалады. **Жылдам** режиміне ауысу үшін **OK** түймесін басыңыз. Алдыңғы мәтіннің іздері қалса, **Экранды тазарту** пәрменін таңдаңыз. **Жылдамдық** жолында **OK** түймесін қайта бассаңыз, қалыпты режимге ораласыз. Жылдамдық картада тазарту аралығы мен «Авто» режимінен бөлек сақталады. Мәтін анық көрінуі үшін **Әр 5 кадр** мәнін таңдаңыз. [Good Display](https://www.good-display.com/product/957.html) GDEQ0426T82 панелін қатарынан бес рет жылдам немесе ішінара жаңартқаннан кейін толық тазартуға кеңес береді.

**Қуат түймесі.** Ол бүйірдегі қос түйменің үстінде орналасқан. Ұйқы режимі, ояту және өшіру бір нақты X4 құрылғысында тексерілді.

- **Ұйқы және ояту.** Қысқа бассаңыз, құрылғы ұйқы режиміне өтеді. Экранның төменгі жағында ай белгісі көрінеді. microSD картасын шығармаңыз. Қайта бассаңыз, сол бетке, мәзірге немесе ойынға ораласыз.
- **Өшіру.** Құрылғы ояу кезде түймені кемінде 1,5 секунд басып тұрып, жіберіңіз. X4 жазуға болатын microSD картасына деректерді сақтап, картаны ажыратады. Сақтау кезінде қате шықса, экранда ескерту қалады. USB арқылы қуат келіп тұрса, X4 терең ұйқы режиміне өтеді.
- **Қосу.** Экран жаңара бастағанша түймені басып тұрып, жіберіңіз. Басты бет ашылады. Сақталған бетке оралу үшін кітапты ашыңыз.

**Баптаулар.** Басты бетте **Артқа** түймесін басып, **Бөлімдер** мәзірінен **Баптаулар** тармағын таңдаңыз.

1. Құрылғыны қоспай тұрып microSD картасын салыңыз. Қайта іздеу үшін **Баптаулар → Кітапхананы жаңарту** тармағын таңдаңыз. Сөре толса, `/folioink/books/` қалтасындағы кітаптарға басымдық беріледі. Авторды бөлек көрсету үшін файлды `Автор — Атауы.txt` деп атаңыз.
2. Әдепкіде экран астындағы түймелер солдан оңға қарай **OK**, **Артқа**, **←** және **→** болып орналасқан. Көрсеткілер бір жолға жылжытады. Кітаптар тізімінде **бүйір түймелері** жеті кітаптан тұратын беттерді ауыстырады. Соңғы қысқа беттен оралғанда бастапқы жол сақталады. Кітапты ашу үшін **OK** түймесін басыңыз. Екі жұп түйме де бет аударады. **OK** түймесін қайта басу арқылы мәтін өлшемін, тілді және әр кітапқа бір бетбелгіні таңдауға болады. Төменгі жолдағы екі жұп жазу түймелердің орналасу ретіне сай келеді. Белсенді емес түйменің жазуы болмайды.
3. Басты бетте **Артқа** түймесі «Бөлімдер» мәзірін ашады. Қайта басқанда бұрынғы жолға ораласыз. Әдепкіде **Артқа → OK** арқылы бос картамен де «Вий. Үшінші қоңырау» ойынын ашуға болады. Оқиғаның бес түрлі соңы бар. Картаға жазу мүмкін болса, ойын автоматты түрде сақталады. Картасыз ойын тек жедел жадта қалады.
4. Басты бетте **Артқа** түймесін басып, «Бөлімдер» мәзірінен **Баптаулар** тармағын таңдаңыз. «Баптаулар» ішінде **OK** арқылы «Оқып жатырмын», «Сөре», «Классика» көріністерін, атау ұзындығын және алғашқы бөлімді таңдаңыз. «Мұқаба» алғашқы екі көріністің негізгі кітабына қолданылады. [64 × 96 PBM](#pbm) файлын кітаптың жанына салыңыз. Мысалы, `Көл.fb2` және `Көл.pbm`. Сурет жарамсыз болса немесе табылмаса, өрнек шығады.
5. «Түймелер» бөлімінде алдыңғы және бүйір түймелердің қызметін ауыстыруға, әр жұптың бағытын өзгертуге және **OK** мен **Артқа** түймелерін алмастыруға болады. «Түймелерді қалпына келтіру» тармағын таңдап, **OK** түймесін бассаңыз, бастапқы баптаулар қалпына келеді.
6. **Баптаулар → Экран → Тазарту** бөлімінен алдыңғы кескіннің іздерін қаншалықты жиі тазарту керегін таңдаңыз. Алғашқы кадр толық жаңарады. Әдепкіде өзгерген әр оныншы кадрда экран тазарады. Мәзірдегі өзгерістер де саналады. **OK** арқылы 10, 15, әр жолы, 5 және Авто нұсқалары кезекпен ауысады. Кескін өзгермесе, экран жаңармайды. **Экранды тазарту** пәрмені бүкіл экранды жаңартады. Кітапта **OK** түймесін басып, **Экранды тазарту** пәрменін таңдаңыз. Мәзір жабылып, сол бет ашылады.
7. **Экран → Индикатор** әдепкіде батарея кернеуін көрсетеді. Калибрлеу қолжетімсіз болса, тіл көрсетіледі. Басты бет пен кітапхананың жоғарғы жолағы үшін **Тіл** немесе **Жасырын** нұсқасын да таңдауға болады.

**Бос сөре.** Көрсеткілермен немесе бүйір түймелерімен **Кітапхананы жаңарту**, **Баптаулар** немесе **Тіл** тармағын таңдап, **OK** түймесін басыңыз. Ойынға кіру үшін басты бетте **Артқа** түймесін басыңыз. «Бөлімдер» мәзірінде **Ойындар** тармағын таңдап, **OK** түймесін басыңыз. Кітап пен карта болмаса да ойнауға болады.

**X4 құрылғысында оқу.** Бұл тәжірибелік нұсқа FAT32 microSD картасынан UTF-8 пішіміндегі TXT, UTF-8 немесе Windows-1251 деп белгіленген FB2, қорғалмаған EPUB және OPUB (BFPE v3) файлдарын тікелей ашады. ZIP, FB2.ZIP немесе FBZ ішінде бір ғана FB2 кітабы болуы керек. Түпнұсқа файлдарды картаның түбіріне немесе кәдімгі қалтаға салыңыз. **Кітапхананы жаңарту** тармағын таңдап, кітапты **OK** арқылы ашыңыз.

EPUB, OPUB және мұрағаттарды оқу үшін картада бос орын және жазуға рұқсат қажет. X4 таңдалған тарауды немесе FB2 файлын бөліктермен оқып, `/folioink/.x4-cache/` қалтасына сақтайды. Түпнұсқа өзгермейді. X4 өшірулі кезде осы қалтаны жоюға болады. Оқығанда кэш қайта жасалады. Оқу пайызы шамамен көрсетіледі. Мәтін ішіндегі суреттер мен интерактивті сілтемелер көрсетілмейді.

Нақты бір X4 құрылғысының кітапханасында алты EPUB көрінді. Үлкен жинақты ашып, бетін аударып, алдыңғы бетке қайтқанда кадрдың дәл сәйкес келетіні тексерілді. Жөндеу нұсқасы USB арқылы түйме командаларын қабылдап, CRC-32 мәні сәйкес келетін 480 × 800 кадрларын жіберді.

Баптаулар мен соңғы кітаптар `/folioink/settings.bin` файлында сақталады. Оқу орны, бетбелгілер және ойын күйі `/folioink/progress/` қалтасында сақталады. Оқу пайызы мәтіндегі орынға қарай есептеледі.

Іздеу атауы нүктеден басталатын файлдар мен қалталарды және кең тараған жүйелік қалталарды өткізіп жібереді. Іздеу шегі — 4096 жазба, 8 деңгей және қалталар кезегіне 4 КиБ. Сөреге 64 кітапқа дейін сыяды, салыстырмалы жолдарға 6 КиБ бөлінген. Файл көлемі 2 ГиБ-тан, ал `/sdcard/` префиксі бар UTF-8 жолы 256 байттан аз болуы керек. FB2 кітабының негізгі мәтіні ғана көрсетіледі. XTC, Wi-Fi, USB жинақтауышы және сенсорлық басқару әзірге қолжетімсіз.

## Format limits

| Format | X4 Preview |
| --- | --- |
| FB2 | UTF-8, Windows-1251 · first `body` |
| FB2.ZIP, FBZ, ZIP | 1 × FB2 |
| EPUB | 2/3 · XHTML · ≤768 spine entries |
| OPUB | BFPE v3 · ≤4,096 chapters · ≤128 MiB |
| ZIP, EPUB | ZIP32 · Stored / Deflate · ≤2,048 entries · ≤128 MiB total · ≤32 MiB per entry · UTF-8 paths ≤511 bytes |

**EN** · A cache entry can hold up to 32 MiB. With many chapters, the address space per chapter shrinks to just under 4 MiB at 768 chapters and 1 MiB at 4,096. The reader rejects encrypted archives, unsafe paths and excessive compression. A corrupt ZIP may fail partway through a book because the CRC is checked as each entry finishes.

**RU** · На один файл кэша отводится до 32 МиБ. В книгах с 768 главами на главу доступно чуть меньше 4 МиБ, с 4096 главами — чуть меньше 1 МиБ. Читалка отклоняет зашифрованные архивы, небезопасные пути и чрезмерно сжатые данные. Проверка CRC завершается в конце каждой записи ZIP, поэтому ошибка повреждённого архива может проявиться в процессе чтения.

**KK** · Бір кэш файлына 32 МиБ-қа дейін орын беріледі. 768 тарауы бар кітапта бір тарауға 4 МиБ-тан сәл аз, ал 4096 тарауы бар кітапта 1 МиБ-тан сәл аз орын қалады. Шифрланған мұрағаттар, қауіпті жолдар мен тым қатты сығылған деректер қабылданбайды. CRC әр ZIP жазбасының соңында тексеріледі. Зақымдалған мұрағаттың қатесі оқу кезінде анықталуы мүмкін.

## Build

Linux · Bash · C compiler · Python 3 · rustup stable · Podman · ESP-IDF 5.5.2

```sh
rustup target add --toolchain stable riscv32imc-unknown-none-elf
podman pull docker.io/espressif/idf:v5.5.2
cargo +stable fetch --locked --manifest-path firmware/x4/reader/Cargo.toml
./firmware/x4/tests/run
python3 firmware/x4/tests/test_debug.py
python3 firmware/x4/tests/test_sim.py
cargo +stable test --locked --offline --manifest-path firmware/x4/reader/Cargo.toml
cargo +stable run --locked --offline --manifest-path firmware/x4/reader/Cargo.toml --example preview
./scripts/build-x4
```

The first three commands fetch prerequisites, including the locked `adler2` dependency of the vendored `miniz_oxide`. The build runs Cargo offline and ESP-IDF with networking disabled. Set `FOLIOINK_X4_IDF_IMAGE` for a local ESP-IDF 5.5.2 image. The normal build exports `output/x4/folioink-x4.bin` with the preview tag from [version.txt](version.txt) in the ESP application descriptor. The debug image keeps the version `x4-dev`. The build checks the ESP32-C3 image header, application name, version, appended digest and USB debug mode. The SDK's generated partition table in `target/x4-idf/` is a build-time size check. It does not describe the device. Never install it or use the SDK's default flash offsets.

The preview example runs the same reader and keys on a temporary card with fictional titles and authors. It exports PBM frames to `firmware/x4/reader/target/preview/` in all three languages.

For a longer read test, copy your samples into a dedicated folder and run the following from the repository root. The test works on private temporary copies, reports counts and timings, and omits book names and text. Add `FOLIOINK_X4_INDEX=0` to select only the first book.

```sh
FOLIOINK_X4_BOOKS=/path/to/test/books FOLIOINK_X4_PAGES=32 cargo +stable test --manifest-path firmware/x4/reader/Cargo.toml --release --offline --locked native_books_on_test_card -- --ignored --nocapture
```

### Desktop simulator

Run from the repository root with Python 3.10+ and Rust stable. The window needs GTK 4.6+ and PyGObject. Add `--out` or `--frame` for headless capture with the Python standard library. The simulator runs the same Rust reader against a temporary copy of a local book folder (up to 4,096 entries and 1 GiB). No USB, panel timing or battery simulation. To test the empty shelf, omit `--card`.

Запускайте из корня проекта. Симулятор открывает временную копию папки книг без подключения X4. Для окна нужны GTK 4.6+ и PyGObject. С параметром `--out` он сохраняет начальный кадр и все нажатия в PNG. `--frame` сохраняет только последний кадр в PNG или PBM. Время обработки на компьютере не включает обновление экрана E Ink.

Симулятор кітаптар қалтасының уақытша көшірмесін ашады. X4 құрылғысы қажет емес. Терезе үшін GTK 4.6+ және PyGObject орнатыңыз. `--out` алғашқы кадр мен әр басудан кейінгі кадрларды PNG пішімінде сақтайды. `--frame` тек соңғы кадрды PNG немесе PBM пішімінде сақтайды.

```sh
./scripts/x4-sim
./scripts/x4-sim --card "$HOME/Books" --keys back ok --out /tmp/x4-frames --timings
./scripts/x4-sim --keys back --frame /tmp/x4-sections.pbm
./scripts/x4-sim --keys settings sleep wake shutdown wake --out /tmp/x4-power
```

Keyboard · **Enter** = OK · **Esc** = Back · **← →** = front arrows · **↑ ↓** = side keys · **S** = Settings from Home · **P** = sleep, wake or start · **O** = shut down.

Use `sleep` and `wake` for the same short press (8). Use `shutdown` (10) while awake, then `wake` for a fresh start. The simulator keeps running. In scripts, `settings` and the older `power` both send the virtual shortcut 7. Only the simulator accepts 8 and 10.

**S** открывает настройки с главной. **P** (`sleep` или `wake`) имитирует короткое нажатие. **O** (`shutdown`) выключает виртуальную читалку. Для запуска с главной нажмите **P**. В сценариях `power` по-прежнему означает `settings` (7). Сон и выключение через USB недоступны.

**S** басты беттен баптауларды ашады. **P** (`sleep` немесе `wake`) қысқа басуды қайталайды. **O** (`shutdown`) виртуалды құрылғыны өшіреді. Басты беттен қайта бастау үшін **P** түймесін басыңыз. Сценарийлердегі `power` бұрынғыдай `settings` (7) пәрменіне сәйкес келеді. USB арқылы ұйқы режиміне өткізуге немесе өшіруге болмайды.

### USB diagnostics / Диагностика USB / USB диагностикасы

**Debug build only.** Enable local USB commands explicitly. On Linux the script checks Espressif USB Serial/JTAG `303a:1001` and requires a valid X4 reply before sending keys. The ordinary X4 build leaves this protocol out. Keep frames private as they can contain text and book names.

**Только отладочная сборка.** Команды доступны при явном включении USB-отладки. Укажите порт X4. `--timings` показывает время обработки и расход памяти. В отладочной сборке отдельно видны объём данных в байтах и время передачи, обновления и отключения питания панели в микросекундах. На снимках могут быть названия и текст книг. Выбирайте новые имена файлов и храните их локально.

**Тек жөндеу нұсқасы.** USB командаларын бөлек қосып, X4 портын көрсетіңіз. `--timings` өңдеу уақыты мен жад көрсеткіштерін шығарады. Жөндеу нұсқасында дерек көлемі байтпен, жіберу, жаңарту және панель қуатын өшіру уақыты микросекундпен бөлек көрсетіледі. Кадрларда кітап атаулары мен мәтін болуы мүмкін. Оларды жеке қалтада сақтаңыз.

```sh
FOLIOINK_X4_DEBUG=1 ./scripts/build-x4
# With the separate output/x4-debug/folioink-x4.bin build already running
./scripts/x4-debug --port /dev/ttyACM0 ping
./scripts/x4-debug --port /dev/ttyACM0 --timings key back ok
./scripts/x4-debug --port /dev/ttyACM0 frame /tmp/x4-game.png
./scripts/x4-debug --port /dev/ttyACM0 scenario back frame=/tmp/x4-menu.pbm
# From Home, open Settings. Repeat at each speed with the same refresh interval.
./scripts/x4-debug --port /dev/ttyACM0 key settings
./scripts/x4-debug --port /dev/ttyACM0 --timings scenario pair=down pair=up
```

In the debug build, `--timings` also prints pixel bytes sent, transfer time, panel refresh time and panel power-down time in microseconds. Frame comparison and rotation count toward the transfer time. The `fast` tag in the log means a partial refresh at either speed. When one physical input triggers a second queued move before panel power-down, the log combines both frames.

**Pair test.** In a menu or All Books, `pair=down` sends one command simulating a second Down press during the first update. Use `left`, `right`, `up` or `down`. Compare the sum of `reader_ms + eink_ms` across both `x4-perf` lines in Normal with the single combined line in Fast. If the first update is a full refresh, Fast also reports two lines.

**Проверка двойного нажатия.** В меню или разделе «Все книги» команда `pair=down` имитирует второе нажатие во время первого обновления. Начните с верхней строки настроек. Сложите `reader_ms + eink_ms` по двум строкам `x4-perf` в обычном режиме и сравните с одной общей строкой в быстром. При полной очистке на первом шаге в обоих режимах будет две строки.

**Қос басуды тексеру.** Мәзірде немесе «Барлық кітаптар» бөлімінде `pair=down` пәрмені алғашқы жаңарту кезінде түймені екінші рет басуды имитациялайды. Баптаулардың бірінші жолынан бастаңыз. Қалыпты режимдегі екі `x4-perf` жолының `reader_ms + eink_ms` мәндерін қосып, жылдам режимдегі бір жолдың мәнімен салыстырыңыз. Бірінші қадамда экран толық тазарса, екі режимде де екі жол шығады.

The CLI accepts only `ping`, key presses, direction pairs and explicit frame requests. Each step waits for its own acknowledgement. New 480 × 800 PNG/PBM files are written only after the row count and CRC-32 match. A timeout never repeats a command. Keys 1–6 are `left right up down ok back` before remapping. Key 7 (`settings`, also `power`) is a virtual shortcut to Settings from Home. USB cannot put the X4 to sleep or shut it down.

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
| SSD1677 | CS 21, D/C 4, reset 5, BUSY 6 | SPI mode 0 at 10 MHz in Preview 2 (8 MHz in Preview 1). BUSY high, bounded waits, differential B/W updates between full clears. Use USB Serial/JTAG for logs because UART0 TX shares GPIO21. |
| Front keys | ADC1 GPIO1 | Measured left to right on the tested X4. OK ≈3594, Back ≈2749, left ≈1529, right ≈6. |
| Side keys | ADC1 GPIO2 | Up ≈2205, down ≈3. Both ladders use raw 12-bit conversions at 12 dB. |
| Battery | ADC1 GPIO0 | 2:1 divider, average of eight samples with ESP-IDF curve calibration. Reject missing calibration or values outside 2.8–4.4 V. The icon scales linearly over 3.3–4.2 V. |
| Power | 3, latch 13 | Active low key. Keep the latch high during light sleep. On shutdown, save progress and unmount the card before releasing the latch. Use deep sleep if USB still supplies power. |

The 24 KiB main task serializes Rust and C calls. Two 48,000-byte buffers hold the current 1-bit portrait page and the last successfully displayed frame. In Preview 2, the driver rotates 8 × 8 tiles through a 1,600-byte DMA buffer for the 800 × 480 panel. It sends the changed window and restores the previous window in controller RAM as needed. The SSD1677 still runs its differential waveform across the panel. Identical frames skip panel traffic unless a manual clear was requested. A full update resets the frame counter and all 375 one-byte area counters used by Auto. After a failed transfer the driver attempts a full redraw. Simulator output alone cannot verify panel polarity or refresh quality.

Buttons are enabled after the first display attempt and require a clean release before input. The task samples every 20 ms and debounces for 40 ms. USB Serial/JTAG logs one front and side ADC pair per stable press. Physical codes 1–7 correspond to left, right, up, down, OK, Back and Power before remapping. Code 9 marks an unrecognized press and never reaches the UI. In Preview 2, releasing Power sends code 8 for light sleep or code 10 for shutdown after at least 1.5 seconds. The wake press must be released before the next key can register.

After the first successful frame and on each manual library scan, the serial log shows only extension counts (TXT, FB2, EPUB, FB2.ZIP including FBZ, other ZIP, XTC including XTCH and XTH), other files, hidden or reserved entries and skipped items or incomplete scans (`cut`). No card paths or book titles are logged. If the scan is limited, the counts describe only the entries examined. A ZIP extension by itself cannot confirm that an archive contains a book.

Single presses work the same in **Normal** and **Fast**. Every standalone or first partial update uses `0xFC` and reads the panel temperature. In **Fast** mode, if a second direction press arrives during a partial update in a menu or All Books, the panel can stay powered for that second partial update only (`0x1C`). The driver never waits for another press. Home, reading, gameplay, error states and ordinary USB key commands are excluded. The debug-only `PAIR` command simulates this timing.

### X4 measurements · Development builds

These results cover **Normal** speed. We compared two USB debug builds on one X4 using the same microSD, cached large EPUB, 24 px text and fixed 10-frame interval. USB commands sent one key at a time. Total time is `reader_ms + eink_ms` through panel power-down, excluding the wait for input. Parentheses show the reader time alone.

| Action | Before | After |
| --- | ---: | ---: |
| Open the cached book, same result after boot and on reopening | 2,079 ms (1,064 ms) | 1,391 ms (504 ms) |
| Turn a page, median of four side-key presses forward and four back | 1,060 ms (47 ms) | 950 ms (35.5 ms) |
| Move in Settings, median of 15 partial updates | 1,019 ms | 860 ms |
| Pixel data per partial update in Settings, median | 96,000 bytes | 17,632 bytes |
| All 16 Settings moves, eight down and eight up including one full refresh | 19,425 ms | 17,010 ms |

The median includes the first page turn, which took 1,090 ms on the optimized build. Returning to the starting page reproduced the original frame.

On the physical X4 with **Auto** enabled, median time per pair fell from **1,717 ms in Normal to 1,310 ms in Fast** (24% less). After a manual clear, we returned to Settings with Display selected and ran three `pair=up` commands followed by three `pair=down` commands per mode. USB simulated the second press during the first update. No full refresh occurred in the 12 moves. USB frames matched across modes at the start, midpoint and end, but cannot show panel ghosting. Fast does not speed up single presses.
