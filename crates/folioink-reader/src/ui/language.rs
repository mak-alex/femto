//! Menu strings are compiled into both frontends. Only labels are translated:
//! a book title, excerpt or user-entered text is never used as a message key.
use crate::{
    layout::Hyphenation,
    state::{GestureAction, SyncConflict},
};

/// Language of the reader controls. Independent of the book's language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "ru")]
    Russian,
    #[serde(rename = "kk")]
    Kazakh,
}

impl Language {
    pub const ALL: [Self; 3] = [Self::English, Self::Russian, Self::Kazakh];

    /// Localize FictionBook genre codes while preserving custom labels.
    pub fn genre(self, code: &str) -> &str {
        match self {
            Self::English => code,
            Self::Russian => crate::genres::russian(code),
            Self::Kazakh => crate::genres::kazakh(code),
        }
    }

    pub const fn code(self) -> &'static str {
        self.tr3("ru", "en", "kk")
    }

    pub const fn native_name(self) -> &'static str {
        self.tr3("Русский", "English", "Қазақша")
    }

    pub const fn tr<'a>(self, ru: &'a str, en: &'a str) -> &'a str {
        self.tr3(ru, en, en)
    }

    pub const fn tr3<'a>(self, ru: &'a str, en: &'a str, kk: &'a str) -> &'a str {
        match self {
            Self::English => en,
            Self::Russian => ru,
            Self::Kazakh => kk,
        }
    }

    // Sync and Tailnet also inspect the raw status for their state machines
    // and console diagnostics. Translate known messages only at display time.
    pub(super) fn service_status(self, status: &str) -> String {
        if self == Self::English {
            return status.into();
        }
        if let Some(address) = status.strip_prefix("Address: ") {
            return if self == Self::Kazakh {
                format!("Мекенжай: {address}")
            } else {
                format!("Адрес: {address}")
            };
        }
        match status {
            "Ready" => self.tr3("Готово", status, "Дайын"),
            "Connecting" => self.tr3("Подключение", status, "Қосылуда"),
            "Waiting for request to stop" => self.tr3(
                "Ожидание отмены запроса",
                status,
                "Сұраудың тоқтауын күтуде",
            ),
            "Account verified" => self.tr3("Аккаунт подтверждён", status, "Тіркелгі расталды"),
            "Account created" => self.tr3("Аккаунт создан", status, "Тіркелгі жасалды"),
            "No remote reading position" => self.tr3(
                "На сервере нет позиции чтения",
                status,
                "Серверде оқу орны жоқ",
            ),
            "Reading position uploaded" => {
                self.tr3("Позиция чтения отправлена", status, "Оқу орны жіберілді")
            }
            "Preparing reading position" => {
                self.tr3("Поиск позиции чтения", status, "Оқу орны ізделуде")
            }
            "Position changed; download again" => self.tr3(
                "Позиция изменилась. Загрузите снова",
                status,
                "Орын өзгерді. Қайта жүктеңіз",
            ),
            "Request failed; position unchanged" => self.tr3(
                "Ошибка запроса. Позиция не изменилась",
                status,
                "Сұрау қатесі. Орын өзгермеді",
            ),
            "Reading position downloaded" => {
                self.tr3("Позиция чтения загружена", status, "Оқу орны жүктелді")
            }
            "Cannot save; position unchanged" => self.tr3(
                "Ошибка записи. Позиция не изменилась",
                status,
                "Сақтау қатесі. Орын өзгермеді",
            ),
            "Download cancelled or stale" => self.tr3(
                "Загрузка отменена или устарела",
                status,
                "Жүктеу тоқтады немесе ескірді",
            ),
            "Disconnected" => self.tr3("Отключено", status, "Ажыратылды"),
            "Disconnecting" => self.tr3("Отключение", status, "Ажыратылуда"),
            "Reconnecting" => self.tr3("Повторное подключение", status, "Қайта қосылуда"),
            "Renewing node key" => {
                self.tr3("Обновление ключа узла", status, "Торап кілті жаңартылуда")
            }
            "Node key renewed" => self.tr3("Ключ узла обновлён", status, "Торап кілті жаңартылды"),
            "Node key expired" | "Node key expired; renew" => self.tr3(
                "Обновите просроченный ключ узла",
                status,
                "Торап кілтін жаңартыңыз",
            ),
            "Connect existing identity" => self.tr3(
                "Подключите имеющийся профиль",
                status,
                "Бар профильді қосыңыз",
            ),
            "Renewal approval required" => {
                self.tr3("Подтвердите обновление", status, "Жаңартуды растаңыз")
            }
            "Open on another device:" => self.tr3(
                "Откройте на другом устройстве:",
                status,
                "Басқа құрылғыда ашыңыз:",
            ),
            "Renew / retry after approval" => self.tr3(
                "Повторите после подтверждения",
                status,
                "Растап, қайта көріңіз",
            ),
            "Renewal key expired" => {
                self.tr3("Ключ обновления просрочен", status, "Жаңарту кілті ескірді")
            }
            "Renew / retry to reconcile" => self.tr3(
                "Повторите обновление ключа",
                status,
                "Кілтті қайта жаңартыңыз",
            ),
            "Renewal rejected" => self.tr3("Обновление отклонено", status, "Жаңарту қабылданбады"),
            "Pending key retained" => {
                self.tr3("Временный ключ сохранён", status, "Уақытша кілт сақталды")
            }
            "Renewal failed" => self.tr3("Ошибка обновления ключа", status, "Кілт жаңартылмады"),
            "Tailnet connection closed" => self.tr3(
                "Соединение Tailnet закрыто",
                status,
                "Tailnet байланысы жабылды",
            ),
            "Registered; waiting for map" => self.tr3(
                "Регистрация завершена. Ждём карту сети",
                status,
                "Тіркелді. Желі картасын күтуде",
            ),
            "Approval required" => self.tr3("Нужно подтверждение", status, "Растау қажет"),
            "Reconnect after approval" | "Connect / renew after approval" => self.tr3(
                "После подтверждения подключитесь снова",
                status,
                "Растап, қайта қосылыңыз",
            ),
            "Registration rejected" => {
                self.tr3("Регистрация отклонена", status, "Тіркеу қабылданбады")
            }
            "Tailnet setup failed" => {
                self.tr3("Ошибка настройки Tailnet", status, "Tailnet баптау қатесі")
            }
            "Check config and identity" => self.tr3(
                "Проверьте настройки и профиль",
                status,
                "Баптаулар мен профильді тексеріңіз",
            ),
            "Tailnet cleanup failed" => self.tr3(
                "Ошибка отключения Tailnet",
                status,
                "Tailnet ажырату қатесі",
            ),
            "Peer connectivity unverified" => self.tr3(
                "Связь с узлами не проверена",
                status,
                "Тораптармен байланыс тексерілмеді",
            ),
            "Waiting for assigned address" => {
                self.tr3("Ожидание адреса", status, "Мекенжайды күтуде")
            }
            "Waiting for authorized map" => {
                self.tr3("Ожидание карты сети", status, "Желі картасын күтуде")
            }
            "Tailnet authorization ended" => {
                self.tr3("Доступ к Tailnet истёк", status, "Tailnet рұқсаты аяқталды")
            }
            "Waiting for control reconnect" => self.tr3(
                "Ожидание связи с сервером",
                status,
                "Сервермен байланысты күтуде",
            ),
            _ => status,
        }
        .into()
    }
}

// One field per message, with every translation required at compile time.
// Keep the tables in read-only storage, without a runtime map or parser.
macro_rules! labels {
    ($($key:ident: $english:literal => $russian:literal => $kazakh:literal,)+) => {
        pub(super) struct Labels {
            $(pub(super) $key: &'static str,)+
        }
        impl Language {
            pub(super) fn labels(self) -> &'static Labels {
                match self {
                    Self::English => &Labels { $($key: $english,)+ },
                    Self::Russian => &Labels { $($key: $russian,)+ },
                    Self::Kazakh => &Labels { $($key: $kazakh,)+ },
                }
            }
        }
    };
}

labels! {
    resume: "Resume reading" => "Продолжить чтение" => "Оқуды жалғастыру",
    contents: "Contents" => "Оглавление" => "Мазмұн",
    bookmarks: "Bookmarks" => "Закладки" => "Бетбелгілер",
    library: "Library" => "Библиотека" => "Кітапхана",
    games: "Games" => "Игры" => "Ойындар",
    indexing: "Indexing" => "Индексация" => "Индекстеу",
    opening_book: "Opening book…" => "Открываю книгу…" => "Кітап ашылуда…",
    catalog: "OPDS catalogs" => "Каталоги OPDS" => "OPDS каталогы",
    frontlight: "Frontlight" => "Подсветка" => "Жарық",
    typography: "Typography" => "Оформление текста" => "Мәтін көрінісі",
    book: "This book" => "Текущая книга" => "Осы кітап",
    settings: "Settings" => "Настройки" => "Баптаулар",
    language: "Language" => "Язык" => "Тіл",
    selected: "Selected" => "Выбрано" => "Таңдалды",
    sleep: "Save and sleep" => "Сохранить и уснуть" => "Сақтау және ұйқыға өту",
    reader: "Reader" => "Чтение" => "Оқу",
    wake: "Sleeping. Hold the power button to wake." => "Для выхода из сна удерживайте кнопку" => "Ояту үшін қуат түймесін басып тұрыңыз",

    chapters: "Chapters" => "Главы" => "Тараулар",
    go_to: "Go to" => "Перейти к позиции" => "Орынға өту",
    links_here: "Links on this page" => "Ссылки на странице" => "Осы беттегі сілтемелер",
    return_from_jump: "Return from jump" => "Вернуться к месту чтения" => "Оқыған жерге оралу",
    clippings: "Clippings" => "Цитаты" => "Үзінділер",
    toggle_bookmark: "Toggle bookmark" => "Поставить или снять закладку" => "Бетбелгі қою не алу",
    page_links: "Page links" => "Ссылки на странице" => "Бет сілтемелері",
    link_preview: "Link preview" => "Просмотр ссылки" => "Сілтемені қарау",
    preview: "< Back | Preview" => "< Назад | Просмотр" => "< Артқа | Қарау",
    follow: "< Close | Follow link >" => "< Закрыть | Перейти по ссылке >" => "< Жабу | Сілтемеге өту >",
    stale_preview: "Link preview is stale" => "Просмотр ссылки устарел" => "Сілтеме көрінісі ескірді",

    save_page: "Save page text" => "Сохранить текст страницы" => "Бет мәтінін сақтау",
    select: "Select text" => "Выделить текст" => "Мәтінді таңдау",
    select_with_buttons: "Select text with buttons" => "Выделить кнопками" => "Түймелермен таңдау",
    selected_text: "Selected text" => "Выделенный текст" => "Таңдалған мәтін",
    back_to_selection: "Back to selection" => "К выделению" => "Таңдауға оралу",
    cancel: "Cancel" => "Отмена" => "Бас тарту",
    save_selection: "Save selection" => "Сохранить выделение" => "Таңдауды сақтау",
    extend_selection: "Extend selection" => "Расширить выделение" => "Таңдауды кеңейту",
    lookup: "Look up selection" => "Найти в словаре" => "Сөздіктен іздеу",
    no_definition: "No definition found" => "В словаре не найдено" => "Сөздіктен табылмады",
    delete_excerpt: "Delete excerpt" => "Удалить цитату" => "Үзіндіні жою",
    go_to_source: "Go to source" => "К месту в книге" => "Кітаптағы орнына өту",
    unhighlight: "Remove highlight" => "Снять выделение" => "Белгілеуді алып тастау",
    highlight: "Highlight excerpt" => "Выделить цитату" => "Үзіндіні белгілеу",
    keep_excerpt: "Keep excerpt" => "Оставить цитату" => "Үзіндіні қалдыру",
    delete_this_excerpt: "Delete this excerpt" => "Удалить эту цитату" => "Осы үзіндіні жою",
    saved_excerpt: "Saved excerpt" => "Сохранённая цитата" => "Сақталған үзінді",
    confirm_delete_excerpt: "Delete excerpt?" => "Удалить цитату?" => "Үзінді жойылсын ба?",
    select_word: "Select word" => "Выберите слово" => "Сөзді таңдаңыз",
    choose_word: "Choose source word" => "Начало выделения" => "Бірінші сөзді таңдаңыз",
    select_end: "Tap end word; arrows pan; Back" => "Укажите конец. Стрелки — сдвиг. Назад" => "Соңғы сөзді түртіңіз. Жылжыту ← →",
    select_start: "Tap word; arrows pan; Back exits" => "Укажите слово. Стрелки — сдвиг. Назад" => "Сөзді түртіңіз. Шығу үшін артқа",

    all_books: "All books" => "Все книги" => "Барлық кітап",
    recent: "Recent books" => "Недавние книги" => "Соңғы кітаптар",
    authors: "Authors" => "Авторы" => "Авторлар",
    series: "Series" => "Серии" => "Сериялар",
    genres: "Genres" => "Жанры" => "Жанрлар",
    full_scan: "Verify all books" => "Полная проверка книг" => "Барлық кітапты тексеру",
    inpx_export: "Export INPX" => "Обновить INPX" => "INPX экспорттау",
    inpx_saved: "Saved folioink.inpx" => "Сохранено в folioink.inpx" => "folioink.inpx сақталды",
    folders: "Folders" => "Папки" => "Қалталар",
    search: "Search" => "Поиск" => "Іздеу",
    rescan: "Rescan folder" => "Обновить библиотеку" => "Кітапхананы жаңарту",
    scan_errors: "Scan errors" => "Ошибки сканирования" => "Іздеу қателері",
    error_details: "Error details" => "Подробности ошибки" => "Қате туралы ақпарат",
    search_results: "Search results" => "Результаты поиска" => "Іздеу нәтижелері",
    delete_book: "Delete a book" => "Удалить книгу" => "Кітапты жою",
    keep_book: "Keep book" => "Оставить книгу" => "Кітапты қалдыру",
    delete_this_book: "Delete this book" => "Удалить эту книгу" => "Осы кітапты жою",
    confirm_delete_book: "Delete this book?" => "Удалить эту книгу?" => "Осы кітап жойылсын ба?",
    incomplete: "Library (incomplete)" => "Библиотека (неполная)" => "Кітапхана (толық емес)",
    no_entries: "No entries" => "Список пуст" => "Тізім бос",
    space: "Space" => "Пробел" => "Бос орын",
    delete: "Delete" => "Стереть" => "Өшіру",
    done: "Done" => "Готово" => "Дайын",
    not_set: "not set" => "не задано" => "берілмеген",
    set: "set" => "задано" => "берілген",

    brightness: "Brightness" => "Яркость" => "Жарықтық",
    warmth: "Warmth" => "Теплота" => "Жылылық",
    turn_off: "Turn off" => "Выключить" => "Өшіру",
    text_size: "Text size" => "Размер шрифта" => "Қаріп өлшемі",
    line_spacing: "Line spacing" => "Межстрочный интервал" => "Жол аралығы",
    margins: "Margins" => "Поля" => "Бет жиектері",
    stroke: "Stroke weight" => "Толщина штриха" => "Сызық қалыңдығы",
    coverage: "Edge darkness" => "Затемнение краёв" => "Жиекті күңгірттеу",
    font: "Font" => "Шрифт" => "Қаріп",
    default_font: "Default" => "По умолчанию" => "Әдепкі",
    hyphenation: "Hyphenation" => "Переносы" => "Тасымал",
    hinting: "Font hinting" => "Хинтинг шрифта" => "Қаріпті түзету",
    fractional: "Fractional positions" => "Дробные координаты букв" => "Әріптің бөлшек орны",
    reset_typography: "Reset book typography" => "Сбросить оформление книги" => "Бастапқы көрініске қайту",

    update: "Firmware update" => "Обновление прошивки" => "Жүйені жаңарту",
    device: "USB and network" => "USB и сеть" => "USB және желі",
    power: "Automatic sleep" => "Спящий режим" => "Автоматты ұйқы",
    orientation: "Screen orientation" => "Ориентация экрана" => "Экран бағыты",
    refresh: "Full refresh" => "Полное обновление экрана" => "Экранды толық жаңарту",
    dictionary: "Dictionary" => "Словарь" => "Сөздік",
    choose_dictionary: "Choose dictionary" => "Выберите словарь" => "Сөздікті таңдаңыз",
    gestures: "Gestures" => "Жесты" => "Қимылдар",
    status_line: "Status line" => "Строка состояния" => "Күй жолағы",
    invert: "Invert colors" => "Инверсия цветов" => "Түстерді ауыстыру",
    remote_buttons: "Remote buttons" => "Кнопки пульта" => "Пульт түймелері",
    swap_page_buttons: "Swap page-turn buttons" => "Поменять кнопки листания" => "Беттеу түймелерін ауыстыру",
    swap_menu_buttons: "Swap menu buttons" => "Поменять кнопки меню" => "Мәзір түймелерін ауыстыру",
    version: "Version" => "Версия" => "Нұсқа",
    portrait: "Portrait" => "Книжная" => "Тік",
    clockwise: "Clockwise" => "По часовой стрелке" => "Сағат тілімен",
    inverted: "Upside down" => "Вверх ногами" => "Төңкерілген",
    counterclockwise: "Counterclockwise" => "Против часовой стрелки" => "Сағат тіліне қарсы",
    check_automatically: "Check automatically" => "Проверять автоматически" => "Автоматты тексеру",
    disabled: "Off" => "Выкл." => "Өшірулі",
    minutes: "minutes" => "мин" => "мин",
    reading_gestures: "Gestures while reading" => "Жесты при чтении" => "Оқу кезіндегі қимылдар",
    swipe_up: "Swipe up" => "Смахивание вверх" => "Жоғары сырғыту",
    swipe_down: "Swipe down" => "Смахивание вниз" => "Төмен сырғыту",
    hold: "Touch and hold" => "Удержание" => "Басып тұру",
    side_switch: "Side switch" => "Переключатель" => "Бүйір қосқыш",

    page_up: "Page Up" => "Страница вверх" => "Бет жоғары",
    page_down: "Page Down" => "Страница вниз" => "Бет төмен",
    left: "Left arrow" => "Стрелка влево" => "Солға",
    right: "Right arrow" => "Стрелка вправо" => "Оңға",
    volume_up: "Volume up" => "Громче" => "Дыбысты көтеру",
    volume_down: "Volume down" => "Тише" => "Дыбысты азайту",
    restore_defaults: "Restore defaults" => "Сбросить настройки" => "Бастапқы баптаулар",
    disable_buttons: "Disable all buttons" => "Отключить все кнопки" => "Түймелерді өшіру",
    previous: "previous" => "назад" => "артқа",
    next: "next" => "вперёд" => "алға",
    off: "off" => "выкл." => "өш.",

    kosync: "KOReader sync" => "Синхронизация KOReader" => "KOReader синхрондауы",
    upload: "Upload reading position" => "Отправить позицию чтения" => "Оқу орнын жіберу",
    download: "Download reading position" => "Загрузить позицию чтения" => "Оқу орнын жүктеу",
    check_account: "Check account" => "Проверить учётную запись" => "Тіркелгіні тексеру",
    create_account: "Create account" => "Создать учётную запись" => "Тіркелгі ашу",
    sync_auto: "Sync automatically" => "Автосинхронизация" => "Автосинхрондау",
    sync_conflict: "If both moved" => "При конфликте" => "Екеуі де өзгерсе",
    keep_position: "Keep which position?" => "Какую позицию сохранить?" => "Қай орын сақталсын?",
    go_to_remote: "Go to" => "Перейти к" => "Өту",
    stay: "Stay here" => "Остаться здесь" => "Осында қалу",
    stay_at: "Stay at" => "Остаться на" => "Осы орында қалу",
    connect: "Connect existing identity" => "Подключить устройство" => "Құрылғыны қосу",
    provision: "Create new identity + connect" => "Создать и подключить устройство" => "Жаңа құрылғыны қосу",
    disconnect: "Disconnect" => "Отключиться" => "Ажырату",
    renew_key: "Renew node key / retry" => "Обновить ключ и повторить" => "Кілтті жаңарту және қайталау",

    expired_selection: "word selection expired" => "Выделение устарело" => "Сөзді қайта таңдаңыз",
    no_library: "No library folder configured" => "Папка библиотеки не задана" => "Кітапхана қалтасы берілмеген",
    entry_unavailable: "library entry unavailable" => "Книга недоступна" => "Кітап қолжетімсіз",
    book_open: "this book is open" => "Эта книга открыта" => "Бұл кітап ашық",
    library_unavailable: "library folder unavailable" => "Папка библиотеки недоступна" => "Кітапхана қалтасы қолжетімсіз",
    dictionary_missing: "dictionary choice no longer exists" => "Словарь больше недоступен" => "Сөздік қолжетімсіз",
    no_dictionary: "no dictionary configured" => "Словарь не задан" => "Сөздік берілмеген",
    clipping_missing: "clipping no longer exists" => "Цитата больше недоступна" => "Үзінді қолжетімсіз",
    clipping_expired: "clipping confirmation expired" => "Подтвердите удаление цитаты заново" => "Жоюды қайта растаңыз",
}

impl Language {
    pub(super) fn error(self, error: crate::Error) -> String {
        if self == Self::English {
            return error.to_string();
        }
        match error {
            crate::Error::Document(detail) => detail,
            crate::Error::Font => self
                .tr3("Некорректный шрифт", "Invalid font", "Қаріп жарамсыз")
                .into(),
            crate::Error::Limit(detail) => {
                if self == Self::Kazakh {
                    format!("Шектен асты: {detail}")
                } else {
                    format!("Превышено ограничение: {detail}")
                }
            }
            crate::Error::Layout(detail) => {
                if self == Self::Kazakh {
                    format!("Беттеу қатесі: {detail}")
                } else {
                    format!("Ошибка вёрстки: {detail}")
                }
            }
            crate::Error::Image(detail) => {
                if self == Self::Kazakh {
                    format!("Сурет қатесі: {detail}")
                } else {
                    format!("Ошибка изображения: {detail}")
                }
            }
            other => other.to_string(),
        }
    }

    pub(super) fn hyphenation(self, mode: Hyphenation) -> &'static str {
        match mode {
            Hyphenation::Book => self.tr3("по языку книги", mode.label(), "кітап тілімен"),
            Hyphenation::Off => self.tr3("выкл.", mode.label(), "өш."),
            Hyphenation::English => self.tr3("английский", mode.label(), "ағылшын"),
            Hyphenation::German => self.tr3("немецкий", mode.label(), "неміс"),
            Hyphenation::French => self.tr3("французский", mode.label(), "француз"),
            Hyphenation::Spanish => self.tr3("испанский", mode.label(), "испан"),
            Hyphenation::Italian => self.tr3("итальянский", mode.label(), "итальян"),
            Hyphenation::Dutch => self.tr3("нидерландский", mode.label(), "нидерланд"),
            Hyphenation::Portuguese => self.tr3("португальский", mode.label(), "португал"),
            Hyphenation::Russian => self.tr3("русский", mode.label(), "орыс"),
        }
    }

    pub(super) fn gesture(self, action: GestureAction) -> &'static str {
        match action {
            GestureAction::Nothing => self.tr3("ничего", action.label(), "әрекетсіз"),
            GestureAction::Brighter => self.tr3("ярче", action.label(), "жарығырақ"),
            GestureAction::Dimmer => self.tr3("темнее", action.label(), "күңгірттеу"),
            GestureAction::Warmer => self.tr3("теплее", action.label(), "жылырақ"),
            GestureAction::Cooler => self.tr3("холоднее", action.label(), "салқынырақ"),
            GestureAction::Light => self.tr3("свет вкл./выкл.", action.label(), "жарық қос./өш."),
            GestureAction::Invert => self.tr3("инверсия", action.label(), "түсті ауыстыру"),
            GestureAction::Frontlight => self.tr3("подсветка", action.label(), "жарық"),
            GestureAction::Bookmark => self.tr3("закладка", action.label(), "бетбелгі"),
            GestureAction::Menu => self.tr3("меню", action.label(), "мәзір"),
        }
    }

    pub(super) fn conflict(self, conflict: SyncConflict) -> &'static str {
        match conflict {
            SyncConflict::Ask => self.tr3("спросить", conflict.label(), "сұрау"),
            SyncConflict::Remote => self.tr3("взять с сервера", conflict.label(), "серверден алу"),
            SyncConflict::Local => {
                self.tr3("оставить местную", conflict.label(), "жергіліктіні қалдыру")
            }
        }
    }
}
