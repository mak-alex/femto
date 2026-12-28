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
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::Russian];

    /// Localize FictionBook genre codes while preserving custom labels.
    pub fn genre(self, code: &str) -> &str {
        self.tr(crate::genres::russian(code), code)
    }

    pub const fn code(self) -> &'static str {
        self.tr("ru", "en")
    }

    pub const fn native_name(self) -> &'static str {
        self.tr("Русский", "English")
    }

    pub const fn tr<'a>(self, ru: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::English => en,
            Self::Russian => ru,
        }
    }

    // Sync and Tailnet also inspect the raw status for their state machines
    // and console diagnostics. Translate known messages only at display time.
    pub(super) fn service_status(self, status: &str) -> String {
        if self == Self::English {
            return status.into();
        }
        if let Some(address) = status.strip_prefix("Address: ") {
            return format!("Адрес: {address}");
        }
        match status {
            "Ready" => "Готово",
            "Connecting" => "Подключение",
            "Waiting for request to stop" => "Ожидание отмены запроса",
            "Account verified" => "Аккаунт подтверждён",
            "Account created" => "Аккаунт создан",
            "No remote reading position" => "На сервере нет позиции чтения",
            "Reading position uploaded" => "Позиция чтения отправлена",
            "Preparing reading position" => "Поиск позиции чтения",
            "Position changed; download again" => "Позиция изменилась. Загрузите снова",
            "Request failed; position unchanged" => "Ошибка запроса. Позиция не изменилась",
            "Reading position downloaded" => "Позиция чтения загружена",
            "Cannot save; position unchanged" => "Ошибка записи. Позиция не изменилась",
            "Download cancelled or stale" => "Загрузка отменена или устарела",
            "Disconnected" => "Отключено",
            "Disconnecting" => "Отключение",
            "Reconnecting" => "Повторное подключение",
            "Renewing node key" => "Обновление ключа узла",
            "Node key renewed" => "Ключ узла обновлён",
            "Node key expired" | "Node key expired; renew" => "Обновите просроченный ключ узла",
            "Connect existing identity" => "Подключите имеющийся профиль",
            "Renewal approval required" => "Подтвердите обновление",
            "Open on another device:" => "Откройте на другом устройстве:",
            "Renew / retry after approval" => "Повторите после подтверждения",
            "Renewal key expired" => "Ключ обновления просрочен",
            "Renew / retry to reconcile" => "Повторите обновление ключа",
            "Renewal rejected" => "Обновление отклонено",
            "Pending key retained" => "Временный ключ сохранён",
            "Renewal failed" => "Ошибка обновления ключа",
            "Tailnet connection closed" => "Соединение Tailnet закрыто",
            "Registered; waiting for map" => "Регистрация завершена. Ждём карту сети",
            "Approval required" => "Нужно подтверждение",
            "Reconnect after approval" | "Connect / renew after approval" => {
                "После подтверждения подключитесь снова"
            }
            "Registration rejected" => "Регистрация отклонена",
            "Tailnet setup failed" => "Ошибка настройки Tailnet",
            "Check config and identity" => "Проверьте настройки и профиль",
            "Tailnet cleanup failed" => "Ошибка отключения Tailnet",
            "Peer connectivity unverified" => "Связь с узлами не проверена",
            "Waiting for assigned address" => "Ожидание адреса",
            "Waiting for authorized map" => "Ожидание карты сети",
            "Tailnet authorization ended" => "Доступ к Tailnet истёк",
            "Waiting for control reconnect" => "Ожидание связи с сервером",
            _ => status,
        }
        .into()
    }
}

// One field per message, with both translations required at compile time.
// Keep the two tables in read-only storage, without a runtime map or parser.
macro_rules! labels {
    ($($key:ident: $english:literal => $russian:literal,)+) => {
        pub(super) struct Labels {
            $(pub(super) $key: &'static str,)+
        }
        impl Language {
            pub(super) fn labels(self) -> &'static Labels {
                match self {
                    Self::English => &Labels { $($key: $english,)+ },
                    Self::Russian => &Labels { $($key: $russian,)+ },
                }
            }
        }
    };
}

labels! {
    resume: "Resume reading" => "Продолжить чтение",
    contents: "Contents" => "Оглавление",
    bookmarks: "Bookmarks" => "Закладки",
    library: "Library" => "Библиотека",
    games: "Games" => "Игры",
    indexing: "Indexing" => "Индексация",
    opening_book: "Opening book…" => "Открываю книгу…",
    catalog: "OPDS catalogs" => "Каталоги OPDS",
    frontlight: "Frontlight" => "Подсветка",
    typography: "Typography" => "Оформление текста",
    book: "This book" => "Текущая книга",
    settings: "Settings" => "Настройки",
    language: "Language" => "Язык",
    selected: "Selected" => "Выбрано",
    sleep: "Save and sleep" => "Сохранить и уснуть",
    reader: "Reader" => "Чтение",
    wake: "Sleeping. Hold the power button to wake." => "Для выхода из сна удерживайте кнопку",

    chapters: "Chapters" => "Главы",
    go_to: "Go to" => "Перейти к позиции",
    links_here: "Links on this page" => "Ссылки на странице",
    return_from_jump: "Return from jump" => "Вернуться к месту чтения",
    clippings: "Clippings" => "Цитаты",
    toggle_bookmark: "Toggle bookmark" => "Поставить или снять закладку",
    page_links: "Page links" => "Ссылки на странице",
    link_preview: "Link preview" => "Просмотр ссылки",
    preview: "< Back | Preview" => "< Назад | Просмотр",
    follow: "< Close | Follow link >" => "< Закрыть | Перейти по ссылке >",
    stale_preview: "Link preview is stale" => "Просмотр ссылки устарел",

    save_page: "Save page text" => "Сохранить текст страницы",
    select: "Select text" => "Выделить текст",
    select_with_buttons: "Select text with buttons" => "Выделить кнопками",
    selected_text: "Selected text" => "Выделенный текст",
    back_to_selection: "Back to selection" => "К выделению",
    cancel: "Cancel" => "Отмена",
    save_selection: "Save selection" => "Сохранить выделение",
    extend_selection: "Extend selection" => "Расширить выделение",
    lookup: "Look up selection" => "Найти в словаре",
    no_definition: "No definition found" => "В словаре не найдено",
    delete_excerpt: "Delete excerpt" => "Удалить цитату",
    go_to_source: "Go to source" => "К месту в книге",
    unhighlight: "Remove highlight" => "Снять выделение",
    highlight: "Highlight excerpt" => "Выделить цитату",
    keep_excerpt: "Keep excerpt" => "Оставить цитату",
    delete_this_excerpt: "Delete this excerpt" => "Удалить эту цитату",
    saved_excerpt: "Saved excerpt" => "Сохранённая цитата",
    confirm_delete_excerpt: "Delete excerpt?" => "Удалить цитату?",
    select_word: "Select word" => "Выберите слово",
    choose_word: "Choose source word" => "Начало выделения",
    select_end: "Tap end word; arrows pan; Back" => "Укажите конец. Стрелки — сдвиг. Назад",
    select_start: "Tap word; arrows pan; Back exits" => "Укажите слово. Стрелки — сдвиг. Назад",

    all_books: "All books" => "Все книги",
    recent: "Recent books" => "Недавние книги",
    authors: "Authors" => "Авторы",
    series: "Series" => "Серии",
    genres: "Genres" => "Жанры",
    full_scan: "Verify all books" => "Полная проверка книг",
    inpx_export: "Export INPX" => "Обновить INPX",
    inpx_saved: "Saved femto.inpx" => "Сохранено в femto.inpx",
    folders: "Folders" => "Папки",
    search: "Search" => "Поиск",
    rescan: "Rescan folder" => "Обновить библиотеку",
    scan_errors: "Scan errors" => "Ошибки сканирования",
    error_details: "Error details" => "Подробности ошибки",
    search_results: "Search results" => "Результаты поиска",
    delete_book: "Delete a book" => "Удалить книгу",
    keep_book: "Keep book" => "Оставить книгу",
    delete_this_book: "Delete this book" => "Удалить эту книгу",
    confirm_delete_book: "Delete this book?" => "Удалить эту книгу?",
    incomplete: "Library (incomplete)" => "Библиотека (неполная)",
    no_entries: "No entries" => "Список пуст",
    space: "Space" => "Пробел",
    delete: "Delete" => "Стереть",
    done: "Done" => "Готово",
    not_set: "not set" => "не задано",
    set: "set" => "задано",

    brightness: "Brightness" => "Яркость",
    warmth: "Warmth" => "Теплота",
    turn_off: "Turn off" => "Выключить",
    text_size: "Text size" => "Размер шрифта",
    line_spacing: "Line spacing" => "Межстрочный интервал",
    margins: "Margins" => "Поля",
    stroke: "Stroke weight" => "Толщина штриха",
    coverage: "Edge darkness" => "Затемнение краёв",
    font: "Font" => "Шрифт",
    default_font: "Default" => "По умолчанию",
    hyphenation: "Hyphenation" => "Переносы",
    hinting: "Font hinting" => "Хинтинг шрифта",
    fractional: "Fractional positions" => "Дробные координаты букв",
    reset_typography: "Reset book typography" => "Сбросить оформление книги",

    update: "Firmware update" => "Обновление прошивки",
    device: "USB and network" => "USB и сеть",
    power: "Automatic sleep" => "Спящий режим",
    orientation: "Screen orientation" => "Ориентация экрана",
    refresh: "Full refresh" => "Полное обновление экрана",
    dictionary: "Dictionary" => "Словарь",
    choose_dictionary: "Choose dictionary" => "Выберите словарь",
    gestures: "Gestures" => "Жесты",
    status_line: "Status line" => "Строка состояния",
    invert: "Invert colors" => "Инверсия цветов",
    remote_buttons: "Remote buttons" => "Кнопки пульта",
    swap_page_buttons: "Swap page-turn buttons" => "Поменять кнопки листания",
    swap_menu_buttons: "Swap menu buttons" => "Поменять кнопки меню",
    version: "Version" => "Версия",
    portrait: "Portrait" => "Книжная",
    clockwise: "Clockwise" => "По часовой стрелке",
    inverted: "Upside down" => "Вверх ногами",
    counterclockwise: "Counterclockwise" => "Против часовой стрелки",
    check_automatically: "Check automatically" => "Проверять автоматически",
    disabled: "Off" => "Выкл.",
    minutes: "minutes" => "мин",
    reading_gestures: "Gestures while reading" => "Жесты при чтении",
    swipe_up: "Swipe up" => "Смахивание вверх",
    swipe_down: "Swipe down" => "Смахивание вниз",
    hold: "Touch and hold" => "Удержание",
    side_switch: "Side switch" => "Переключатель",

    page_up: "Page Up" => "Страница вверх",
    page_down: "Page Down" => "Страница вниз",
    left: "Left arrow" => "Стрелка влево",
    right: "Right arrow" => "Стрелка вправо",
    volume_up: "Volume up" => "Громче",
    volume_down: "Volume down" => "Тише",
    restore_defaults: "Restore defaults" => "Сбросить настройки",
    disable_buttons: "Disable all buttons" => "Отключить все кнопки",
    previous: "previous" => "назад",
    next: "next" => "вперёд",
    off: "off" => "выкл.",

    kosync: "KOReader sync" => "Синхронизация KOReader",
    upload: "Upload reading position" => "Отправить позицию чтения",
    download: "Download reading position" => "Загрузить позицию чтения",
    check_account: "Check account" => "Проверить учётную запись",
    create_account: "Create account" => "Создать учётную запись",
    sync_auto: "Sync automatically" => "Автосинхронизация",
    sync_conflict: "If both moved" => "При конфликте",
    keep_position: "Keep which position?" => "Какую позицию сохранить?",
    go_to_remote: "Go to" => "Перейти к",
    stay: "Stay here" => "Остаться здесь",
    stay_at: "Stay at" => "Остаться на",
    connect: "Connect existing identity" => "Подключить устройство",
    provision: "Create new identity + connect" => "Создать и подключить устройство",
    disconnect: "Disconnect" => "Отключиться",
    renew_key: "Renew node key / retry" => "Обновить ключ и повторить",

    expired_selection: "word selection expired" => "Выделение устарело",
    no_library: "No library folder configured" => "Папка библиотеки не задана",
    entry_unavailable: "library entry unavailable" => "Книга недоступна",
    book_open: "this book is open" => "Эта книга открыта",
    library_unavailable: "library folder unavailable" => "Папка библиотеки недоступна",
    dictionary_missing: "dictionary choice no longer exists" => "Словарь больше недоступен",
    no_dictionary: "no dictionary configured" => "Словарь не задан",
    clipping_missing: "clipping no longer exists" => "Цитата больше недоступна",
    clipping_expired: "clipping confirmation expired" => "Подтвердите удаление цитаты заново",
}

impl Language {
    pub(super) fn error(self, error: crate::Error) -> String {
        if self == Self::English {
            return error.to_string();
        }
        match error {
            crate::Error::Document(detail) => detail,
            crate::Error::Font => "Некорректный шрифт".into(),
            crate::Error::Limit(detail) => format!("Превышено ограничение: {detail}"),
            crate::Error::Layout(detail) => format!("Ошибка вёрстки: {detail}"),
            crate::Error::Image(detail) => format!("Ошибка изображения: {detail}"),
            other => other.to_string(),
        }
    }

    pub(super) fn hyphenation(self, mode: Hyphenation) -> &'static str {
        if self == Self::English {
            return mode.label();
        }
        match mode {
            Hyphenation::Book => "по языку книги",
            Hyphenation::Off => "выкл.",
            Hyphenation::English => "английский",
            Hyphenation::German => "немецкий",
            Hyphenation::French => "французский",
            Hyphenation::Spanish => "испанский",
            Hyphenation::Italian => "итальянский",
            Hyphenation::Dutch => "нидерландский",
            Hyphenation::Portuguese => "португальский",
            Hyphenation::Russian => "русский",
        }
    }

    pub(super) fn gesture(self, action: GestureAction) -> &'static str {
        if self == Self::English {
            return action.label();
        }
        match action {
            GestureAction::Nothing => "ничего",
            GestureAction::Brighter => "ярче",
            GestureAction::Dimmer => "темнее",
            GestureAction::Warmer => "теплее",
            GestureAction::Cooler => "холоднее",
            GestureAction::Light => "свет вкл./выкл.",
            GestureAction::Invert => "инверсия",
            GestureAction::Frontlight => "подсветка",
            GestureAction::Bookmark => "закладка",
            GestureAction::Menu => "меню",
        }
    }

    pub(super) fn conflict(self, conflict: SyncConflict) -> &'static str {
        if self == Self::English {
            return conflict.label();
        }
        match conflict {
            SyncConflict::Ask => "спросить",
            SyncConflict::Remote => "взять с сервера",
            SyncConflict::Local => "оставить местную",
        }
    }
}
