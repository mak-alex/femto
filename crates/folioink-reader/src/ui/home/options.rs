//! A single action map drives all three layouts, touch, focus and the console.
use super::*;
use crate::state::{HomeLayout, HomeShortcut};

const LAYOUTS: [HomeLayout; 3] = [HomeLayout::Reading, HomeLayout::Shelf, HomeLayout::Classic];
const SHORTCUTS: [HomeShortcut; 8] = [
    HomeShortcut::Books,
    HomeShortcut::Games,
    HomeShortcut::Authors,
    HomeShortcut::Series,
    HomeShortcut::Genres,
    HomeShortcut::Folders,
    HomeShortcut::Catalog,
    HomeShortcut::Settings,
];

impl ReaderUi {
    pub(in crate::ui) fn home_heading(&self, panel: Panel) -> &'static str {
        let l = self.language;
        match panel {
            Panel::HomeLayout => l.tr3("Вид", "Layout", "Көрініс"),
            Panel::HomeButton(0) => l.tr3("Кнопка 1", "Shortcut 1", "1-түйме"),
            Panel::HomeButton(_) => l.tr3("Кнопка 2", "Shortcut 2", "2-түйме"),
            Panel::HomeMore => l.tr3("Ещё", "More", "Тағы"),
            _ => l.tr3("Главная", "Home", "Басты бет"),
        }
    }

    fn layout_label(&self, layout: HomeLayout) -> &'static str {
        match layout {
            HomeLayout::Reading => {
                self.language
                    .tr3("Сейчас читаю", "Now reading", "Қазір оқып жатырмын")
            }
            HomeLayout::Shelf => self.language.tr3("Полка", "Shelf", "Сөре"),
            HomeLayout::Classic => self.language.tr3("Классика", "Classic", "Классика"),
        }
    }

    pub(super) fn home_action(&self, key: HomeShortcut) -> (&'static str, Command) {
        use HomeShortcut::*;
        let l = self.language.labels();
        match key {
            Books => (l.all_books, Command::Open(Panel::Books)),
            Games => (l.games, Command::Open(Panel::Games)),
            Authors => (l.authors, Command::Open(Panel::Groups(Kind::Authors))),
            Series => (l.series, Command::Open(Panel::Groups(Kind::Series))),
            Genres => (l.genres, Command::Open(Panel::Groups(Kind::Genres))),
            Folders => (l.folders, Command::Open(Panel::Folders)),
            Catalog if self.catalog_available => (l.catalog, Command::Catalog(CatalogEvent::Open)),
            Catalog if self.scan_root.is_some() => (l.rescan, Command::Rescan),
            Catalog => (l.search, Command::Open(Panel::Search)),
            Settings => (l.settings, Command::Open(Panel::Settings)),
        }
    }

    /// Reorder rather than replace so that Classic always retains every command.
    pub(super) fn home_order(&self, reader: &Reader) -> [HomeShortcut; 8] {
        let mut order = SHORTCUTS;
        for (slot, shortcut) in reader.state.home.shortcuts.into_iter().enumerate() {
            if let Some(index) = order.iter().position(|&a| a == shortcut)
                && index >= slot
            {
                order.swap(slot, index);
            }
        }
        order
    }

    pub(in crate::ui) fn home_choice(&self, reader: &Reader, panel: Panel) -> usize {
        let prefs = reader.state.home;
        match panel {
            Panel::HomeButton(slot) => SHORTCUTS.iter().position(|&a| a == prefs.shortcuts[slot]),
            _ => LAYOUTS.iter().position(|&a| a == prefs.layout),
        }
        .unwrap_or(0)
    }

    pub(in crate::ui) fn home_options(&self, reader: &Reader) -> Vec<(String, Command)> {
        let current = reader.state.home;
        let l = self.language;
        let option = |name: &str, value: &str, command| (format!("{name} · {value}"), command);
        let mark = |name: &str, active| {
            if active {
                format!("{name} •")
            } else {
                name.into()
            }
        };
        match self.panel {
            Some(Panel::HomeLayout) => LAYOUTS
                .into_iter()
                .map(|layout| {
                    (
                        mark(self.layout_label(layout), layout == current.layout),
                        Command::HomeLayout(layout),
                    )
                })
                .collect(),
            Some(Panel::HomeButton(slot)) => SHORTCUTS
                .into_iter()
                .map(|shortcut| {
                    (
                        mark(
                            self.home_action(shortcut).0,
                            shortcut == current.shortcuts[slot],
                        ),
                        Command::HomeButton(slot, shortcut),
                    )
                })
                .collect(),
            Some(Panel::HomeMore) => SHORTCUTS
                .into_iter()
                .map(|key| {
                    let (label, command) = self.home_action(key);
                    (label.into(), command)
                })
                .chain([(l.labels().recent.into(), Command::Open(Panel::Recent))])
                .collect(),
            _ => {
                let mut rows = vec![
                    option(
                        self.home_heading(Panel::HomeLayout),
                        self.layout_label(current.layout),
                        Command::Open(Panel::HomeLayout),
                    ),
                    option(
                        l.tr3("Обложка", "Cover", "Мұқаба"),
                        if current.cover {
                            l.tr3("Вкл.", "On", "Қосулы")
                        } else {
                            l.tr3("Выкл.", "Off", "Өшірулі")
                        },
                        Command::HomeCover,
                    ),
                    option(
                        l.tr3("Название", "Title", "Кітап атауы"),
                        if current.long_title {
                            l.tr3("Подробное", "Detailed", "Толық")
                        } else {
                            l.tr3("Краткое", "Compact", "Қысқа")
                        },
                        Command::HomeTitle,
                    ),
                ];
                for (slot, action) in current.shortcuts.into_iter().enumerate() {
                    let panel = Panel::HomeButton(slot);
                    rows.push(option(
                        self.home_heading(panel),
                        self.home_action(action).0,
                        Command::Open(panel),
                    ));
                }
                rows
            }
        }
    }
}
